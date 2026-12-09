//! The polkit agent, built in: when an app asks for admin rights (pkexec, Settings, package updates…)
//! polkit calls sakura over D-Bus and sakura draws the password prompt itself. The password is checked by
//! polkit's own helper (the socket-activated one on new polkit, the setuid binary on older ones), so sakura
//! never decides by itself whether a password is right.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
};

use smithay::{
    backend::renderer::gles::GlesRenderer,
    input::keyboard::Keysym,
    reexports::calloop::channel::Sender,
};
use zbus::zvariant::{OwnedValue, Value};

use crate::{
    layout::Rect,
    lock::{edit, field, Entry, Status},
    render::{rgba, text_el, Elem, DIM, EMBER, FG, LINE, PRISM, SURF},
    state::State,
    text::Style,
};

pub enum Msg {
    Begin { action: String, message: String, user: String, cookie: String, reply: async_channel::Sender<bool> },
    Cancel { cookie: String },
    Result { cookie: String, ok: bool },
    Failed,
}

pub struct Prompt {
    pub action: String,
    pub message: String,
    pub user: String,
    pub cookie: String,
    pub input: String,
    pub status: Status,
    pub reply: async_channel::Sender<bool>,
    pub tries: u32,
}

struct Agent {
    tx: Sender<Msg>,
}

fn uid_name(uid: u32) -> Option<String> {
    unsafe {
        let pw = libc::getpwuid(uid);
        if pw.is_null() {
            return None;
        }
        Some(std::ffi::CStr::from_ptr((*pw).pw_name).to_string_lossy().into_owned())
    }
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    async fn begin_authentication(
        &self,
        action_id: String,
        message: String,
        _icon_name: String,
        _details: HashMap<String, String>,
        cookie: String,
        identities: Vec<(String, HashMap<String, OwnedValue>)>,
    ) -> zbus::fdo::Result<()> {
        let me = unsafe { libc::getuid() };
        let uids: Vec<u32> = identities
            .iter()
            .filter(|(k, _)| k == "unix-user")
            .filter_map(|(_, d)| d.get("uid").and_then(|v| u32::try_from(v).ok()))
            .collect();
        // yourself if you're allowed, otherwise the first admin polkit offers (usually root or wheel)
        let uid = if uids.contains(&me) || uids.is_empty() { me } else { uids[0] };
        let user = uid_name(uid).unwrap_or_else(crate::pam::user_name);
        let (rtx, rrx) = async_channel::bounded(1);
        let _ = self.tx.send(Msg::Begin { action: action_id, message, user, cookie, reply: rtx });
        match rrx.recv().await {
            Ok(true) => Ok(()),
            _ => Err(zbus::fdo::Error::Failed("Authentication dismissed".into())),
        }
    }

    async fn cancel_authentication(&self, cookie: String) {
        let _ = self.tx.send(Msg::Cancel { cookie });
    }
}

/// Registers the agent for this session. Runs on its own thread for the life of the session.
pub fn start(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        let path = "/org/shdntw/sakura/PolkitAgent";
        let conn = match zbus::blocking::connection::Builder::system()
            .and_then(|b| b.serve_at(path, Agent { tx: tx.clone() }))
            .and_then(|b| b.build())
        {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("polkit agent: no system bus: {e}");
                let _ = tx.send(Msg::Failed);
                return;
            }
        };
        let mut subject: HashMap<&str, Value> = HashMap::new();
        let kind = match std::env::var("XDG_SESSION_ID") {
            Ok(sid) if !sid.is_empty() => {
                subject.insert("session-id", Value::from(sid));
                "unix-session"
            }
            _ => {
                let pid = std::process::id();
                let start = std::fs::read_to_string(format!("/proc/{pid}/stat"))
                    .ok()
                    .and_then(|s| s.rsplit(')').next().and_then(|r| r.split_whitespace().nth(19).and_then(|x| x.parse::<u64>().ok())))
                    .unwrap_or(0);
                subject.insert("pid", Value::from(pid));
                subject.insert("start-time", Value::from(start));
                "unix-process"
            }
        };
        let locale = std::env::var("LANG").unwrap_or_else(|_| "en_US.UTF-8".into());
        let r = conn.call_method(
            Some("org.freedesktop.PolicyKit1"),
            "/org/freedesktop/PolicyKit1/Authority",
            Some("org.freedesktop.PolicyKit1.Authority"),
            "RegisterAuthenticationAgent",
            &((kind, subject), locale, path),
        );
        match r {
            Ok(_) => tracing::info!("polkit agent registered ({kind})"),
            Err(e) => {
                tracing::warn!("polkit agent: register failed: {e}");
                let _ = tx.send(Msg::Failed);
                return;
            }
        }
        loop {
            std::thread::park();
        }
    });
}

