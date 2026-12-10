//! niri-compatible IPC: the same socket protocol and JSON as niri (NIRI_SOCKET), so `niri msg`, waybar's
//! niri modules and every shadow-* tool talk to sakura unchanged. Plus sakura's own actions
//! (MinimizeWindow / RestoreWindow / Lock), the ones the sakura-wm fork added too.

use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    time::Duration,
};

use niri_ipc::{Event, KeyboardLayouts, Response, Timestamp, Window, WindowLayout, Workspace};
use serde_json::Value;
use smithay::reexports::calloop::{generic::Generic, Interest, Mode, PostAction};

use crate::state::State;

#[derive(Default)]
pub struct Ipc {
    pub path: Option<PathBuf>,
    subs: Vec<UnixStream>,
    pub dirty: bool,
    last: String,
}

pub fn start(state: &mut State) -> anyhow::Result<PathBuf> {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let path = PathBuf::from(dir).join(format!("niri.sakura.{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let l = UnixListener::bind(&path)?;
    l.set_nonblocking(true)?;
    state.lh.insert_source(Generic::new(l, Interest::READ, Mode::Level), |_, l, state| {
        while let Ok((s, _)) = l.accept() {
            handle_client(state, s);
        }
        Ok(PostAction::Continue)
    }).map_err(|e| anyhow::anyhow!("{}", e.error))?;
    state.ipc.path = Some(path.clone());
    Ok(path)
}

fn reply(s: &mut UnixStream, r: Result<Response, String>) {
    if let Ok(mut j) = serde_json::to_string(&r) {
        j.push('\n');
        let _ = s.write_all(j.as_bytes());
    }
}

fn handle_client(state: &mut State, mut s: UnixStream) {
    let _ = s.set_nonblocking(false);
    let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
    let mut line = String::new();
    {
        let mut r = BufReader::new(&s);
        if r.read_line(&mut line).is_err() {
            return;
        }
    }
    let Ok(req) = serde_json::from_str::<Value>(line.trim()) else {
        reply(&mut s, Err("sakura: can't parse the request".into()));
        return;
    };
    let r = match &req {
        Value::String(k) => match k.as_str() {
            "Version" => Ok(Response::Version(format!("sakura {}", env!("CARGO_PKG_VERSION")))),
            "Windows" => Ok(Response::Windows(windows(state))),
            "Workspaces" => Ok(Response::Workspaces(workspaces(state))),
            "FocusedWindow" => Ok(Response::FocusedWindow(windows(state).into_iter().find(|w| w.is_focused))),
            "FocusedOutput" => {
                let name = state.output.as_ref().map(|o| o.name());
                Ok(Response::FocusedOutput(name.and_then(|n| crate::output::ipc_outputs(state).remove(&n))))
            }
            "Outputs" => Ok(Response::Outputs(crate::output::ipc_outputs(state))),
            "Layers" => Ok(Response::Layers(vec![])),
            "KeyboardLayouts" => Ok(Response::KeyboardLayouts(kb(state))),
            "EventStream" => {
                reply(&mut s, Ok(Response::Handled));
                let _ = s.set_nonblocking(true);
                let mut ok = true;
                for e in initial_events(state) {
                    ok &= send(&mut s, &e);
                }
                if ok {
                    state.ipc.subs.push(s);
                }
                return;
            }
            "ReturnError" => Err("sakura: as requested".into()),
            other => Err(format!("sakura doesn't support {other} yet")),
        },
        Value::Object(o) if o.contains_key("Action") => {
            let a = &o["Action"];
            let (name, fields) = match a {
                Value::String(n) => (n.clone(), Value::Null),
                Value::Object(m) => m.iter().next().map(|(k, v)| (k.clone(), v.clone())).unwrap_or_default(),
                _ => (String::new(), Value::Null),
            };
            crate::actions::from_ipc(state, &name, &fields).map(|_| Response::Handled)
        }
        // `niri msg output <name> scale 1.5 / transform 90 / mode 1920x1080@60`: until the next config load
        Value::Object(o) if o.contains_key("Output") => output_request(state, &o["Output"]),
        _ => Err("sakura doesn't support that request yet".into()),
    };
    reply(&mut s, r);
}

fn output_request(state: &mut State, v: &Value) -> Result<Response, String> {
    use niri_ipc::{ModeToSet, OutputAction, OutputConfigChanged, ScaleToSet};
    let name = v.get("output").and_then(|x| x.as_str()).ok_or("no output name")?.to_string();
    let action: OutputAction = serde_json::from_value(v.get("action").cloned().unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
    let mut o = state.cfg.output(&name);
    o.name = name.clone();
    match action {
        OutputAction::Scale { scale: ScaleToSet::Specific(s) } => o.scale = Some(s.clamp(0.5, 4.0)),
        OutputAction::Scale { scale: ScaleToSet::Automatic } => o.scale = None,
        OutputAction::Transform { transform } => {
            o.transform = serde_json::to_value(transform).ok().and_then(|t| t.as_str().map(|s| s.to_ascii_lowercase()))
        }
        OutputAction::Mode { mode: ModeToSet::Specific(m) } => o.mode = Some((m.width, m.height, m.refresh)),
        OutputAction::Mode { mode: ModeToSet::Automatic } => o.mode = None,
        OutputAction::On => o.off = false,
        _ => return Err("sakura doesn't support that output change yet".into()),
    }
    state.cfg.outputs.push(o);
    let here = crate::output::ipc_outputs(state).contains_key(&name);
    crate::output::apply(state);
    Ok(Response::OutputConfigChanged(if here { OutputConfigChanged::Applied } else { OutputConfigChanged::OutputWasMissing }))
}

fn send(s: &mut UnixStream, e: &Event) -> bool {
    let Ok(mut j) = serde_json::to_string(e) else { return true };
    j.push('\n');
    s.write_all(j.as_bytes()).is_ok()
}

fn kb(state: &State) -> KeyboardLayouts {
    let names: Vec<String> = state.cfg.keyboard.layout.split(',').filter(|x| !x.is_empty()).map(|x| x.to_string()).collect();
    KeyboardLayouts { names: if names.is_empty() { vec!["us".into()] } else { names }, current_idx: 0 }
}

/// Every screen's layout, the focused screen first: (output name, layout, where its windows are).
fn screens(state: &State) -> Vec<(Option<String>, &crate::layout::Layout, &Vec<crate::layout::Placed>, bool)> {
    let mut v = vec![(state.output.as_ref().map(|o| o.name()), &state.layout, &state.placed, true)];
    for m in &state.others {
        v.push((m.output.as_ref().map(|o| o.name()), &m.layout, &m.placed, false));
    }
    v
}

pub fn windows(state: &State) -> Vec<Window> {
    let focused = state.layout.focused();
    let scr = screens(state);
    state
        .win_list()
        .into_iter()
        .map(|(id, d)| {
            let (app, title) = State::app_id_title(&d.window);
            let (layout, placed) = scr
                .iter()
                .find(|(_, l, _, _)| l.ws_of(id).is_some())
                .map(|(_, l, p, _)| (*l, *p))
                .unwrap_or((&state.layout, &state.placed));
            let p = placed.iter().find(|p| p.id == id);
            Window {
                id,
                title: Some(title),
                app_id: Some(app),
                pid: state.pid_of(&d.window),
                workspace_id: layout.ws_of(id).map(|i| layout.ws[i].id),
                is_focused: focused == Some(id) && !state.lock.active(),
                is_floating: layout.is_floating(id),
                is_urgent: d.urgent,
                layout: WindowLayout {
                    pos_in_scrolling_layout: layout.pos_in_scrolling(id),
                    tile_size: p.map(|p| (p.tile.w, p.tile.h)).unwrap_or((0.0, 0.0)),
                    window_size: d.size.map(|s| (s.w, s.h)).unwrap_or((0, 0)),
                    tile_pos_in_workspace_view: p.map(|p| (p.tile.x, p.tile.y)),
                    window_offset_in_tile: (0.0, state.cfg.layout.bar_h),
                },
                focus_timestamp: d.focus_ts.map(Timestamp::from),
            }
        })
        .collect()
}

pub fn workspaces(state: &State) -> Vec<Workspace> {
    let mut out = vec![];
    for (name, layout, _, is_focused_screen) in screens(state) {
        let focused = layout.focused();
        for (i, w) in layout.ws.iter().enumerate() {
            out.push(Workspace {
                id: w.id,
                idx: (i + 1).min(255) as u8,
                name: w.name.clone(),
                output: name.clone(),
                is_urgent: w.windows().iter().any(|x| state.wins.get(x).map(|d| d.urgent).unwrap_or(false)),
                is_active: i == layout.active,
                is_focused: is_focused_screen && i == layout.active,
                active_window_id: if i == layout.active { focused } else { w.active_window() },
            });
        }
    }
    out
}

fn initial_events(state: &State) -> Vec<Event> {
    vec![
        Event::WorkspacesChanged { workspaces: workspaces(state) },
        Event::WindowsChanged { windows: windows(state) },
        Event::KeyboardLayoutsChanged { keyboard_layouts: kb(state) },
        Event::OverviewOpenedOrClosed { is_open: false },
        Event::ConfigLoaded { failed: false },
    ]
}

/// After a change: send the new state to everyone listening (waybar, shadow-hybrid).
pub fn flush(state: &mut State) {
    if !state.ipc.dirty {
        return;
    }
    state.ipc.dirty = false;
    if state.ipc.subs.is_empty() {
        return;
    }
    let ws = workspaces(state);
    let wins = windows(state);
    let focused = wins.iter().find(|w| w.is_focused).map(|w| w.id);
    let snapshot = serde_json::to_string(&(&ws, &wins)).unwrap_or_default();
    if snapshot == state.ipc.last {
        return;
    }
    state.ipc.last = snapshot;
    let active = ws.iter().find(|w| w.is_focused).map(|w| w.id);
    let mut events = vec![Event::WorkspacesChanged { workspaces: ws }, Event::WindowsChanged { windows: wins }];
    if let Some(id) = active {
        events.push(Event::WorkspaceActivated { id, focused: true });
    }
    events.push(Event::WindowFocusChanged { id: focused });
    state.ipc.subs.retain_mut(|s| events.iter().all(|e| send(s, e)));
}

impl Drop for Ipc {
    fn drop(&mut self) {
        if let Some(p) = &self.path {
            let _ = std::fs::remove_file(p);
        }
    }
}
