//! Actions, named like niri's so the same config and the same `niri msg action …` work: from key binds
//! (`run`) and from the IPC socket (`from_ipc`).

use serde_json::Value;

use crate::{config::Action, layout::WinId, state::State};

pub fn minimize(state: &mut State, id: Option<WinId>) {
    let Some(id) = id.or_else(|| state.layout.focused()) else { return };
    // onto the shelf of the screen the window is on
    let done = state.on_win_mon(id, |s| {
        let area = s.work_area();
        let ok = s.layout.minimize(id, area);
        if ok {
            s.relayout();
        }
        ok
    });
    if done {
        state.shelf_order.retain(|w| *w != id);
        state.shelf_order.push(id);
        state.relayout();
    }
}

pub fn restore(state: &mut State, id: Option<WinId>) {
    if let Some(id) = id {
        state.focus_mon_of_win(id);
    }
    let id = id.or_else(|| state.shelf_order.iter().rev().copied().find(|w| state.layout.is_shelved(*w))).or_else(|| {
        state.layout.ws.iter().find(|w| w.is_shelf()).and_then(|w| w.windows().last().copied())
    });
    let Some(id) = id else { return };
    let area = state.work_area();
    if state.layout.restore(id, area) {
        state.shelf_order.retain(|w| *w != id);
        state.relayout();
    }
}

pub fn close(state: &mut State, id: Option<WinId>) {
    let Some(id) = id.or_else(|| state.layout.focused()) else { return };
    if let Some(t) = state.wins.get(&id).and_then(|d| d.window.toplevel().cloned()) {
        t.send_close();
    }
}

/// Reads the config again (Settings rewrote it, or `niri msg action load-config-file`): binds, layout,
/// keyboard, touchpad, window rules, and the screen's scale / rotation / resolution, live.
pub fn reload(state: &mut State) {
    state.cfg_mtime = crate::config::Config::mtime();
    let Some(new) = crate::config::Config::reload() else {
        // broken or missing file: keep what runs now, tell the user once
        state.spawn(&["notify-send".into(), "-a".into(), "sakura".into(), "sakura: config not loaded".into(),
            "~/.config/niri/config.kdl has an error — the previous settings stay until it's fixed (niri validate).".into()]);
        return;
    };
    let kb_changed = {
        let (a, b) = (&state.cfg.keyboard, &new.keyboard);
        (&a.layout, &a.variant, &a.options, &a.model) != (&b.layout, &b.variant, &b.options, &b.model)
    };
    state.layout.cfg = new.layout.clone();
    state.cfg = new;
    if kb_changed {
        let k = state.cfg.keyboard.clone();
        let xkb = smithay::input::keyboard::XkbConfig {
            layout: &k.layout,
            variant: &k.variant,
            options: if k.options.is_empty() { None } else { Some(k.options.clone()) },
            model: &k.model,
            ..Default::default()
        };
        if let Some(kbd) = state.seat.get_keyboard() {
            if kbd.set_xkb_config(state, xkb).is_err() {
                tracing::warn!("keyboard layout {:?} didn't load", k.layout);
            }
        }
    }
    crate::backend_touchpad(state);
    crate::output::apply(state);
    tracing::info!("config reloaded: {} binds", state.cfg.binds.len());
}

pub fn lock(state: &mut State) {
    state.lock.lock_builtin();
    state.cursor_status = smithay::input::pointer::CursorImageStatus::default_named();
    state.update_focus();
    state.redraw = true;
}

fn arg(a: &Action, i: usize) -> &str {
    a.args.get(i).map(|s| s.as_str()).unwrap_or("")
}