/// Run polkit's helper with the password; true on SUCCESS. Blocks.
fn run_helper(user: &str, cookie: &str, password: &str) -> bool {
    fn talk<R: BufRead, W: Write>(mut r: R, mut w: W, password: &str) -> bool {
        let mut line = String::new();
        loop {
            line.clear();
            match r.read_line(&mut line) {
                Ok(0) | Err(_) => return false,
                _ => {}
            }
            let l = line.trim_end();
            if l.starts_with("PAM_PROMPT_ECHO_OFF") || l.starts_with("PAM_PROMPT_ECHO_ON") {
                if w.write_all(format!("{password}\n").as_bytes()).and_then(|_| w.flush()).is_err() {
                    return false;
                }
            } else if l == "SUCCESS" {
                return true;
            } else if l == "FAILURE" {
                return false;
            }
        }
    }
    // polkit ≥ 126: a socket-activated helper; it reads the user and the cookie first
    let sock = "/run/polkit/agent-helper.socket";
    if std::path::Path::new(sock).exists() {
        if let Ok(s) = std::os::unix::net::UnixStream::connect(sock) {
            let mut w = s.try_clone().unwrap();
            if w.write_all(format!("{user}\n{cookie}\n").as_bytes()).is_ok() {
                return talk(BufReader::new(s), w, password);
            }
        }
    }
    let helper = ["/usr/lib/polkit-1/polkit-agent-helper-1", "/usr/libexec/polkit-agent-helper-1", "/usr/lib/policykit-1/polkit-agent-helper-1"]
        .into_iter()
        .find(|p| std::path::Path::new(p).exists());
    let Some(helper) = helper else { return false };
    let Ok(mut child) = std::process::Command::new(helper)
        .arg(user)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
    else {
        return false;
    };
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    if stdin.write_all(format!("{cookie}\n").as_bytes()).is_err() {
        return false;
    }
    let ok = talk(BufReader::new(stdout), stdin, password);
    let _ = child.wait();
    ok
}

/// A key while the prompt is up.
pub fn key(state: &mut State, sym: Keysym, ch: Option<char>, ctrl: bool, tx: &Sender<Msg>) {
    let Some(p) = &mut state.prompt else { return };
    if p.status == Status::Checking {
        return;
    }
    match edit(&mut p.input, sym, ch, ctrl) {
        Entry::Submit if !p.input.is_empty() => {
            p.status = Status::Checking;
            let (user, cookie, pw) = (p.user.clone(), p.cookie.clone(), std::mem::take(&mut p.input));
            let tx = tx.clone();
            std::thread::spawn(move || {
                let ok = run_helper(&user, &cookie, &pw);
                let _ = tx.send(Msg::Result { cookie, ok });
            });
        }
        Entry::Cancel => {
            let _ = p.reply.try_send(false);
            state.prompt = None;
            state.update_focus();
        }
        Entry::Edited => p.status = Status::Idle,
        _ => {}
    }
    state.redraw = true;
}

pub fn handle(state: &mut State, msg: Msg) {
    match msg {
        Msg::Begin { action, message, user, cookie, reply } => {
            if let Some(old) = state.prompt.take() {
                let _ = old.reply.try_send(false);
            }
            state.prompt = Some(Prompt { action, message, user, cookie, input: String::new(), status: Status::Idle, reply, tries: 0 });
            state.update_focus();
        }
        Msg::Cancel { cookie } => {
            if state.prompt.as_ref().map(|p| p.cookie == cookie).unwrap_or(false) {
                state.prompt = None;
                state.update_focus();
            }
        }
        Msg::Result { cookie, ok } => {
            if let Some(p) = &mut state.prompt {
                if p.cookie == cookie {
                    if ok {
                        let _ = p.reply.try_send(true);
                        state.prompt = None;
                        state.update_focus();
                    } else {
                        p.tries += 1;
                        p.status = Status::Wrong;
                    }
                }
            }
        }
        Msg::Failed => {
            // no system bus / another agent: fall back to the GNOME agent if it's there
            for a in ["/usr/lib/polkit-gnome/polkit-gnome-authentication-agent-1", "/usr/libexec/polkit-gnome-authentication-agent-1"] {
                if std::path::Path::new(a).exists() {
                    state.spawn(&[a.to_string()]);
                    break;
                }
            }
        }
    }
    state.redraw = true;
}

pub fn elements(state: &mut State, r: &mut GlesRenderer, full: Rect) -> Vec<Elem> {
    let mut out = vec![];
    let Some(p) = &state.prompt else { return out };
    let (message, user, action, n, status) = (p.message.clone(), p.user.clone(), p.action.clone(), p.input.chars().count(), p.status);
    let w = 560.0;
    let h = 300.0;
    let x = full.x + (full.w - w) / 2.0;
    let y = full.y + (full.h - h) / 2.0;
    let mut texts = vec![];
    if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Face, "認証 AUTHENTICATION", 20.0, FG, x + 28.0, y + 26.0) {
        texts.push(e);
    }
    let msg = state.text.fit(Style::Mono, &message, 13.0, (w - 56.0) as i32);
    if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Mono, &msg, 13.0, FG, x + 28.0, y + 74.0) {
        texts.push(e);
    }
    let act = state.text.fit(Style::Mono, &action, 11.0, (w - 56.0) as i32);
    if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Mono, &act, 11.0, DIM, x + 28.0, y + 98.0) {
        texts.push(e);
    }
    if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Mono, &format!("PASSWORD FOR  {}", user.to_uppercase()), 11.0, DIM, x + 28.0, y + 132.0) {
        texts.push(e);
    }
    if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Mono, "ENTER CONFIRM · ESC CANCEL", 11.0, DIM, x + 28.0, y + h - 34.0) {
        texts.push(e);
    }
    out.extend(texts);
    field(state, r, "pk", x + 28.0, y + 152.0, w - 56.0, n, status, &mut out);
    for (i, c) in PRISM.iter().enumerate() {
        out.push(state.deco.rect(&format!("pk-p{i}"), Rect::new(x + i as f64 * 30.0, y, 30.0, 3.0), rgba(c, 1.0)));
    }
    out.push(state.deco.rect("pk-edge-l", Rect::new(x, y, 3.0, h), rgba(EMBER, 1.0)));
    out.push(state.deco.rect("pk-box", Rect::new(x, y, w, h), rgba(SURF, 1.0)));
    out.push(state.deco.rect("pk-edge", Rect::new(x - 1.0, y - 1.0, w + 2.0, h + 2.0), rgba(LINE, 1.0)));
    out.push(state.deco.rect("pk-dim", full, rgba("#000000", 0.55)));
    out
}
