//! Keyboard and pointer: key binds from the niri config, the lock screen and password prompt eating keys,
//! click-to-focus, dragging floating windows by their title bar (or anywhere with Mod held), scrolling.

use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent, KeyState,
        KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent, PointerMotionEvent,
    },
    input::{
        keyboard::{keysyms, xkb, FilterResult, Keysym, ModifiersState},
        pointer::{AxisFrame, ButtonEvent, MotionEvent, RelativeMotionEvent},
    },
    utils::{Logical, Point, SERIAL_COUNTER},
    wayland::shell::wlr_layer::{KeyboardInteractivity, Layer},
};

use crate::{config::Action, layout::WinId, state::State};

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;

enum KeyAct {
    Bind(Action),
    Lock(Keysym, Option<char>, bool),
    Prompt(Keysym, Option<char>, bool),
    Vt(i32),
}

fn mods_match(m: &ModifiersState, b: &crate::config::Mods) -> bool {
    m.logo == b.logo && m.ctrl == b.ctrl && m.alt == b.alt && m.shift == b.shift
}

fn sym_matches(name: &str, syms: &[Keysym]) -> bool {
    let want = xkb::keysym_from_name(name, xkb::KEYSYM_CASE_INSENSITIVE);
    if want.raw() == keysyms::KEY_NoSymbol {
        return false;
    }
    let want = lower(want);
    syms.iter().any(|s| lower(*s) == want)
}

fn lower(k: Keysym) -> Keysym {
    match k.key_char().and_then(|c| c.to_lowercase().next()) {
        Some(l) if k.key_char() != Some(l) => Keysym::from_char(l),
        _ => k,
    }
}

pub fn start_move(state: &mut State, id: WinId) {
    if !state.layout.is_floating(id) {
        return;
    }
    // the drag moves the layout's own rectangle (relative to the working area): starting from the tile's
    // screen position made the window jump by the bar height (and by the screen's offset) on the first move
    if let Some(r) = state.layout.floating_rect(id) {
        state.moving = Some((id, state.pointer.current_location(), (r.x, r.y)));
    }
}

pub fn process_input_event<B: InputBackend>(state: &mut State, event: InputEvent<B>) {
    match event {
        InputEvent::Keyboard { event } => key::<B>(state, event),
        InputEvent::PointerMotion { event } => {
            let delta = event.delta();
            // a game / 3D app that locked the pointer: it only gets relative motion, the cursor stays put;
            // one that confined it: the cursor stays inside its window (else it drifts off-screen and back)
            let (locked, confine) = constraint(state);
            let cur = state.pointer.current_location();
            let mut pos = if locked { cur } else { clamp(state, cur + delta) };
            if let Some(r) = confine {
                pos = (pos.x.clamp(r.x, r.x + r.w - 1.0), pos.y.clamp(r.y, r.y + r.h - 1.0)).into();
            }
            motion(state, pos, event.time_msec());
            let under = state.surface_under(pos);
            state.pointer.clone().relative_motion(
                state,
                under,
                &RelativeMotionEvent { delta, delta_unaccel: event.delta_unaccel(), utime: event.time() },
            );
            state.pointer.clone().frame(state);
        }
        InputEvent::PointerMotionAbsolute { event } => {
            let full = state.full_rect();
            let pos: Point<f64, Logical> = (full.x + event.x_transformed(full.w as i32), full.y + event.y_transformed(full.h as i32)).into();
            motion(state, pos, event.time_msec());
            state.pointer.clone().frame(state);
        }
        InputEvent::PointerButton { event } => button(state, event.button_code(), event.state(), event.time_msec()),
        InputEvent::PointerAxis { event } => axis::<B>(state, event),
        _ => {}
    }
}

