//! Running on real hardware: a seat from logind/seatd (libseat), the GPU through DRM/KMS with GBM + EGL,
//! keyboard / mouse / touchpad through libinput, VT switching. One screen: the first connected one
//! (laptop panel or first monitor); more screens are on the list for later.

use std::{os::fd::OwnedFd, path::Path, time::Duration};

use smithay::{
    backend::{
        allocator::{
            gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
            Fourcc,
        },
        drm::{
            compositor::{DrmCompositor, FrameFlags},
            exporter::gbm::{GbmFramebufferExporter, NodeFilter},
            DrmDevice, DrmDeviceFd, DrmEvent, DrmNode, NodeType,
        },
        egl::{EGLContext, EGLDisplay},
        input::InputEvent,
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::{gles::GlesRenderer, ImportDma},
        session::{libseat::LibSeatSession, Event as SessionEvent, Session},
        udev::{self, UdevBackend, UdevEvent},
    },
    output::{Mode as WlMode, Output, PhysicalProperties},
    reexports::{
        calloop::timer::{TimeoutAction, Timer},
        drm::control::{connector, crtc, ModeTypeFlags},
        input::{DeviceCapability, Libinput},
        rustix::fs::OFlags,
    },
    utils::DeviceFd,
    wayland::dmabuf::DmabufFeedbackBuilder,
};
use smithay::reexports::drm::Device as _;
use smithay_drm_extras::drm_scanner::{DrmScanEvent, DrmScanner};

use crate::state::{Backend, State};

type Comp = DrmCompositor<GbmAllocator<DrmDeviceFd>, GbmFramebufferExporter<DrmDeviceFd>, (), DrmDeviceFd>;

pub struct UdevData {
    pub session: LibSeatSession,
    pub renderer: GlesRenderer,
    drm: DrmDevice,
    gbm: GbmDevice<DrmDeviceFd>,
    node: DrmNode,
    scanner: DrmScanner,
    comp: Option<(Comp, crtc::Handle, connector::Handle)>,
    /// a frame is queued and its vblank hasn't come yet
    pending: bool,
    libinput: Libinput,
    pub power_off: bool,
    /// the screen's modes, in the order out_info lists them
    modes: Vec<smithay::reexports::drm::control::Mode>,
    /// touchpads, so a Settings change applies without replugging
    touchpads: Vec<smithay::reexports::input::Device>,
}

