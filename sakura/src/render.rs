//! What sakura puts on screen, front to back: cursor, lock screen / password prompt, overlay layers, a
//! full-screen window, top layers (the bar), floating then tiled windows with their 端/窓 title bars and
//! prism focus edges, bottom and background layers.

use std::collections::HashMap;

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                solid::{SolidColorBuffer, SolidColorRenderElement},
                surface::{render_elements_from_surface_tree, WaylandSurfaceRenderElement},
                AsRenderElements, Kind,
            },
            gles::GlesRenderer,
        },
    },
    desktop::{layer_map_for_output, PopupManager},
    input::pointer::{CursorImageAttributes, CursorImageStatus},
    output::Output,
    utils::{Physical, Point, Scale, Transform},
    wayland::{compositor::with_states, shell::wlr_layer::Layer},
};

use crate::{
    layout::Rect,
    state::State,
    text::{hex, Style, Text},
};

smithay::backend::renderer::element::render_elements! {
    pub Elem<=GlesRenderer>;
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Solid=SolidColorRenderElement,
    Mem=MemoryRenderBufferRenderElement<GlesRenderer>,
}

pub const VOID: &str = "#141414";
pub const SURF: &str = "#1A1A1A";
pub const LINE: &str = "#2C2C2C";
pub const DIM: &str = "#8E8E8A";
pub const FG: &str = "#ECECE8";
pub const EMBER: &str = "#E8491D";
pub const PRISM: [&str; 4] = ["#FF2E88", "#2EE86B", "#22E5F0", "#FFB31A"];
pub const CYAN: &str = "#22E5F0";
pub const AMBER: &str = "#FFB31A";

pub fn rgba(c: &str, a: f32) -> [f32; 4] {
    let h = hex(c);
    [h[0] as f32 / 255.0 * a, h[1] as f32 / 255.0 * a, h[2] as f32 / 255.0 * a, a]
}

/// Solid rectangles that keep their identity between frames (so damage tracking works).
#[derive(Default)]
pub struct Deco {
    rects: HashMap<String, SolidColorBuffer>,
    used: Vec<String>,
    cursor: Option<(MemoryRenderBuffer, (i32, i32))>,
    cursor_tried: bool,
}

impl Deco {
    pub fn begin(&mut self) {
        self.used.clear();
    }
    pub fn end(&mut self) {
        let used = std::mem::take(&mut self.used);
        self.rects.retain(|k, _| used.contains(k));
        self.used = used;
    }
    pub fn rect(&mut self, key: &str, r: Rect, color: [f32; 4]) -> Elem {
        let size = (r.w.round().max(1.0) as i32, r.h.round().max(1.0) as i32);
        let b = self.rects.entry(key.to_string()).or_insert_with(|| SolidColorBuffer::new(size, color));
        b.update(size, color);
        self.used.push(key.to_string());
        Elem::Solid(SolidColorRenderElement::from_buffer(
            b,
            Point::<i32, Physical>::from((r.x.round() as i32, r.y.round() as i32)),
            1.0,
            1.0,
            Kind::Unspecified,
        ))
    }
}

pub fn text_el(r: &mut GlesRenderer, text: &mut Text, style: Style, s: &str, px: f32, color: &str, x: f64, y: f64) -> Option<(Elem, i32, i32)> {
    let (buf, (w, h)) = text.render(style, s, px, hex(color))?;
    let e = MemoryRenderBufferRenderElement::from_buffer(r, (x, y), &buf, None, None, None, Kind::Unspecified).ok()?;
    Some((Elem::Mem(e), w, h))
}

/// Terminal apps get the 端 badge, everything else 窓.
pub fn is_tui(app_id: &str) -> bool {
    let a = app_id.to_ascii_lowercase();
    ["kitty", "foot", "footclient", "alacritty", "org.wezfurlong.wezterm", "com.mitchellh.ghostty", "xterm", "wezterm", "st-256color", "urxvt", "ghostty"]
        .contains(&a.as_str())
        || a.starts_with("shdntw.tui.")
}

fn load_cursor() -> Option<(MemoryRenderBuffer, (i32, i32))> {
    let theme = std::env::var("XCURSOR_THEME").unwrap_or_else(|_| "Adwaita".into());
    let size: u32 = std::env::var("XCURSOR_SIZE").ok().and_then(|s| s.parse().ok()).unwrap_or(24);
    let t = xcursor::CursorTheme::load(&theme);
    let path = ["default", "left_ptr"].iter().find_map(|n| t.load_icon(n)).or_else(|| {
        xcursor::CursorTheme::load("default").load_icon("left_ptr")
    })?;
    let data = std::fs::read(path).ok()?;
    let imgs = xcursor::parser::parse_xcursor(&data)?;
    let img = imgs.iter().min_by_key(|i| (i.size as i64 - size as i64).abs())?;
    let buf = MemoryRenderBuffer::from_slice(&img.pixels_rgba, Fourcc::Abgr8888, (img.width as i32, img.height as i32), 1, Transform::Normal, None);
    Some((buf, (img.xhot as i32, img.yhot as i32)))
}

