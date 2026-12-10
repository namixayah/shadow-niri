//! The screen's settings — scale, rotation, resolution — from the `output "…" { }` blocks that
//! 設定 SETTINGS → DISPLAY writes into the niri config, applied live; and the `niri msg outputs` answer the
//! Settings app reads them back from.

use smithay::{
    output::{Mode as WlMode, Scale},
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::Transform,
    wayland::{
        compositor::{send_surface_state, with_surface_tree_downward, TraversalAction},
        fractional_scale::with_fractional_scale,
    },
};

use crate::state::{Backend, State};

/// What `niri msg outputs` reports about the screen.
#[derive(Default, Clone)]
pub struct Info {
    pub make: String,
    pub model: String,
    /// millimetres
    pub physical: (u32, u32),
    /// (width, height, refresh in mHz, preferred)
    pub modes: Vec<(u16, u16, u32, bool)>,
    pub current: Option<usize>,
}

pub fn transform_from(name: &str) -> Transform {
    match name {
        "90" => Transform::_90,
        "180" => Transform::_180,
        "270" => Transform::_270,
        "flipped" => Transform::Flipped,
        "flipped-90" => Transform::Flipped90,
        "flipped-180" => Transform::Flipped180,
        "flipped-270" => Transform::Flipped270,
        _ => Transform::Normal,
    }
}

fn ipc_transform(t: Transform) -> niri_ipc::Transform {
    use niri_ipc::Transform as T;
    match t {
        Transform::_90 => T::_90,
        Transform::_180 => T::_180,
        Transform::_270 => T::_270,
        Transform::Flipped => T::Flipped,
        Transform::Flipped90 => T::Flipped90,
        Transform::Flipped180 => T::Flipped180,
        Transform::Flipped270 => T::Flipped270,
        Transform::Normal => T::Normal,
    }
}

/// The scale everything is drawn at (1.0, 1.25, 1.5, 2.0 …).
pub fn scale(state: &State) -> f64 {
    state.output.as_ref().map(|o| o.current_scale().fractional_scale()).unwrap_or(1.0)
}

/// Picks the mode the config asks for, or the preferred one.
pub fn wanted_mode(info: &Info, want: Option<(u16, u16, Option<f64>)>) -> Option<usize> {
    if let Some((w, h, hz)) = want {
        let mut best: Option<(usize, f64)> = None;
        for (i, m) in info.modes.iter().enumerate() {
            if m.0 != w || m.1 != h {
                continue;
            }
            let d = hz.map(|hz| (m.2 as f64 / 1000.0 - hz).abs()).unwrap_or(-(m.2 as f64));
            if best.map(|b| d < b.1).unwrap_or(true) {
                best = Some((i, d));
            }
        }
        if let Some((i, _)) = best {
            return Some(i);
        }
        tracing::warn!("mode {w}x{h} isn't offered by this screen — using the preferred one");
    }
    info.modes.iter().position(|m| m.3).or(if info.modes.is_empty() { None } else { Some(0) })
}

/// Applies scale / rotation / resolution from the config to every screen, then places the screens side by
/// side (or where `position x= y=` puts them). Called at start, on reload and when a screen is plugged in.
pub fn apply(state: &mut State) {
    state.for_each_mon(apply_one);
    place(state);
    focus_primary(state);
    state.for_each_mon(|s| s.layer_arrange());
    send_scale_all(state);
    state.relayout_all();
    state.redraw = true;
}

fn apply_one(state: &mut State) {
    let Some(o) = state.output.clone() else { return };
    let cfg = state.cfg.output(&o.name());
    let nested = matches!(state.backend, Some(Backend::Winit(_))) && o.name() == "winit";
    // nested, the host window already turns the picture: only the scale applies
    let transform = if nested { Transform::Flipped180 } else { transform_from(cfg.transform.as_deref().unwrap_or("normal")) };

    let mut mode = None;
    if !nested && !state.out_info.modes.is_empty() {
        if let Some(i) = wanted_mode(&state.out_info, cfg.mode) {
            if state.out_info.current != Some(i) && crate::udev::use_mode(state, &o.name(), i) {
                state.out_info.current = Some(i);
            }
            let m = state.out_info.modes[state.out_info.current.unwrap_or(i)];
            mode = Some(WlMode { size: (m.0 as i32, m.1 as i32).into(), refresh: m.2 as i32 });
        }
    }
    // no scale in the config ("Automatic" in Settings → DISPLAY): picked from the screen's pixel density
    let px_w = mode.map(|m| m.size.w).or_else(|| o.current_mode().map(|m| m.size.w)).unwrap_or(0);
    let scale = cfg.scale.unwrap_or_else(|| auto_scale(&o.name(), &state.out_info, px_w));
    let old = (o.current_scale().fractional_scale(), o.current_transform());
    o.change_current_state(mode, Some(transform), Some(Scale::Fractional(scale)), None);
    if old != (scale, transform) {
        tracing::info!("screen {}: scale {scale}, rotation {:?}", o.name(), transform);
    }
}