/// Keeps the pointer on a screen: inside one as is, else pulled to the nearest screen's edge.
fn clamp(state: &State, p: Point<f64, Logical>) -> Point<f64, Logical> {
    let mut rects: Vec<crate::layout::Rect> = state.mon_rects().into_iter().map(|(_, r)| r).collect();
    if rects.is_empty() {
        rects.push(state.full_rect());
    }
    rects
        .iter()
        .map(|f| Point::<f64, Logical>::from((p.x.clamp(f.x, f.x + f.w - 1.0), p.y.clamp(f.y, f.y + f.h - 1.0))))
        .min_by(|a, b| {
            let da = (a.x - p.x).powi(2) + (a.y - p.y).powi(2);
            let db = (b.x - p.x).powi(2) + (b.y - p.y).powi(2);
            da.partial_cmp(&db).unwrap()
        })
        .unwrap_or(p)
}

/// The pointer constraint of the surface under the pointer: (locked, confined-to window rect).
fn constraint(state: &State) -> (bool, Option<crate::layout::Rect>) {
    use smithay::wayland::pointer_constraints::{with_pointer_constraint, PointerConstraint};
    let Some(surface) = state.pointer.current_focus() else { return (false, None) };
    let mut out = (false, None);
    with_pointer_constraint(&surface, &state.pointer, |c| {
        let Some(c) = c else { return };
        if !c.is_active() {
            c.activate();
        }
        match &*c {
            PointerConstraint::Locked(_) => out.0 = true,
            PointerConstraint::Confined(_) => {
                out.1 = state.win_id(&surface).and_then(|id| state.placed.iter().find(|p| p.id == id)).map(|p| p.win);
            }
        }
    });
    out
}

fn key<B: InputBackend>(state: &mut State, event: B::KeyboardKeyEvent) {
    let code = event.key_code();
    let pressed = event.state() == KeyState::Pressed;
    let serial = SERIAL_COUNTER.next_serial();
    let time = Event::time_msec(&event);
    let kb = state.seat.get_keyboard().unwrap();

    // the release of a key whose press ran a bind isn't sent on
    if !pressed {
        if let Some(i) = state.suppressed.iter().position(|c| *c == code.raw()) {
            state.suppressed.remove(i);
            kb.input::<(), _>(state, code, event.state(), serial, time, |_, _, _| FilterResult::Intercept(()));
            return;
        }
    }

    let act = kb.input(state, code, event.state(), serial, time, |s, mods, handle| {
        if !pressed {
            return FilterResult::Forward;
        }
        let sym = handle.modified_sym();
        let raw = handle.raw_syms().to_vec();
        // VT switching (Ctrl+Alt+F1…F12) works even while locked
        let r = sym.raw();
        if (keysyms::KEY_XF86Switch_VT_1..=keysyms::KEY_XF86Switch_VT_12).contains(&r) {
            return FilterResult::Intercept(KeyAct::Vt((r - keysyms::KEY_XF86Switch_VT_1 + 1) as i32));
        }
        let ch = sym.key_char().filter(|c| !c.is_control());
        if s.lock.builtin.is_some() {
            return FilterResult::Intercept(KeyAct::Lock(sym, ch, mods.ctrl));
        }
        if s.lock.active() {
            // a locking app is up: keys go to it, only binds marked allow-when-locked run
            for b in &s.cfg.binds {
                if b.allow_locked && mods_match(mods, &b.mods) && sym_matches(&b.key, &raw) {
                    return FilterResult::Intercept(KeyAct::Bind(b.action.clone()));
                }
            }
            return FilterResult::Forward;
        }
        if s.prompt.is_some() {
            return FilterResult::Intercept(KeyAct::Prompt(sym, ch, mods.ctrl));
        }
        for b in &s.cfg.binds {
            if mods_match(mods, &b.mods) && sym_matches(&b.key, &raw) {
                return FilterResult::Intercept(KeyAct::Bind(b.action.clone()));
            }
        }
        FilterResult::Forward
    });

    let Some(act) = act else { return };
    state.suppressed.push(code.raw());
    match act {
        KeyAct::Bind(a) => crate::actions::run(state, &a),
        KeyAct::Lock(sym, ch, ctrl) => {
            state.lock.key(sym, ch, ctrl);
            if !state.lock.active() {
                state.update_focus();
            }
            state.redraw = true;
        }
        KeyAct::Prompt(sym, ch, ctrl) => {
            if let Some(tx) = state.polkit_tx.clone() {
                crate::polkit::key(state, sym, ch, ctrl, &tx);
            }
        }
        KeyAct::Vt(n) => crate::backend_change_vt(state, n),
    }
}