pub fn init(state: &mut State) -> anyhow::Result<()> {
    let (session, notifier) = LibSeatSession::new().map_err(|e| anyhow::anyhow!("no seat (logind/seatd): {e}"))?;
    let seat = session.seat();
    let gpu = std::env::var("SAKURA_DRM_DEVICE")
        .ok()
        .map(Into::into)
        .or_else(|| udev::primary_gpu(&seat).ok().flatten())
        .or_else(|| udev::all_gpus(&seat).ok().and_then(|v| v.into_iter().next()))
        .ok_or_else(|| anyhow::anyhow!("no GPU found"))?;
    tracing::info!("GPU {}", gpu.display());

    let mut session2 = session.clone();
    let fd: OwnedFd = session2
        .open(&gpu, OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK)
        .map_err(|e| anyhow::anyhow!("open {}: {e}", gpu.display()))?;
    let fd = DrmDeviceFd::new(DeviceFd::from(fd));
    let (drm, drm_notifier) = DrmDevice::new(fd.clone(), true)?;
    let gbm = GbmDevice::new(fd)?;
    let node = DrmNode::from_path(&gpu)?;

    let display = unsafe { EGLDisplay::new(gbm.clone())? };
    let ctx = EGLContext::new(&display)?;
    let renderer = unsafe { GlesRenderer::new(ctx)? };

    // dmabuf for GPU clients
    let formats = renderer.dmabuf_formats();
    let render_node = node.node_with_type(NodeType::Render).and_then(|n| n.ok()).unwrap_or(node);
    match DmabufFeedbackBuilder::new(render_node.dev_id(), formats.clone()).build() {
        Ok(fb) => {
            state.dmabuf_state.create_global_with_default_feedback::<State>(&state.dh, &fb);
        }
        Err(_) => {
            state.dmabuf_state.create_global::<State>(&state.dh, formats);
        }
    }

    // input
    let mut libinput = Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.clone().into());
    libinput.udev_assign_seat(&seat).map_err(|_| anyhow::anyhow!("libinput seat"))?;
    let li_backend = LibinputInputBackend::new(libinput.clone());

    state.backend = Some(Backend::Udev(UdevData {
        session,
        renderer,
        drm,
        gbm,
        node,
        scanner: DrmScanner::new(),
        comp: None,
        pending: false,
        libinput,
        power_off: false,
        modes: vec![],
        touchpads: vec![],
    }));
    scan(state);

    state.lh.insert_source(li_backend, |mut event, _, state| {
        if let InputEvent::DeviceAdded { device } = &mut event {
            if device.config_tap_finger_count() > 0 {
                touchpad(device, &state.cfg.touchpad);
                if let Some(Backend::Udev(u)) = &mut state.backend {
                    u.touchpads.push(device.clone());
                }
            }
            if device.has_capability(DeviceCapability::Pointer) {
                let _ = device.config_accel_set_profile(smithay::reexports::input::AccelProfile::Adaptive);
            }
        }
        if let InputEvent::DeviceRemoved { device } = &event {
            if let Some(Backend::Udev(u)) = &mut state.backend {
                u.touchpads.retain(|d| d != device);
            }
        }
        if let Some(Backend::Udev(u)) = &mut state.backend {
            if u.power_off && matches!(event, InputEvent::Keyboard { .. } | InputEvent::PointerButton { .. } | InputEvent::PointerMotion { .. }) {
                u.power_off = false;
                state.redraw = true;
            }
        }
        crate::input::process_input_event(state, event);
    }).map_err(|e| anyhow::anyhow!("{}", e.error))?;

    state.lh.insert_source(drm_notifier, |event, _, state| match event {
        DrmEvent::VBlank(_) => {
            if let Some(Backend::Udev(u)) = &mut state.backend {
                if let Some((c, _, _)) = &mut u.comp {
                    let _ = c.frame_submitted();
                }
                u.pending = false;
            }
            crate::frame_done(state);
        }
        DrmEvent::Error(e) => tracing::warn!("drm: {e}"),
    }).map_err(|e| anyhow::anyhow!("{}", e.error))?;

    state.lh.insert_source(notifier, |event, _, state| {
        let Some(Backend::Udev(u)) = &mut state.backend else { return };
        match event {
            SessionEvent::PauseSession => {
                tracing::info!("VT left");
                u.libinput.suspend();
                u.drm.pause();
            }
            SessionEvent::ActivateSession => {
                tracing::info!("VT back");
                let _ = u.libinput.resume();
                let _ = u.drm.activate(false);
                if let Some((c, _, _)) = &mut u.comp {
                    let _ = c.reset_state();
                }
                u.pending = false;
                state.redraw = true;
            }
        }
    }).map_err(|e| anyhow::anyhow!("{}", e.error))?;

    // monitors plugged / unplugged
    let udev_backend = UdevBackend::new(&seat)?;
    state.lh.insert_source(udev_backend, |event, _, state| {
        if let UdevEvent::Changed { .. } = event {
            scan(state);
        }
    }).map_err(|e| anyhow::anyhow!("{}", e.error))?;

    // a frame never confirmed (driver hiccup) must not freeze the screen
    state.lh.insert_source(Timer::from_duration(Duration::from_millis(500)), |_, _, state| {
        if let Some(Backend::Udev(u)) = &mut state.backend {
            if u.pending {
                u.pending = false;
                state.redraw = true;
            }
        }
        TimeoutAction::ToDuration(Duration::from_millis(500))
    }).map_err(|e| anyhow::anyhow!("{}", e.error))?;
    Ok(())
}

/// (Re)connects the screen: the first connected connector with a CRTC.
fn scan(state: &mut State) {
    let Some(Backend::Udev(u)) = &mut state.backend else { return };
    let Ok(res) = u.scanner.scan_connectors(&u.drm) else { return };
    let mut connect = None;
    for ev in res {
        match ev {
            DrmScanEvent::Connected { connector, crtc: Some(crtc) } => {
                if u.comp.is_none() && connect.is_none() {
                    connect = Some((connector, crtc));
                }
            }
            DrmScanEvent::Disconnected { connector, .. } => {
                if u.comp.as_ref().map(|(_, _, c)| *c == connector.handle()).unwrap_or(false) {
                    u.comp = None;
                    tracing::info!("screen unplugged");
                }
            }
            _ => {}
        }
    }
    // the screen went away but another is connected: take it
    if u.comp.is_none() && connect.is_none() {
        for (conn, crtc) in u.scanner.crtcs() {
            if conn.state() == connector::State::Connected {
                connect = Some((conn.clone(), crtc));
                break;
            }
        }
    }
    let Some((conn, crtc)) = connect else { return };
    let modes = conn.modes();
    if modes.is_empty() {
        return;
    }
    let name = format!("{}-{}", conn.interface().as_str(), conn.interface_id());
    // what Settings → DISPLAY lists, and the mode the config asks for (else the preferred one)
    let (pw, ph) = conn.size().unwrap_or((0, 0));
    state.out_info = crate::output::Info {
        make: String::new(),
        model: name.clone(),
        physical: (pw, ph),
        modes: modes
            .iter()
            .map(|m| {
                let (w, h) = m.size();
                (w, h, WlMode::from(*m).refresh as u32, m.mode_type().contains(ModeTypeFlags::PREFERRED))
            })
            .collect(),
        current: None,
    };
    u.modes = modes.to_vec();
    let want = crate::output::wanted_mode(&state.out_info, state.cfg.output(&name).mode).unwrap_or(0);
    state.out_info.current = Some(want);
    let mode = modes[want];
    let wl_mode = WlMode::from(mode);

    let output = match state.output.clone() {
        Some(o) => o,
        None => {
            let o = Output::new(
                name.clone(),
                PhysicalProperties {
                    size: (pw as i32, ph as i32).into(),
                    subpixel: smithay::output::Subpixel::Unknown,
                    make: "shdntw".into(),
                    model: name.clone(),
                    serial_number: "0".into(),
                },
            );
            let _ = o.create_global::<State>(&state.dh);
            o
        }
    };
    if let Some(p) = state.out_info.modes.iter().position(|m| m.3) {
        output.set_preferred(WlMode::from(u_mode_at(state, p).unwrap_or(mode)));
    }
    output.change_current_state(Some(wl_mode), None, None, Some((0, 0).into()));
    state.space.map_output(&output, (0, 0));
    state.output = Some(output.clone());

    let Some(Backend::Udev(u)) = &mut state.backend else { return };
    let surface = match u.drm.create_surface(crtc, mode, &[conn.handle()]) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("screen {name}: {e}");
            return;
        }
    };
    let allocator = GbmAllocator::new(u.gbm.clone(), GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT);
    let exporter = GbmFramebufferExporter::new(u.gbm.clone(), NodeFilter::from(u.node));
    let mut planes = u.drm.planes(&crtc).ok();
    // overlay planes on NVIDIA break
    if let Ok(drv) = u.drm.get_driver() {
        if drv.name().to_string_lossy().to_lowercase().contains("nvidia") {
            if let Some(p) = &mut planes {
                p.overlay.clear();
            }
        }
    }
    let render_formats = u.renderer.egl_context().dmabuf_render_formats().clone();
    match DrmCompositor::new(
        &output,
        surface,
        planes,
        allocator,
        exporter,
        [Fourcc::Argb8888, Fourcc::Xrgb8888, Fourcc::Abgr8888],
        render_formats,
        (64, 64).into(),
        Some(u.gbm.clone()),
    ) {
        Ok(c) => {
            tracing::info!("screen {name} {}x{}", mode.size().0, mode.size().1);
            u.comp = Some((c, crtc, conn.handle()));
            u.pending = false;
        }
        Err(e) => tracing::warn!("screen {name}: {e:?}"),
    }
    // scale and rotation from the config
    crate::output::apply(state);
}