/// A key bind's action.
pub fn run(state: &mut State, a: &Action) {
    let area = state.work_area();
    let w = state.work_area().w;
    let f = state.layout.focused();
    match a.name.as_str() {
        "spawn" => state.spawn(&a.args),
        "spawn-sh" => state.spawn(&["sh".into(), "-c".into(), arg(a, 0).into()]),
        "close-window" => close(state, None),
        "quit" => state.signal.stop(),
        "lock" | "lock-screen" => lock(state),
        "minimize-window" => minimize(state, None),
        "restore-window" => restore(state, None),
        "focus-column-left" => {
            state.layout.focus_col(-1);
        }
        "focus-column-right" => {
            state.layout.focus_col(1);
        }
        "focus-column-first" => state.layout.focus_col_edge(false),
        "focus-column-last" => state.layout.focus_col_edge(true),
        "focus-window-down" => {
            state.layout.focus_win_in_col(1);
        }
        "focus-window-up" => {
            state.layout.focus_win_in_col(-1);
        }
        "focus-window-or-workspace-down" => {
            if !state.layout.focus_win_in_col(1) {
                state.layout.focus_ws_rel(1);
            }
        }
        "focus-window-or-workspace-up" => {
            if !state.layout.focus_win_in_col(-1) {
                state.layout.focus_ws_rel(-1);
            }
        }
        "focus-window-down-or-column-right" => {
            if !state.layout.focus_win_in_col(1) {
                state.layout.focus_col(1);
            }
        }
        "focus-window-up-or-column-left" => {
            if !state.layout.focus_win_in_col(-1) {
                state.layout.focus_col(-1);
            }
        }
        "focus-workspace-down" => {
            state.layout.focus_ws_rel(1);
        }
        "focus-workspace-up" => {
            state.layout.focus_ws_rel(-1);
        }
        "focus-workspace" => {
            if let Some(i) = state.layout.ws_index(arg(a, 0)) {
                state.layout.focus_ws(i);
            }
        }
        "focus-workspace-previous" => state.layout.focus_ws_previous(),
        "move-column-left" => state.layout.move_col(-1),
        "move-column-right" => state.layout.move_col(1),
        "move-window-down" => {
            state.layout.move_win_in_col(1);
        }
        "move-window-up" => {
            state.layout.move_win_in_col(-1);
        }
        "move-window-down-or-to-workspace-down" => {
            if !state.layout.move_win_in_col(1) {
                state.layout.move_col_to_ws_rel(1, area);
            }
        }
        "move-window-up-or-to-workspace-up" => {
            if !state.layout.move_win_in_col(-1) {
                state.layout.move_col_to_ws_rel(-1, area);
            }
        }
        "move-column-to-workspace-down" => state.layout.move_col_to_ws_rel(1, area),
        "move-column-to-workspace-up" => state.layout.move_col_to_ws_rel(-1, area),
        "move-column-to-workspace" | "move-window-to-workspace" => {
            if let Some(i) = state.layout.ws_index(arg(a, 0)) {
                state.layout.move_col_to_ws(i, true, area);
            }
        }
        "consume-or-expel-window-left" => state.layout.consume_or_expel(-1),
        "consume-or-expel-window-right" => state.layout.consume_or_expel(1),
        "expel-window-from-column" => state.layout.expel(),
        "maximize-column" => state.layout.maximize_col(),
        "fullscreen-window" => {
            if let Some(f) = f {
                state.layout.toggle_fullscreen(f);
            }
        }
        "set-column-width" => state.layout.set_col_width(arg(a, 0)),
        "switch-preset-column-width" => state.layout.set_col_width("cycle"),
        "center-column" => state.layout.center_col(w),
        "toggle-window-floating" => {
            if let Some(f) = f {
                state.layout.toggle_floating(f, area);
            }
        }
        "switch-focus-between-floating-and-tiling" => state.layout.toggle_focus_floating(),
        // ---- screens
        "focus-monitor-left" => focus_mon_dir(state, -1, 0),
        "focus-monitor-right" => focus_mon_dir(state, 1, 0),
        "focus-monitor-up" => focus_mon_dir(state, 0, -1),
        "focus-monitor-down" => focus_mon_dir(state, 0, 1),
        "focus-monitor-next" => focus_mon_dir(state, 2, 0),
        "focus-monitor-previous" => focus_mon_dir(state, -2, 0),
        "move-column-to-monitor-left" => move_mon_dir(state, -1, 0, true),
        "move-column-to-monitor-right" => move_mon_dir(state, 1, 0, true),
        "move-column-to-monitor-up" => move_mon_dir(state, 0, -1, true),
        "move-column-to-monitor-down" => move_mon_dir(state, 0, 1, true),
        "move-column-to-monitor-next" => move_mon_dir(state, 2, 0, true),
        "move-column-to-monitor-previous" => move_mon_dir(state, -2, 0, true),
        "move-window-to-monitor-left" => move_mon_dir(state, -1, 0, false),
        "move-window-to-monitor-right" => move_mon_dir(state, 1, 0, false),
        "move-window-to-monitor-up" => move_mon_dir(state, 0, -1, false),
        "move-window-to-monitor-down" => move_mon_dir(state, 0, 1, false),
        "move-window-to-monitor-next" => move_mon_dir(state, 2, 0, false),
        "move-window-to-monitor-previous" => move_mon_dir(state, -2, 0, false),
        "focus-column-or-monitor-left" => {
            if !state.layout.focus_col(-1) {
                focus_mon_dir(state, -1, 0);
            }
        }
        "focus-column-or-monitor-right" => {
            if !state.layout.focus_col(1) {
                focus_mon_dir(state, 1, 0);
            }
        }
        "power-off-monitors" => crate::backend_power_off(state),
        "load-config-file" => reload(state),
        // the region picker lives in shadow-shot (it asks sakura for the frozen screen first)
        "screenshot" => {
            if which("shadow-shot") {
                state.spawn(&["shadow-shot".into(), "region".into()]);
            } else if let Err(e) = crate::shot::screen(state, None, false) {
                tracing::warn!("screenshot: {e}");
            }
        }
        "screenshot-screen" => {
            if let Err(e) = crate::shot::screen(state, None, false) {
                tracing::warn!("screenshot: {e}");
            }
        }
        "screenshot-window" => {
            if let Err(e) = crate::shot::window(state, None, None) {
                tracing::warn!("screenshot: {e}");
            }
        }
        // niri features sakura draws differently or not at all — ignored, not an error
        "show-hotkey-overlay" | "toggle-overview" | "toggle-keyboard-shortcuts-inhibit" | "toggle-column-tabbed-display"
        | "reset-window-height" => {}
        other => tracing::debug!("action {other} isn't in sakura yet"),
    }
    state.relayout();
}

