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

/// Applies scale / rotation / resolution from the config to the screen. Called at start and on reload.
pub fn apply(state: &mut State) {
    let Some(o) = state.output.clone() else { return };
    let cfg = state.cfg.output(&o.name());
    let scale = cfg.scale.unwrap_or(1.0);
    let nested = matches!(state.backend, Some(Backend::Winit(_)));
    // nested, the host window already turns the picture: only the scale applies
    let transform = if nested { Transform::Flipped180 } else { transform_from(cfg.transform.as_deref().unwrap_or("normal")) };

    let mut mode = None;
    if !nested {
        if let Some(i) = wanted_mode(&state.out_info, cfg.mode) {
            if state.out_info.current != Some(i) && crate::udev::use_mode(state, i) {
                state.out_info.current = Some(i);
            }
            let m = state.out_info.modes[state.out_info.current.unwrap_or(i)];
            mode = Some(WlMode { size: (m.0 as i32, m.1 as i32).into(), refresh: m.2 as i32 });
        }
    }
    let old = (o.current_scale().fractional_scale(), o.current_transform());
    o.change_current_state(mode, Some(transform), Some(Scale::Fractional(scale)), None);
    if old != (scale, transform) {
        tracing::info!("screen {}: scale {scale}, rotation {:?}", o.name(), transform);
    }
    state.space.map_output(&o, (0, 0));
    state.layer_arrange();
    send_scale_all(state);
    state.relayout();
    state.redraw = true;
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
    let nested = matches!(state.backend, Some(Backend::Winit(_)));
    Some((o.current_scale().fractional_scale(), if nested { Transform::Normal } else { o.current_transform() }))
}

pub fn send_scale_all(state: &State) {
    let Some(o) = &state.output else { return };
    let Some((s, t)) = client_state(state) else { return };
    for d in state.wins.values() {
        if let Some(tl) = d.window.toplevel() {
            send_scale(tl.wl_surface(), s, t);
        }
    }
    for w in state.pending.values() {
        if let Some(tl) = w.toplevel() {
            send_scale(tl.wl_surface(), s, t);
        }
    }
    for l in smithay::desktop::layer_map_for_output(o).layers() {
        send_scale(l.wl_surface(), s, t);
    }
}

/// `niri msg outputs` — what the Settings app's DISPLAY page reads.
pub fn ipc_outputs(state: &State) -> std::collections::HashMap<String, niri_ipc::Output> {
    let mut m = std::collections::HashMap::new();
    let Some(o) = &state.output else { return m };
    let i = &state.out_info;
    let g = state.space.output_geometry(o).unwrap_or_default();
    let nested = matches!(state.backend, Some(Backend::Winit(_)));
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
    m
}
