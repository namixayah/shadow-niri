//! sakura — the shdntw//sakura Wayland compositor, built on smithay.
//!
//!   sakura                 run (on real hardware from a login screen, nested inside another desktop otherwise)
//!   sakura --winit         run nested in a window
//!   sakura msg …           same as `niri msg …` against sakura's socket
//!   sakura --check-config  parse ~/.config/niri/config.kdl and report what sakura understood

mod actions;
mod config;
mod handlers;
mod input;
mod ipc;
mod layout;
mod lock;
mod output;
mod pam;
mod polkit;
mod render;
mod shot;
mod state;
mod text;
mod udev;
mod winit;

use std::time::Duration;

use smithay::{
    backend::{allocator::dmabuf::Dmabuf, renderer::ImportDma},
    desktop::{layer_map_for_output, utils::send_frames_surface_tree},
    input::pointer::CursorImageStatus,
    reexports::{
        calloop::{
            channel,
            timer::{TimeoutAction, Timer},
            EventLoop,
        },
        wayland_server::Display,
    },
};

use crate::state::{Backend, State};

pub fn backend_import_dmabuf(state: &mut State, dmabuf: &Dmabuf) -> bool {
    match &mut state.backend {
        Some(Backend::Winit(w)) => w.backend.renderer().import_dmabuf(dmabuf, None).is_ok(),
        Some(Backend::Udev(u)) => u.renderer.import_dmabuf(dmabuf, None).is_ok(),
        None => false,
    }
}

pub fn backend_power_off(state: &mut State) {
    if let Some(Backend::Udev(u)) = &mut state.backend {
        u.power_off = true;
        state.redraw = true;
    }
}

pub fn backend_touchpad(state: &mut State) {
    udev::touchpads(state);
}

pub fn backend_change_vt(state: &mut State, vt: i32) {
    udev::change_vt(state, vt);
}

/// Tells every visible surface its frame was shown, so it draws the next one.
pub fn frame_done(state: &mut State) {
    let time = state.start.elapsed();
    let outputs: Vec<_> = state.space.outputs().cloned().collect();
    let Some(first) = outputs.first().cloned() else { return };
    for output in &outputs {
        let o = output.clone();
        for w in state.space.elements_for_output(output) {
            w.send_frame(output, time, Some(Duration::ZERO), |_, _| Some(o.clone()));
        }
        for l in layer_map_for_output(output).layers() {
            l.send_frame(output, time, Some(Duration::ZERO), |_, _| Some(o.clone()));
        }
    }
    if let Some(e) = &state.lock.ext {
        for (s, on) in &e.surfaces {
            let o = outputs.iter().find(|o| o.name() == *on).cloned().unwrap_or_else(|| first.clone());
            send_frames_surface_tree(s.wl_surface(), &o, time, Some(Duration::ZERO), |_, _| Some(o.clone()));
        }
    }
    if let CursorImageStatus::Surface(s) = &state.cursor_status {
        let o = state.output.clone().unwrap_or(first);
        send_frames_surface_tree(s, &o, time, Some(Duration::ZERO), |_, _| Some(o.clone()));
    }
}

fn render(state: &mut State) {
    match &state.backend {
        Some(Backend::Winit(_)) => winit::render(state),
        Some(Backend::Udev(_)) => udev::render(state),
        None => {}
    }
}

fn which(cmd: &str) -> Option<std::path::PathBuf> {
    std::env::var("PATH").unwrap_or_default().split(':').map(|d| std::path::Path::new(d).join(cmd)).find(|p| p.exists())
}