fn layer_elems(r: &mut GlesRenderer, output: &Output, layer: Layer, og: Point<i32, Physical>, out: &mut Vec<Elem>) {
    let map = layer_map_for_output(output);
    for l in map.layers_on(layer).rev() {
        let Some(g) = map.layer_geometry(l) else { continue };
        let loc = og + g.loc.to_physical(1);
        let els: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = l.render_elements(r, loc, Scale::from(1.0), 1.0);
        out.extend(els.into_iter().map(Elem::Surface));
    }
}

/// Builds the frame for the (single, primary) output.
pub fn build(state: &mut State, r: &mut GlesRenderer) -> Vec<Elem> {
    let mut out: Vec<Elem> = vec![];
    let Some(output) = state.output.clone() else { return out };
    state.deco.begin();
    let og: Point<i32, Physical> = state.space.output_geometry(&output).map(|g| g.loc.to_physical(1)).unwrap_or_default();

    // ---- cursor
    let ptr = state.pointer.current_location();
    let cursor_loc: Point<i32, Physical> = (ptr.x.round() as i32, ptr.y.round() as i32).into();
    match &state.cursor_status {
        CursorImageStatus::Surface(s) => {
            let hot = with_states(s, |st| {
                st.data_map.get::<std::sync::Mutex<CursorImageAttributes>>().map(|a| a.lock().unwrap().hotspot).unwrap_or_default()
            });
            let els: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = render_elements_from_surface_tree(
                r,
                s,
                cursor_loc - hot.to_physical(1),
                Scale::from(1.0),
                1.0,
                Kind::Cursor,
            );
            out.extend(els.into_iter().map(Elem::Surface));
        }
        CursorImageStatus::Hidden => {}
        CursorImageStatus::Named(_) => {
            if !state.deco.cursor_tried {
                state.deco.cursor_tried = true;
                state.deco.cursor = load_cursor();
            }
            if let Some((buf, (hx, hy))) = state.deco.cursor.clone() {
                if let Ok(e) = MemoryRenderBufferRenderElement::from_buffer(
                    r,
                    ((cursor_loc.x - hx) as f64, (cursor_loc.y - hy) as f64),
                    &buf,
                    None,
                    None,
                    None,
                    Kind::Cursor,
                ) {
                    out.push(Elem::Mem(e));
                }
            } else {
                out.push(state.deco.rect("cursor", Rect::new(ptr.x, ptr.y, 8.0, 14.0), rgba(FG, 1.0)));
            }
        }
    }

    let full = state.full_rect();

    // ---- lock screen: nothing of the desktop is drawn
    if state.lock.active() {
        let lock_els = crate::lock::elements(state, r, full);
        out.extend(lock_els);
        state.deco.end();
        return out;
    }
    // ---- polkit password prompt over a dimmed desktop
    if state.prompt.is_some() {
        let p = crate::polkit::elements(state, r, full);
        out.extend(p);
    }

    layer_elems(r, &output, Layer::Overlay, og, &mut out);

    let placed = state.placed.clone();
    let fullscreen = placed.iter().find(|p| p.fullscreen).copied();
    if let Some(p) = fullscreen {
        if let Some(d) = state.wins.get(&p.id) {
            let loc = state.space.element_location(&d.window).unwrap_or_default().to_physical(1);
            let els: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = d.window.render_elements(r, loc, Scale::from(1.0), 1.0);
            out.extend(els.into_iter().map(Elem::Surface));
            out.push(state.deco.rect("fs-bg", full, rgba("#000000", 1.0)));
        }
        layer_elems(r, &output, Layer::Background, og, &mut out);
        state.deco.end();
        return out;
    }

    layer_elems(r, &output, Layer::Top, og, &mut out);

    // floating windows (front first), then tiled ones; popups come with their window
    let mut order: Vec<_> = placed.iter().filter(|p| p.floating).rev().copied().collect();
    order.extend(placed.iter().filter(|p| !p.floating).copied());
    // the focused floating window first
    if let Some(i) = order.iter().position(|p| p.focused && p.floating) {
        let f = order.remove(i);
        order.insert(0, f);
    }
    for p in order {
        let Some(d) = state.wins.get(&p.id) else { continue };
        let window = d.window.clone();
        let (app, title) = State::app_id_title(&window);
        let loc = state.space.element_location(&window).unwrap_or_default().to_physical(1);
        let popups: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = {
            // popups above the window itself
            let mut v = vec![];
            if let Some(t) = window.toplevel() {
                for (popup, ploc) in PopupManager::popups_for_surface(t.wl_surface()) {
                    let geo = window.geometry();
                    let at = loc + (geo.loc + ploc - popup.geometry().loc).to_physical(1);
                    v.extend(render_elements_from_surface_tree(r, popup.wl_surface(), at, Scale::from(1.0), 1.0, Kind::Unspecified));
                }
            }
            v
        };
        out.extend(popups.into_iter().map(Elem::Surface));
        let els: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = window
            .toplevel()
            .map(|t| render_elements_from_surface_tree(r, t.wl_surface(), loc, Scale::from(1.0), 1.0, Kind::Unspecified))
            .unwrap_or_default();
        out.extend(els.into_iter().map(Elem::Surface));
        title_bar(state, r, p.id, &app, &title, p.tile, p.focused, &mut out);
    }

    layer_elems(r, &output, Layer::Bottom, og, &mut out);
    layer_elems(r, &output, Layer::Background, og, &mut out);
    state.deco.end();
    out
}

