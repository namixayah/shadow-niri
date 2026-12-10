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

/// `$XDG_RUNTIME_DIR/shdntw-polkit`: which agent serves this session ("sakura PID" / "shadow-polkit PID"), so
/// the session checks (shadow-hybrid, shadow-doctor, the fix center) don't start a second one.
pub fn mark(who: &str) {
    if let Ok(d) = std::env::var("XDG_RUNTIME_DIR") {
        let _ = std::fs::write(format!("{d}/shdntw-polkit"), format!("{who}\n"));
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
        let locale = std::env::var("LANG").unwrap_or_else(|_| "en_US.UTF-8".into());
        let register = |kind: &str| -> Result<(), String> {
            let mut subject: HashMap<&str, Value> = HashMap::new();
            if kind == "unix-session" {
                subject.insert("session-id", Value::from(std::env::var("XDG_SESSION_ID").unwrap_or_default()));
            } else {
                let pid = std::process::id();
                let start = std::fs::read_to_string(format!("/proc/{pid}/stat"))
                    .ok()
                    .and_then(|s| s.rsplit(')').next().and_then(|r| r.split_whitespace().nth(19).and_then(|x| x.parse::<u64>().ok())))
                    .unwrap_or(0);
                subject.insert("pid", Value::from(pid));
                subject.insert("start-time", Value::from(start));
            }
            conn.call_method(
                Some("org.freedesktop.PolicyKit1"),
                "/org/freedesktop/PolicyKit1/Authority",
                Some("org.freedesktop.PolicyKit1.Authority"),
                "RegisterAuthenticationAgent",
                &((kind, subject), locale.as_str(), path),
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
        };
        // the login session first; polkit refuses it when the session id is stale or this process sits outside
        // the session (a systemd user service), and then the process itself works (polkit maps it to the
        // user's display session)
        let mut kinds = vec![];
        if std::env::var("XDG_SESSION_ID").map(|v| !v.is_empty()).unwrap_or(false) {
            kinds.push("unix-session");
        }
        kinds.push("unix-process");
        let mut last = String::new();
        let mut ok = None;
        'outer: for round in 0..2 {
            for kind in &kinds {
                match register(kind) {
                    Ok(()) => {
                        ok = Some(*kind);
                        break 'outer;
                    }
                    Err(e) => last = e,
                }
            }
            // a stray GNOME agent (started by an older reload or by hand) holds the session: ours replaces it
            if round == 0 && last.to_lowercase().contains("already") {
                let uid = unsafe { libc::getuid() }.to_string();
                let _ = std::process::Command::new("pkill")
                    .args(["-u", &uid, "-f", "polkit-gnome-authentication-agent-1|shadow-polkit"])
                    .status();
                std::thread::sleep(std::time::Duration::from_millis(700));
            } else {
                break;
            }
        }
        match ok {
            Some(kind) => {
                tracing::info!("polkit agent registered ({kind})");
                mark(&format!("sakura {}", std::process::id()));
            }
            None => {
                tracing::warn!("polkit agent: register failed: {last}");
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
            // the built-in agent couldn't register: the standalone shdntw box takes over (it falls back to
            // polkit-gnome itself when it can't run), so password prompts never stop working
            mark("none");
            let own = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("shadow-polkit")));
            let cmd = own.filter(|p| p.exists()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| "shadow-polkit".into());
            state.spawn(&["env".into(), "SHADOW_POLKIT_FALLBACK=1".into(), cmd]);
            state.spawn(&["notify-send".into(), "-a".into(), "shdntw//sakura".into(), "認証 PASSWORD BOX".into(),
                "sakura's built-in one couldn't start · the shdntw//sakura agent took over".into()]);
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