fn focus_mon_dir(state: &mut State, dx: i32, dy: i32) {
    if let Some(i) = state.mon_dir(dx, dy) {
        state.focus_mon(i);
    }
}

fn move_mon_dir(state: &mut State, dx: i32, dy: i32, column: bool) {
    if let Some(i) = state.mon_dir(dx, dy) {
        state.move_to_mon(i, column, true);
    }
}

/// A screen by name: Some(None) = the focused one, Some(Some(i)) = others[i].
pub fn mon_named(state: &State, name: &str) -> Option<Option<usize>> {
    if state.output.as_ref().map(|o| o.name() == name).unwrap_or(false) {
        return Some(None);
    }
    state.others.iter().position(|m| m.output.as_ref().map(|o| o.name() == name).unwrap_or(false)).map(Some)
}

fn which(cmd: &str) -> bool {
    std::env::var("PATH").unwrap_or_default().split(':').any(|d| std::path::Path::new(d).join(cmd).exists())
}

fn id_of(v: &Value, key: &str) -> Option<WinId> {
    v.get(key).and_then(|x| x.as_u64())
}

/// niri's WorkspaceReferenceArg: {"Index": 3} / {"Name": "x"} / {"Id": 7}
fn ws_ref(state: &State, v: &Value) -> Option<usize> {
    if let Some(i) = v.get("Index").and_then(|x| x.as_u64()) {
        return state.layout.ws_index(&i.to_string());
    }
    if let Some(n) = v.get("Name").and_then(|x| x.as_str()) {
        return state.layout.ws_index(n);
    }
    if let Some(id) = v.get("Id").and_then(|x| x.as_u64()) {
        return state.layout.ws.iter().position(|w| w.id == id);
    }
    None
}