/// The mockup's bar on every window: 端 TUI (cyan) or 窓 GUI (amber), the title, the app; a prism strip and
/// an ember edge when focused.
#[allow(clippy::too_many_arguments)]
fn title_bar(state: &mut State, r: &mut GlesRenderer, id: u64, app: &str, title: &str, tile: Rect, focused: bool, out: &mut Vec<Elem>) {
    let bh = state.cfg.layout.bar_h;
    let tui = is_tui(app);
    let (badge, label, bc) = if tui { ("端", "TUI", CYAN) } else { ("窓", "GUI", AMBER) };
    let k = |s: &str| format!("{id}-{s}");
    let mut front: Vec<Elem> = vec![];
    // text first (front), then shapes
    let pad = 6.0;
    let bx = tile.x + pad;
    let by = tile.y + (bh - 16.0) / 2.0;
    if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Face, badge, 13.0, VOID, bx + 1.5, by - 0.5) {
        front.push(e);
    }
    let mut x = bx + 16.0 + 8.0;
    if let Some((e, w, _)) = text_el(r, &mut state.text, Style::Mono, label, 10.0, bc, x, by + 1.0) {
        front.push(e);
        x += w as f64 + 10.0;
    }
    let right = if app.is_empty() { String::new() } else { app.to_string() };
    let rw = if right.is_empty() { 0 } else { state.text.width(Style::Mono, &right, 10.0) + 12 };
    let tw = (tile.x + tile.w - x - rw as f64 - 8.0).max(0.0) as i32;
    let t = state.text.fit(Style::Mono, if title.is_empty() { app } else { title }, 11.0, tw);
    if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Mono, &t, 11.0, if focused { FG } else { DIM }, x, by) {
        front.push(e);
    }
    if !right.is_empty() && tile.w > 260.0 {
        if let Some((e, w, _)) = text_el(r, &mut state.text, Style::Mono, &right, 10.0, DIM, 0.0, 0.0) {
            drop(e);
            if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Mono, &right, 10.0, DIM, tile.x + tile.w - w as f64 - 8.0, by + 1.0) {
                front.push(e);
            }
        }
    }
    out.extend(front);
    // badge square
    out.push(state.deco.rect(&k("badge"), Rect::new(bx, by, 16.0, 16.0), rgba(bc, 1.0)));
    if focused {
        for (i, c) in PRISM.iter().enumerate() {
            out.push(state.deco.rect(&k(&format!("p{i}")), Rect::new(tile.x + i as f64 * 14.0, tile.y + bh - 2.0, 14.0, 2.0), rgba(c, 1.0)));
        }
    }
    out.push(state.deco.rect(&k("line"), Rect::new(tile.x, tile.y + bh - 1.0, tile.w, 1.0), rgba(LINE, 1.0)));
    out.push(state.deco.rect(&k("bar"), Rect::new(tile.x, tile.y, tile.w, bh), rgba(if focused { "#1E1E1E" } else { SURF }, 0.97)));
    // the edge: ember when focused
    let (c, a) = if focused { (EMBER, 1.0) } else { (LINE, 1.0) };
    let w = if focused { 2.0 } else { 1.0 };
    out.push(state.deco.rect(&k("et"), Rect::new(tile.x - w, tile.y - w, tile.w + 2.0 * w, w), rgba(c, a)));
    out.push(state.deco.rect(&k("eb"), Rect::new(tile.x - w, tile.y + tile.h, tile.w + 2.0 * w, w), rgba(c, a)));
    out.push(state.deco.rect(&k("el"), Rect::new(tile.x - w, tile.y, w, tile.h), rgba(c, a)));
    out.push(state.deco.rect(&k("er"), Rect::new(tile.x + tile.w, tile.y, w, tile.h), rgba(c, a)));
}
