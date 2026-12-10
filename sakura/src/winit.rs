//! Running nested: sakura in a window of another Wayland or X11 desktop (for trying it out and testing).

use smithay::{
    backend::{
        renderer::{damage::OutputDamageTracker, gles::GlesRenderer, ImportDma},
        winit::{self, WinitEvent, WinitGraphicsBackend},
    },
    output::{Mode, Output, PhysicalProperties, Subpixel},
    utils::Transform,
};

use crate::state::{Backend, State};

pub struct WinitData {
    pub backend: WinitGraphicsBackend<GlesRenderer>,
    pub damage: OutputDamageTracker,
}

pub fn init(state: &mut State) -> anyhow::Result<()> {
    let (mut backend, winit) = winit::init::<GlesRenderer>().map_err(|e| anyhow::anyhow!("winit: {e}"))?;
    let mode = Mode { size: backend.window_size(), refresh: 60_000 };
    let output = Output::new(
        "winit".to_string(),
        PhysicalProperties { size: (0, 0).into(), subpixel: Subpixel::Unknown, make: "shdntw".into(), model: "sakura nested".into(), serial_number: "0".into() },
    );
    let _global = output.create_global::<State>(&state.dh);
    output.change_current_state(Some(mode), Some(Transform::Flipped180), None, Some((0, 0).into()));
    output.set_preferred(mode);
    state.space.map_output(&output, (0, 0));
    state.output = Some(output.clone());

    // dmabuf for clients that render on the GPU
    let formats = backend.renderer().dmabuf_formats();
    state.dmabuf_state.create_global::<State>(&state.dh, formats);

    // testing several screens without the hardware: SAKURA_EXTRA_OUTPUTS="HDMI-A-1:1920x1080:527x296,…"
    // adds screens that aren't shown (no window of their own) but are laid out, listed by `niri msg
    // outputs`, can be focused and moved to, and can be captured with screenshot-screen
    for spec in std::env::var("SAKURA_EXTRA_OUTPUTS").unwrap_or_default().split(',').filter(|x| !x.is_empty()) {
        let parts: Vec<&str> = spec.split(':').collect();
        let name = parts[0].to_string();
        let px = parts.get(1).and_then(|m| m.split_once('x')).and_then(|(w, h)| Some((w.parse::<i32>().ok()?, h.parse::<i32>().ok()?))).unwrap_or((1920, 1080));
        let mm = parts.get(2).and_then(|m| m.split_once('x')).and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))).unwrap_or((0, 0));
        let o = Output::new(name.clone(), PhysicalProperties { size: (mm.0 as i32, mm.1 as i32).into(), subpixel: Subpixel::Unknown, make: "shdntw".into(), model: "virtual".into(), serial_number: "0".into() });
        let _ = o.create_global::<State>(&state.dh);
        let m = Mode { size: px.into(), refresh: 60_000 };
        o.change_current_state(Some(m), Some(Transform::Normal), None, Some((0, 0).into()));
        o.set_preferred(m);
        state.space.map_output(&o, (0, 0));
        state.others.push(crate::state::Mon {
            output: Some(o),
            info: crate::output::Info { make: String::new(), model: "virtual".into(), physical: mm, modes: vec![], current: None },
            layout: crate::layout::Layout::new(state.cfg.layout.clone()),
            placed: vec![],
            deco: Default::default(),
        });
    }

    let damage = OutputDamageTracker::from_output(&output);
    state.backend = Some(Backend::Winit(WinitData { backend, damage }));
    // the config's scale for the nested screen from the start, not only after the first resize
    crate::output::apply(state);

    state.lh.insert_source(winit, move |event, _, state| match event {
        WinitEvent::Resized { size, .. } => {
            output.change_current_state(Some(Mode { size, refresh: 60_000 }), None, None, None);
            crate::output::apply(state);
        }
        WinitEvent::Input(event) => crate::input::process_input_event(state, event),
        WinitEvent::Redraw => {
            state.redraw = true;
        }
        WinitEvent::CloseRequested => state.signal.stop(),
        _ => {}
    }).map_err(|e| anyhow::anyhow!("{}", e.error))?;
    Ok(())
}

/// Draws a frame if something changed.
pub fn render(state: &mut State) {
    let Some(Backend::Winit(mut d)) = state.backend.take() else { return };
    let age = d.backend.buffer_age().unwrap_or(0);
    let ok = match d.backend.bind() {
        Ok((renderer, mut fb)) => {
            // the window shows the "winit" screen, whichever screen is focused
            let els = match state.others.iter().position(|m| m.output.as_ref().map(|o| o.name() == "winit").unwrap_or(false)) {
                Some(i) => state.with_mon(i, |s| crate::render::build(s, renderer)),
                None => crate::render::build(state, renderer),
            };
            match d.damage.render_output(renderer, &mut fb, age, &els, crate::render::rgba(crate::render::VOID, 1.0)) {
                Ok(r) => Some(r.damage.cloned()),
                Err(e) => {
                    tracing::warn!("render: {e:?}");
                    None
                }
            }
        }
        Err(e) => {
            tracing::warn!("bind: {e}");
            None
        }
    };
    if let Some(damage) = ok {
        let _ = d.backend.submit(damage.as_deref());
    }
    d.backend.window().request_redraw();
    state.backend = Some(Backend::Winit(d));
    crate::frame_done(state);
}