/// Settings → DISPLAY → PRIMARY (`focus-at-startup`): sakura starts on that screen, and switches to it when
/// it's plugged in or newly chosen — not on every config reload.
fn focus_primary(state: &mut State) {
    let Some(p) = state.cfg.primary() else {
        state.primary_done = None;
        return;
    };
    if state.primary_done.as_deref() == Some(p.as_str()) {
        return;
    }
    match crate::actions::mon_named(state, &p) {
        Some(Some(i)) => {
            state.focus_mon(i);
            state.primary_done = Some(p);
        }
        Some(None) => state.primary_done = Some(p),
        None => {} // not plugged in (yet)
    }
}

/// The scale for a screen with no scale in the config, from its pixel density: laptop panels aim at
/// about 135 dpi per logical pixel, monitors at about 110 (GNOME's and niri's targets), in steps of 0.25,
/// keeping at least 1024 logical pixels across. A 14" 2560×1600 panel (Dell 14 Plus) gets 1.5, a 14"
/// 1920×1200 one 1.25, a 27" 4K monitor 1.5, a 24" 1080p monitor 1.
pub fn auto_scale(name: &str, info: &Info, px_w: i32) -> f64 {
    let (mm_w, mm_h) = info.physical;
    // no size (projectors, some TVs, nested) or nonsense (EDID "aspect ratio" sizes like 16×9 mm)
    if px_w <= 0 || mm_w < 100 || mm_h < 60 {
        return 1.0;
    }
    let dpi = px_w as f64 / (mm_w as f64 / 25.4);
    let laptop = ["eDP", "LVDS", "DSI"].iter().any(|p| name.starts_with(p));
    let target = if laptop { 135.0 } else { 110.0 };
    let mut s = ((dpi / target) * 4.0).round() / 4.0;
    s = s.clamp(1.0, 3.0);
    while s > 1.0 && (px_w as f64 / s) < 1024.0 {
        s -= 0.25;
    }
    s
}

/// A screen's size in logical pixels (mode, turned by its rotation, divided by its scale).
pub fn logical_size(o: &smithay::output::Output) -> (i32, i32) {
    let Some(m) = o.current_mode() else { return (1280, 800) };
    let sz = o.current_transform().transform_size(m.size);
    let s = o.current_scale().fractional_scale();
    ((sz.w as f64 / s).round() as i32, (sz.h as f64 / s).round() as i32)
}

/// Screens left to right in connector order, unless the config gives a position.
fn place(state: &mut State) {
    let mut outs: Vec<smithay::output::Output> = state.output.iter().cloned().collect();
    outs.extend(state.others.iter().filter_map(|m| m.output.clone()));
    outs.sort_by_key(|o| o.name());
    let mut x = 0;
    for o in &outs {
        let (w, _) = logical_size(o);
        let loc = state.cfg.output(&o.name()).position.unwrap_or((x, 0));
        x = x.max(loc.0 + w);
        o.change_current_state(None, None, None, Some(loc.into()));
        state.space.map_output(o, loc);
    }
}

/// Tells a surface (and its subsurfaces) the scale to draw at: integer for old clients, the exact
/// fractional one for clients that support wp-fractional-scale (GTK 4, Qt 6, Firefox, kitty, foot…).
pub fn send_scale(surface: &WlSurface, scale: f64, transform: Transform) {
    let int = scale.ceil() as i32;
    with_surface_tree_downward(
        surface,
        (),
        |_, _, _| TraversalAction::DoChildren(()),
        |s, states, _| {
            send_surface_state(s, states, int, transform);
            with_fractional_scale(states, |fs| fs.set_preferred_scale(scale));
        },
        |_, _, _| true,
    );
}