fn motion(state: &mut State, pos: Point<f64, Logical>, time: u32) {
    if let Some((id, start, (x0, y0))) = state.moving {
        let d = pos - start;
        state.layout.move_floating(id, x0 + d.x, y0 + d.y);
        state.relayout();
    }
    hover_focus(state, pos);
    let under = state.surface_under(pos);
    let serial = SERIAL_COUNTER.next_serial();
    state.pointer.clone().motion(state, under, &MotionEvent { location: pos, serial, time });
    state.redraw = true;
}

/// focus-follows-mouse: the window under the pointer becomes the active one. Not while dragging, with a
/// popup or menu open (pointer grab), over the bar / shelf / a launcher, or on the lock screen or password box.
fn hover_focus(state: &mut State, pos: Point<f64, Logical>) {
    if !state.cfg.focus_follows_mouse || state.moving.is_some() || state.lock.active() || state.prompt.is_some()
        || state.pointer.is_grabbed()
    {
        return;
    }
    // another screen: it becomes the focused one first (its windows are the ones placed then)
    let mon = state.mon_at(pos.x, pos.y);
    let Some(mon) = mon else { return };
    let Some(o) = (match mon {
        None => state.output.clone(),
        Some(i) => state.others.get(i).and_then(|m| m.output.clone()),
    }) else {
        return;
    };
    let Some(og) = state.space.output_geometry(&o).map(|g| g.to_f64()) else { return };
    {
        let map = smithay::desktop::layer_map_for_output(&o);
        let local = pos - og.loc;
        if map.layer_under(Layer::Overlay, local).is_some() || map.layer_under(Layer::Top, local).is_some() {
            return;
        }
    }
    if let Some(i) = mon {
        state.focus_mon(i);
    }
    let hit = state.placed.iter().rev().find(|p| p.floating && p.tile.contains(pos.x, pos.y)).copied().or_else(|| {
        state.placed.iter().find(|p| !p.floating && p.tile.contains(pos.x, pos.y)).copied()
    });
    let Some(p) = hit else { return };
    if state.layout.focused() == Some(p.id) || p.fullscreen {
        return;
    }
    // max-scroll-amount 0%: a column only partly on screen isn't taken (focusing it would slide the strip)
    let g = state.cfg.layout.gaps;
    if !p.floating && !state.cfg.ffm_scroll && (p.tile.x - g < og.loc.x - 0.5 || p.tile.x + p.tile.w + g > og.loc.x + og.size.w + 0.5) {
        return;
    }
    state.layer_focus = None;
    state.layout.focus_window(p.id);
    state.relayout();
}

