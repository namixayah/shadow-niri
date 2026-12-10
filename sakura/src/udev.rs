//! Running on real hardware: a seat from logind/seatd (libseat), the GPU through DRM/KMS with GBM + EGL,
//! keyboard / mouse / touchpad through libinput, VT switching. Every connected screen gets its own CRTC,
//! DRM compositor and workspaces; screens can be plugged in and out while running.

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
    surfs: Vec<Surf>,
    libinput: Libinput,
    pub power_off: bool,
    /// touchpads, so a Settings change applies without replugging
    touchpads: Vec<smithay::reexports::input::Device>,
}

/// One lit screen.
struct Surf {
    comp: Comp,
    crtc: crtc::Handle,
    conn: connector::Handle,
    name: String,
    global: smithay::reexports::wayland_server::backend::GlobalId,
    /// a frame is queued and its vblank hasn't come yet
    pending: bool,
    /// a redraw was asked for while a frame was pending: draw again at the vblank (the cursor would lag
    /// behind the pointer otherwise)
    skipped: bool,
    /// the screen's modes, in the order its Info lists them
    modes: Vec<smithay::reexports::drm::control::Mode>,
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
        surfs: vec![],
        libinput,
        power_off: false,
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
        DrmEvent::VBlank(crtc) => {
            let mut again = false;
            if let Some(Backend::Udev(u)) = &mut state.backend {
                if let Some(sf) = u.surfs.iter_mut().find(|sf| sf.crtc == crtc) {
                    let _ = sf.comp.frame_submitted();
                    sf.pending = false;
                    again = std::mem::take(&mut sf.skipped);
                }
            }
            if again {
                state.redraw = true;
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
                for sf in &mut u.surfs {
                    let _ = sf.comp.reset_state();
                    sf.pending = false;
                }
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
            for sf in &mut u.surfs {
                if sf.pending {
                    sf.pending = false;
                    state.redraw = true;
                }
            }
        }
        TimeoutAction::ToDuration(Duration::from_millis(500))
    }).map_err(|e| anyhow::anyhow!("{}", e.error))?;
    Ok(())
}

/// Screens plugged in or out: light each new one, drop the ones that went away.
fn scan(state: &mut State) {
    let Some(Backend::Udev(u)) = &mut state.backend else { return };
    let Ok(res) = u.scanner.scan_connectors(&u.drm) else { return };
    let mut add = vec![];
    let mut gone = vec![];
    for ev in res {
        match ev {
            DrmScanEvent::Connected { connector, crtc: Some(crtc) } => add.push((connector, crtc)),
            DrmScanEvent::Connected { connector, crtc: None } => {
                tracing::warn!("screen {}-{}: no free CRTC on this GPU", connector.interface().as_str(), connector.interface_id())
            }
            DrmScanEvent::Disconnected { connector, .. } => gone.push(connector.handle()),
            // the same screen with new modes (a dock re-reading EDID): light it again
            DrmScanEvent::Changed { connector, crtc: Some(crtc), .. } => {
                gone.push(connector.handle());
                add.push((connector, crtc));
            }
            _ => {}
        }
    }
    for c in gone {
        disconnect(state, c);
    }
    for (conn, crtc) in add {
        connect(state, conn, crtc);
    }
    crate::output::apply(state);
}

fn disconnect(state: &mut State, conn: connector::Handle) {
    let Some(Backend::Udev(u)) = &mut state.backend else { return };
    let Some(k) = u.surfs.iter().position(|sf| sf.conn == conn) else { return };
    let sf = u.surfs.remove(k);
    tracing::info!("screen {} unplugged", sf.name);
    state.dh.remove_global::<State>(sf.global);
    drop(sf.comp);
    // the screen's windows move to the focused (or first remaining) screen
    let is_active = state.output.as_ref().map(|o| o.name() == sf.name).unwrap_or(false);
    if state.primary_done.as_deref() == Some(sf.name.as_str()) {
        state.primary_done = None; // switch back to it when it returns
    }
    if is_active {
        if state.others.is_empty() {
            // the last screen: keep the workspaces until one comes back
            if let Some(o) = state.output.take() {
                state.space.unmap_output(&o);
            }
            return;
        }
        // the primary screen takes over, else the first one left
        let to = state.cfg.primary().and_then(|p| crate::actions::mon_named(state, &p)).flatten().unwrap_or(0);
        state.focus_mon(to);
    } else if let Some(Some(to)) = state.cfg.primary().filter(|p| *p != sf.name).and_then(|p| crate::actions::mon_named(state, &p)) {
        // windows of a screen that isn't the focused one go to the primary screen
        let gone = state.others.iter().position(|m| m.output.as_ref().map(|o| o.name() == sf.name).unwrap_or(false));
        if let Some(g) = gone {
            let m = state.others.remove(g);
            if let Some(o) = &m.output {
                state.space.unmap_output(o);
            }
            let to = if g < to { to - 1 } else { to };
            state.with_mon(to, |s| s.layout.adopt(m.layout));
            state.relayout_all();
            return;
        }
    }
    if let Some(i) = state.others.iter().position(|m| m.output.as_ref().map(|o| o.name() == sf.name).unwrap_or(false)) {
        let m = state.others.remove(i);
        if let Some(o) = &m.output {
            state.space.unmap_output(o);
        }
        state.layout.adopt(m.layout);
    }
    state.relayout_all();
}