/// The scale and rotation clients should draw for (nested, the host's flip isn't theirs to do).
pub fn client_state(state: &State) -> Option<(f64, Transform)> {
    let o = state.output.as_ref()?;
    let nested = matches!(state.backend, Some(Backend::Winit(_))) && o.name() == "winit";
    Some((o.current_scale().fractional_scale(), if nested { Transform::Normal } else { o.current_transform() }))
}

/// Every window and bar draws for the screen it is on.
pub fn send_scale_all(state: &mut State) {
    state.for_each_mon(|state| {
        let Some(o) = state.output.clone() else { return };
        let Some((s, t)) = client_state(state) else { return };
        for id in state.layout.all_windows() {
            if let Some(tl) = state.wins.get(&id).and_then(|d| d.window.toplevel().cloned()) {
                send_scale(tl.wl_surface(), s, t);
            }
        }
        for l in smithay::desktop::layer_map_for_output(&o).layers() {
            send_scale(l.wl_surface(), s, t);
        }
        if !state.in_other {
            for w in state.pending.values() {
                if let Some(tl) = w.toplevel() {
                    send_scale(tl.wl_surface(), s, t);
                }
            }
        }
    });
}

/// The scale and rotation for a surface: its window's screen, its bar's screen, else the focused one.
pub fn client_state_for(state: &State, root: &WlSurface) -> Option<(f64, Transform)> {
    let pick = |o: &smithay::output::Output| {
        let nested = matches!(state.backend, Some(Backend::Winit(_))) && o.name() == "winit";
        (o.current_scale().fractional_scale(), if nested { Transform::Normal } else { o.current_transform() })
    };
    if let Some(id) = state.win_id(root) {
        if let Some(Some(i)) = state.mon_of_win(id) {
            return state.others[i].output.as_ref().map(pick);
        }
    }
    for m in &state.others {
        if let Some(o) = &m.output {
            if smithay::desktop::layer_map_for_output(o).layer_for_surface(root, smithay::desktop::WindowSurfaceType::TOPLEVEL).is_some() {
                return Some(pick(o));
            }
        }
    }
    client_state(state)
}

/// `niri msg outputs` — what the Settings app's DISPLAY page reads.
pub fn ipc_outputs(state: &State) -> std::collections::HashMap<String, niri_ipc::Output> {
    let mut m = std::collections::HashMap::new();
    if let Some(o) = &state.output {
        one_output(state, o, &state.out_info, &mut m);
    }
    for x in &state.others {
        if let Some(o) = &x.output {
            one_output(state, o, &x.info, &mut m);
        }
    }
    m
}

fn one_output(state: &State, o: &smithay::output::Output, i: &Info, m: &mut std::collections::HashMap<String, niri_ipc::Output>) {
    let g = state.space.output_geometry(o).unwrap_or_default();
    let nested = matches!(state.backend, Some(Backend::Winit(_))) && o.name() == "winit";
    let modes: Vec<niri_ipc::Mode> = if i.modes.is_empty() {
        let cm = o.current_mode();
        cm.map(|c| vec![niri_ipc::Mode { width: c.size.w as u16, height: c.size.h as u16, refresh_rate: c.refresh as u32, is_preferred: true }])
            .unwrap_or_default()
    } else {
        i.modes.iter().map(|m| niri_ipc::Mode { width: m.0, height: m.1, refresh_rate: m.2, is_preferred: m.3 }).collect()
    };
    let current = if i.modes.is_empty() { (!modes.is_empty()).then_some(0) } else { i.current };
    m.insert(
        o.name(),
        niri_ipc::Output {
            name: o.name(),
            make: if i.make.is_empty() { o.physical_properties().make } else { i.make.clone() },
            model: if i.model.is_empty() { o.physical_properties().model } else { i.model.clone() },
            serial: None,
            physical_size: (i.physical != (0, 0)).then_some(i.physical),
            modes,
            current_mode: current,
            is_custom_mode: false,
            vrr_supported: false,
            vrr_enabled: false,
            logical: Some(niri_ipc::LogicalOutput {
                x: g.loc.x,
                y: g.loc.y,
                width: g.size.w as u32,
                height: g.size.h as u32,
                scale: o.current_scale().fractional_scale(),
                transform: ipc_transform(if nested { Transform::Normal } else { o.current_transform() }),
            }),
        },
    );
}