/// `niri msg action …` / `sakura msg action …`
pub fn from_ipc(state: &mut State, name: &str, f: &Value) -> Result<(), String> {
    let area = state.work_area();
    let kebab = {
        let mut s = String::new();
        for (i, c) in name.chars().enumerate() {
            if c.is_uppercase() {
                if i > 0 {
                    s.push('-');
                }
                s.extend(c.to_lowercase());
            } else {
                s.push(c);
            }
        }
        s
    };
    match name {
        "Spawn" => {
            let cmd: Vec<String> = f.get("command").and_then(|c| serde_json::from_value(c.clone()).ok()).unwrap_or_default();
            state.spawn(&cmd);
        }
        "SpawnSh" => {
            let c = f.get("command").and_then(|c| c.as_str()).unwrap_or("").to_string();
            state.spawn(&["sh".into(), "-c".into(), c]);
        }
        "CloseWindow" => close(state, id_of(f, "id")),
        "MinimizeWindow" => minimize(state, id_of(f, "id")),
        "RestoreWindow" => restore(state, id_of(f, "id")),
        "Lock" | "LockScreen" => lock(state),
        "FocusWindow" => {
            let id = id_of(f, "id").ok_or("no id")?;
            state.focus_mon_of_win(id);
            if state.layout.is_shelved(id) {
                restore(state, Some(id));
            }
            state.layout.focus_window(id);
            state.relayout();
        }
        "FocusWorkspace" => {
            // a workspace id on another screen: that screen first
            if let Some(id) = f.get("reference").and_then(|r| r.get("Id")).and_then(|x| x.as_u64()) {
                if let Some(m) = state.others.iter().position(|m| m.layout.ws.iter().any(|w| w.id == id)) {
                    state.focus_mon(m);
                }
            }
            let i = f.get("reference").and_then(|r| ws_ref(state, r)).ok_or("no such workspace")?;
            state.layout.focus_ws(i);
            state.relayout();
        }
        "MoveWindowToWorkspace" => {
            let i = f.get("reference").and_then(|r| ws_ref(state, r)).ok_or("no such workspace")?;
            let id = id_of(f, "window_id").or_else(|| state.layout.focused()).ok_or("no window")?;
            state.focus_mon_of_win(id);
            let follow = f.get("focus").and_then(|x| x.as_bool()).unwrap_or(true);
            state.layout.move_to_ws(id, i, follow, area);
            state.relayout();
        }
        "MoveColumnToWorkspace" => {
            let i = f.get("reference").and_then(|r| ws_ref(state, r)).ok_or("no such workspace")?;
            let follow = f.get("focus").and_then(|x| x.as_bool()).unwrap_or(true);
            state.layout.move_col_to_ws(i, follow, area);
            state.relayout();
        }
        "SetWorkspaceName" => {
            let n = f.get("name").and_then(|x| x.as_str()).ok_or("no name")?.to_string();
            let i = f.get("workspace").filter(|w| !w.is_null()).and_then(|r| ws_ref(state, r)).unwrap_or(state.layout.active);
            state.layout.set_ws_name(Some(n), i);
            state.relayout();
        }
        "UnsetWorkspaceName" => {
            let i = f.get("reference").filter(|w| !w.is_null()).and_then(|r| ws_ref(state, r)).unwrap_or(state.layout.active);
            state.layout.set_ws_name(None, i);
            state.relayout();
        }
        "MoveWindowToFloating" | "MoveWindowToTiling" => {
            let id = id_of(f, "id").or_else(|| state.layout.focused()).ok_or("no window")?;
            state.layout.set_floating(id, name == "MoveWindowToFloating", area);
            state.relayout();
        }
        "ToggleWindowFloating" => {
            let id = id_of(f, "id").or_else(|| state.layout.focused()).ok_or("no window")?;
            state.layout.toggle_floating(id, area);
            state.relayout();
        }
        "FullscreenWindow" => {
            let id = id_of(f, "id").or_else(|| state.layout.focused()).ok_or("no window")?;
            state.layout.toggle_fullscreen(id);
            state.relayout();
        }
        "SetColumnWidth" => {
            let c = f.get("change").cloned().unwrap_or(Value::Null);
            let spec = if let Some(p) = c.get("SetProportion").and_then(|x| x.as_f64()) {
                format!("{p}%")
            } else if let Some(p) = c.get("AdjustProportion").and_then(|x| x.as_f64()) {
                format!("{}{p}%", if p >= 0.0 { "+" } else { "" })
            } else {
                return Err("only proportional widths in sakura".into());
            };
            state.layout.set_col_width(&spec);
            state.relayout();
        }
        "FocusMonitor" => {
            let n = f.get("output").and_then(|x| x.as_str()).ok_or("no output")?;
            match mon_named(state, n).ok_or("no such output")? {
                Some(i) => state.focus_mon(i),
                None => {}
            }
        }
        "MoveWindowToMonitor" | "MoveColumnToMonitor" => {
            let n = f.get("output").and_then(|x| x.as_str()).ok_or("no output")?;
            if let Some(id) = id_of(f, "id") {
                state.focus_mon_of_win(id);
                state.layout.focus_window(id);
            }
            if let Some(i) = mon_named(state, n).ok_or("no such output")? {
                state.move_to_mon(i, name == "MoveColumnToMonitor", true);
            }
        }
        "ScreenshotScreen" => {
            let path = f.get("path").and_then(|x| x.as_str()).map(|s| s.to_string());
            let ptr = f.get("show_pointer").and_then(|x| x.as_bool()).unwrap_or(false);
            crate::shot::screen(state, path, ptr)?;
        }
        "ScreenshotWindow" => {
            let path = f.get("path").and_then(|x| x.as_str()).map(|s| s.to_string());
            crate::shot::window(state, id_of(f, "id"), path)?;
        }
        "Screenshot" => run(state, &Action { name: "screenshot".into(), args: vec![] }),
        "Quit" => state.signal.stop(),
        _ => {
            // the bind-style name covers every argument-less action
            let a = Action { name: kebab.clone(), args: vec![] };
            if f.as_object().map(|o| o.values().all(|v| v.is_null())).unwrap_or(true) {
                run(state, &a);
            } else {
                return Err(format!("sakura doesn't support {name} with arguments yet"));
            }
        }
    }
    Ok(())
}