fn connect(state: &mut State, conn: connector::Info, crtc: crtc::Handle) {
    let Some(Backend::Udev(u)) = &mut state.backend else { return };
    if u.surfs.iter().any(|sf| sf.conn == conn.handle()) {
        return;
    }
    let modes = conn.modes();
    if modes.is_empty() {
        return;
    }
    let name = format!("{}-{}", conn.interface().as_str(), conn.interface_id());
    if state.cfg.output(&name).off {
        tracing::info!("screen {name} is off in the config");
        return;
    }
    // what Settings → DISPLAY lists, and the mode the config asks for (else the preferred one)
    let (pw, ph) = conn.size().unwrap_or((0, 0));
    let mut info = crate::output::Info {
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
    let want = crate::output::wanted_mode(&info, state.cfg.output(&name).mode).unwrap_or(0);
    info.current = Some(want);
    let mode = modes[want];
    let wl_mode = WlMode::from(mode);

    let output = Output::new(
        name.clone(),
        PhysicalProperties {
            size: (pw as i32, ph as i32).into(),
            subpixel: smithay::output::Subpixel::Unknown,
            make: "shdntw".into(),
            model: name.clone(),
            serial_number: "0".into(),
        },
    );
    let global = output.create_global::<State>(&state.dh);
    if let Some(p) = info.modes.iter().position(|m| m.3) {
        output.set_preferred(WlMode::from(modes[p]));
    }
    output.change_current_state(Some(wl_mode), None, None, Some((0, 0).into()));

    let surface = match u.drm.create_surface(crtc, mode, &[conn.handle()]) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("screen {name}: {e}");
            state.dh.remove_global::<State>(global);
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
    let comp = match DrmCompositor::new(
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
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("screen {name}: {e:?}");
            state.dh.remove_global::<State>(global);
            return;
        }
    };
    tracing::info!("screen {name} {}x{}", mode.size().0, mode.size().1);
    u.surfs.push(Surf { comp, crtc, conn: conn.handle(), name: name.clone(), global, pending: false, skipped: false, modes: modes.to_vec() });
    state.space.map_output(&output, (0, 0));
    if state.output.is_none() {
        // the first screen (or the first after all were unplugged): it takes the existing workspaces
        state.output = Some(output);
        state.out_info = info;
    } else {
        state.others.push(crate::state::Mon {
            output: Some(output),
            info,
            layout: crate::layout::Layout::new(state.cfg.layout.clone()),
            placed: vec![],
            deco: Default::default(),
        });
    }
}

/// Switches screen `name` to mode `i` (Settings → DISPLAY → MODE). Returns true if it took.
pub fn use_mode(state: &mut State, name: &str, i: usize) -> bool {
    let Some(Backend::Udev(u)) = &mut state.backend else { return false };
    let Some(sf) = u.surfs.iter_mut().find(|sf| sf.name == name) else { return false };
    let Some(m) = sf.modes.get(i).copied() else { return false };
    match sf.comp.use_mode(m) {
        Ok(()) => {
            sf.pending = false;
            let (w, h) = m.size();
            tracing::info!("screen {name} mode {w}x{h}@{}", m.vrefresh());
            true
        }
        Err(e) => {
            tracing::warn!("screen {name} mode {:?}: {e:?}", m.size());
            false
        }
    }
}

pub fn render(state: &mut State) {
    let Some(Backend::Udev(mut u)) = state.backend.take() else { return };
    if !u.session.is_active() {
        state.backend = Some(Backend::Udev(u));
        return;
    }
    let mut any_queued = false;
    for k in 0..u.surfs.len() {
        if u.surfs[k].pending {
            u.surfs[k].skipped = true;
            continue;
        }
        let name = u.surfs[k].name.clone();
        let els = if u.power_off {
            vec![]
        } else if state.output.as_ref().map(|o| o.name() == name).unwrap_or(false) {
            crate::render::build(state, &mut u.renderer)
        } else if let Some(i) = state.others.iter().position(|m| m.output.as_ref().map(|o| o.name() == name).unwrap_or(false)) {
            let r = &mut u.renderer;
            state.with_mon(i, |s| crate::render::build(s, r))
        } else {
            continue;
        };
        let sf = &mut u.surfs[k];
        match sf.comp.render_frame(&mut u.renderer, &els, crate::render::rgba(crate::render::VOID, 1.0), FrameFlags::DEFAULT) {
            Ok(r) => {
                if !r.is_empty {
                    match sf.comp.queue_frame(()) {
                        Ok(()) => {
                            sf.pending = true;
                            any_queued = true;
                        }
                        Err(e) => tracing::warn!("queue {name}: {e:?}"),
                    }
                }
            }
            Err(e) => tracing::warn!("render {name}: {e:?}"),
        }
    }
    state.backend = Some(Backend::Udev(u));
    if !any_queued {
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