/// A free X display for xwayland-satellite.
fn free_display() -> u32 {
    (1..64).find(|n| !std::path::Path::new(&format!("/tmp/.X11-unix/X{n}")).exists() && !std::path::Path::new(&format!("/tmp/.X{n}-lock")).exists()).unwrap_or(9)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|a| a == "msg").unwrap_or(false) {
        // the niri client speaks our socket's language: hand it over
        let sock = std::env::var("NIRI_SOCKET").ok().filter(|s| s.contains("sakura"));
        let Some(niri) = which("niri").or_else(|| which("sakura-wm")) else {
            eprintln!("sakura msg needs the niri (or sakura-wm) binary for its client");
            std::process::exit(1);
        };
        let mut c = std::process::Command::new(niri);
        c.args(&args);
        if sock.is_none() {
            if let Some(s) = find_socket() {
                c.env("NIRI_SOCKET", s);
            }
        }
        use std::os::unix::process::CommandExt;
        let e = c.exec();
        eprintln!("{e}");
        std::process::exit(1);
    }
    if args.iter().any(|a| a == "--check-config") {
        let c = config::Config::load();
        println!("config: {}", c.path.as_ref().map(|p| p.display().to_string()).unwrap_or("(defaults)".into()));
        println!("binds: {}  startup: {}  window rules: {}  env: {}", c.binds.len(), c.startup.len(), c.rules.len(), c.env.len());
        println!("keyboard: {:?}", c.keyboard);
        return;
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("sakura {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_env("SAKURA_LOG").unwrap_or_else(|_| "sakura=info,smithay=warn".into()))
        .init();

    let nested = args.iter().any(|a| a == "--winit")
        || (!args.iter().any(|a| a == "--tty") && (std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_some()));

    let mut event_loop: EventLoop<'static, State> = EventLoop::try_new().expect("event loop");
    let display: Display<State> = Display::new().expect("wayland display");
    let mut state = State::new(display, event_loop.handle(), event_loop.get_signal(), nested);

    let r = if nested { winit::init(&mut state) } else { udev::init(&mut state) };
    if let Err(e) = r {
        eprintln!("sakura: can't start: {e:#}");
        std::process::exit(2);
    }

    // environment for everything started from here
    unsafe {
        std::env::set_var("WAYLAND_DISPLAY", &state.socket_name);
        std::env::set_var("XDG_CURRENT_DESKTOP", "sakura");
        std::env::set_var("XDG_SESSION_DESKTOP", "sakura");
        std::env::set_var("XDG_SESSION_TYPE", "wayland");
        std::env::set_var("SAKURA_NATIVE", "1");
        std::env::remove_var("DISPLAY");
        for (k, v) in &state.cfg.env {
            match v {
                Some(v) => std::env::set_var(k, v),
                None => std::env::remove_var(k),
            }
        }
    }
    match ipc::start(&mut state) {
        Ok(p) => unsafe { std::env::set_var("NIRI_SOCKET", p) },
        Err(e) => tracing::warn!("IPC socket: {e}"),
    }
    tracing::info!("running on {}", state.socket_name.to_string_lossy());

    // X11 apps: xwayland-satellite, like niri
    if which("xwayland-satellite").is_some() {
        let n = free_display();
        state.spawn(&["xwayland-satellite".into(), format!(":{n}")]);
        unsafe { std::env::set_var("DISPLAY", format!(":{n}")) };
    }

    // lock screen password results
    let (pam_tx, pam_rx) = channel::channel::<bool>();
    state.lock.pam_tx = Some(pam_tx);
    event_loop
        .handle()
        .insert_source(pam_rx, |ev, _, state| {
            if let channel::Event::Msg(ok) = ev {
                state.lock.pam_result(ok);
                state.update_focus();
                state.redraw = true;
            }
        })
        .unwrap();

    // the built-in polkit agent
    let builtin_polkit = std::env::var("SAKURA_POLKIT").map(|v| v != "0").unwrap_or(true) && !nested;
    if builtin_polkit {
        let (tx, rx) = channel::channel::<polkit::Msg>();
        state.polkit_tx = Some(tx.clone());
        polkit::start(tx);
        event_loop
            .handle()
            .insert_source(rx, |ev, _, state| {
                if let channel::Event::Msg(m) = ev {
                    polkit::handle(state, m);
                }
            })
            .unwrap();
    }

    // tell systemd / D-Bus services (portals, notifications) where the session is
    let vars = "WAYLAND_DISPLAY DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE NIRI_SOCKET SAKURA_NATIVE CRAFT_WAYLAND WORDCRAFT_WAYLAND LIGHTCRAFT_WAYLAND DESIGNCRAFT_WAYLAND SOUNDCRAFT_WAYLAND DECKCRAFT_WAYLAND";
    if !nested {
        state.spawn(&["sh".into(), "-c".into(), format!("systemctl --user import-environment {vars}; dbus-update-activation-environment --systemd {vars}")]);
    }

    // spawn-at-startup from the config (our own password agent replaces polkit-gnome)
    for cmd in state.cfg.startup.clone() {
        let joined = cmd.join(" ");
        if builtin_polkit && joined.contains("polkit") && joined.contains("agent") {
            continue;
        }
        state.spawn(&cmd);
    }
    // the screen's scale / rotation / resolution from the config
    output::apply(&mut state);

    // 設定 SETTINGS rewrites the config file: pick it up within a second, like niri's file watcher
    state.cfg_mtime = config::Config::mtime();
    event_loop
        .handle()
        .insert_source(Timer::from_duration(Duration::from_secs(1)), |_, _, state| {
            let m = config::Config::mtime();
            if m.is_some() && m != state.cfg_mtime {
                actions::reload(state);
            }
            TimeoutAction::ToDuration(Duration::from_secs(1))
        })
        .unwrap();
    state.relayout();

    event_loop
        .run(Some(Duration::from_millis(250)), &mut state, |state| {
            ipc::flush(state);
            if state.redraw {
                state.redraw = false;
                render(state);
            }
            state.space.refresh();
            state.popups.cleanup();
            let _ = state.dh.flush_clients();
        })
        .expect("event loop");
}

fn find_socket() -> Option<String> {
    let dir = std::env::var("XDG_RUNTIME_DIR").ok()?;
    std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.file_name().map(|n| n.to_string_lossy().starts_with("niri.sakura.")).unwrap_or(false))
        .map(|p| p.display().to_string())
}
