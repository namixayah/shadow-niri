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

    let damage = OutputDamageTracker::from_output(&output);
    state.backend = Some(Backend::Winit(WinitData { backend, damage }));

    state.lh.insert_source(winit, move |event, _, state| match event {
        WinitEvent::Resized { size, .. } => {
            output.change_current_state(Some(Mode { size, refresh: 60_000 }), None, None, None);
            state.layer_arrange();
            state.relayout();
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
            let els = crate::render::build(state, renderer);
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