fn button(state: &mut State, code: u32, bstate: ButtonState, time: u32) {
    let serial = SERIAL_COUNTER.next_serial();
    let pos = state.pointer.current_location();
    if bstate == ButtonState::Released && state.moving.is_some() {
        state.moving = None;
        state.pointer.clone().button(state, &ButtonEvent { button: code, state: bstate, serial, time });
        state.pointer.clone().frame(state);
        return;
    }
    if bstate == ButtonState::Pressed && !state.lock.active() && state.prompt.is_none() {
        // a click on another screen makes it the focused one (new windows and workspace keys go there)
        if let Some(Some(i)) = state.mon_at(pos.x, pos.y) {
            state.focus_mon(i);
        }
        let mods = state.seat.get_keyboard().map(|k| k.modifier_state()).unwrap_or_default();
        // a layer surface that wants the keyboard gets it on click (launchers, the drawer)
        if let Some(o) = state.output.clone() {
            let og = state.space.output_geometry(&o).map(|g| g.loc.to_f64()).unwrap_or_default();
            let pos = pos - og;
            let map = smithay::desktop::layer_map_for_output(&o);
            let fs = state.layout.fullscreen.filter(|f| state.layout.cur().has(*f)).is_some();
            let mut hit = None;
            for layer in [Layer::Overlay, Layer::Top, Layer::Bottom, Layer::Background] {
                if fs && layer == Layer::Top {
                    continue;
                }
                if let Some(l) = map.layer_under(layer, pos) {
                    hit = Some(l.clone());
                    break;
                }
            }
            drop(map);
            if let Some(l) = hit {
                if l.cached_state().keyboard_interactivity != KeyboardInteractivity::None {
                    state.layer_focus = Some(l.wl_surface().clone());
                    state.update_focus();
                }
                state.pointer.clone().button(state, &ButtonEvent { button: code, state: bstate, serial, time });
                state.pointer.clone().frame(state);
                return;
            }
        }
        // a window tile (title bar included): focus it
        let hit = state.placed.iter().rev().find(|p| p.floating && p.tile.contains(pos.x, pos.y)).copied().or_else(|| {
            state.placed.iter().find(|p| !p.floating && p.tile.contains(pos.x, pos.y)).copied()
        });
        if let Some(p) = hit {
            state.layer_focus = None;
            if state.layout.focused() != Some(p.id) {
                state.layout.focus_window(p.id);
                state.relayout();
            }
            let on_title = !p.win.contains(pos.x, pos.y);
            if p.floating && code == BTN_LEFT && (on_title || mods.logo) {
                start_move(state, p.id);
                return;
            }
            if code == BTN_RIGHT && mods.logo {
                return;
            }
            if on_title {
                return;
            }
        }
    }
    state.pointer.clone().button(state, &ButtonEvent { button: code, state: bstate, serial, time });
    state.pointer.clone().frame(state);
}

fn axis<B: InputBackend>(state: &mut State, event: B::PointerAxisEvent) {
    let source = event.source();
    let h = event.amount(Axis::Horizontal).unwrap_or_else(|| event.amount_v120(Axis::Horizontal).unwrap_or(0.0) * 15.0 / 120.0);
    let v = event.amount(Axis::Vertical).unwrap_or_else(|| event.amount_v120(Axis::Vertical).unwrap_or(0.0) * 15.0 / 120.0);
    // wheel binds (Mod+WheelScrollDown…)
    if source == AxisSource::Wheel && v != 0.0 && !state.lock.active() && state.prompt.is_none() {
        let mods = state.seat.get_keyboard().map(|k| k.modifier_state()).unwrap_or_default();
        let name = if v > 0.0 { "WheelScrollDown" } else { "WheelScrollUp" };
        if let Some(b) = state.cfg.binds.iter().find(|b| b.key.eq_ignore_ascii_case(name) && mods_match(&mods, &b.mods)).cloned() {
            crate::actions::run(state, &b.action);
            return;
        }
    }
    let mut frame = AxisFrame::new(Event::time_msec(&event)).source(source);
    if h != 0.0 {
        frame = frame.value(Axis::Horizontal, h);
        if let Some(d) = event.amount_v120(Axis::Horizontal) {
            frame = frame.v120(Axis::Horizontal, d as i32);
        }
    }
    if v != 0.0 {
        frame = frame.value(Axis::Vertical, v);
        if let Some(d) = event.amount_v120(Axis::Vertical) {
            frame = frame.v120(Axis::Vertical, d as i32);
        }
    }
    if source == AxisSource::Finger {
        if event.amount(Axis::Horizontal) == Some(0.0) {
            frame = frame.stop(Axis::Horizontal);
        }
        if event.amount(Axis::Vertical) == Some(0.0) {
            frame = frame.stop(Axis::Vertical);
        }
    }
    state.pointer.clone().axis(state, frame);
    state.pointer.clone().frame(state);
}