fn u_mode_at(state: &State, i: usize) -> Option<smithay::reexports::drm::control::Mode> {
    match &state.backend {
        Some(Backend::Udev(u)) => u.modes.get(i).copied(),
        _ => None,
    }
}

/// Switches the screen to mode `i` (Settings → DISPLAY → MODE). Returns true if it took.
pub fn use_mode(state: &mut State, i: usize) -> bool {
    let Some(Backend::Udev(u)) = &mut state.backend else { return false };
    let Some(m) = u.modes.get(i).copied() else { return false };
    let Some((c, _, _)) = &mut u.comp else { return false };
    match c.use_mode(m) {
        Ok(()) => {
            u.pending = false;
            let (w, h) = m.size();
            tracing::info!("screen mode {w}x{h}@{}", m.vrefresh());
            true
        }
        Err(e) => {
            tracing::warn!("screen mode {:?}: {e:?}", m.size());
            false
        }
    }
}

pub fn render(state: &mut State) {
    let Some(Backend::Udev(mut u)) = state.backend.take() else { return };
    if u.pending || u.comp.is_none() || !u.session.is_active() {
        state.backend = Some(Backend::Udev(u));
        return;
    }
    let els = if u.power_off { vec![] } else { crate::render::build(state, &mut u.renderer) };
    let (c, _, _) = u.comp.as_mut().unwrap();
    match c.render_frame(&mut u.renderer, &els, crate::render::rgba(crate::render::VOID, 1.0), FrameFlags::DEFAULT) {
        Ok(r) => {
            if !r.is_empty {
                match c.queue_frame(()) {
                    Ok(()) => u.pending = true,
                    Err(e) => tracing::warn!("queue: {e:?}"),
                }
            }
        }
        Err(e) => tracing::warn!("render: {e:?}"),
    }
    let pending = u.pending;
    state.backend = Some(Backend::Udev(u));
    if !pending {
        // nothing changed on screen: still answer the clients' frame callbacks, a frame later
        let _ = state.lh.insert_source(Timer::from_duration(Duration::from_millis(16)), |_, _, state| {
            crate::frame_done(state);
            TimeoutAction::Drop
        });
    }
}

fn touchpad(d: &mut smithay::reexports::input::Device, t: &crate::config::Touchpad) {
    let _ = d.config_tap_set_enabled(t.tap);
    let _ = d.config_scroll_set_natural_scroll_enabled(t.natural_scroll);
    let _ = d.config_dwt_set_enabled(true);
}

/// Touchpad settings from the (reloaded) config.
pub fn touchpads(state: &mut State) {
    let t = state.cfg.touchpad.clone();
    if let Some(Backend::Udev(u)) = &mut state.backend {
        for d in &mut u.touchpads {
            touchpad(d, &t);
        }
    }
}

pub fn change_vt(state: &mut State, vt: i32) {
    if let Some(Backend::Udev(u)) = &mut state.backend {
        if let Err(e) = u.session.change_vt(vt) {
            tracing::warn!("VT {vt}: {e}");
        }
    }
}

pub fn dev_exists(p: &str) -> bool {
    Path::new(p).exists()
}
