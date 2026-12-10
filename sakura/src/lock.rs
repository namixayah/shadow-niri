//! The lock screen, built in: drawn by sakura, the password checked through PAM on a thread. Locking apps
//! (swaylock, hyprlock…) work too through ext-session-lock; while either is up nothing of the desktop is
//! drawn and no window gets input.

use smithay::{
    backend::renderer::{
        element::{surface::render_elements_from_surface_tree, Kind},
        gles::GlesRenderer,
        utils::with_renderer_surface_state,
    },
    input::keyboard::Keysym,
    reexports::{calloop::channel::Sender, wayland_server::protocol::wl_surface::WlSurface},
    utils::{Physical, Point, Scale},
    wayland::session_lock::{LockSurface, SessionLocker},
};

use crate::{
    layout::Rect,
    render::{rgba, text_el, Elem, DIM, EMBER, FG, LINE, PRISM, SURF, VOID},
    state::State,
    text::Style,
};

#[derive(Default, PartialEq, Clone, Copy)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    Wrong,
}

pub struct Builtin {
    pub input: String,
    pub status: Status,
    pub user: String,
}

pub struct Ext {
    locker: Option<SessionLocker>,
    /// each locking-app surface with the screen it covers
    pub surfaces: Vec<(LockSurface, String)>,
}

#[derive(Default)]
pub struct Lock {
    pub builtin: Option<Builtin>,
    pub ext: Option<Ext>,
    pub pam_tx: Option<Sender<bool>>,
}

pub enum Entry {
    Submit,
    Cancel,
    Edited,
    Ignored,
}

/// Typing into a password field (shared with the polkit prompt).
pub fn edit(input: &mut String, sym: Keysym, ch: Option<char>, ctrl: bool) -> Entry {
    match sym {
        Keysym::Return | Keysym::KP_Enter => Entry::Submit,
        Keysym::Escape => Entry::Cancel,
        Keysym::BackSpace => {
            if ctrl {
                input.clear();
            } else {
                input.pop();
            }
            Entry::Edited
        }
        _ => {
            if ctrl && matches!(sym, Keysym::u | Keysym::U) {
                input.clear();
                return Entry::Edited;
            }
            match ch {
                Some(c) if !c.is_control() && !ctrl => {
                    input.push(c);
                    Entry::Edited
                }
                _ => Entry::Ignored,
            }
        }
    }
}

impl Lock {
    pub fn active(&self) -> bool {
        self.builtin.is_some() || self.ext.is_some()
    }

    pub fn focus_surface(&self) -> Option<WlSurface> {
        self.ext.as_ref().and_then(|e| e.surfaces.first().map(|s| s.0.wl_surface().clone()))
    }

    pub fn lock_builtin(&mut self) {
        if self.builtin.is_none() {
            self.builtin = Some(Builtin { input: String::new(), status: Status::Idle, user: crate::pam::user_name() });
        }
    }

    pub fn ext_lock(&mut self, locker: SessionLocker) {
        self.ext = Some(Ext { locker: Some(locker), surfaces: vec![] });
    }

    pub fn ext_surface(&mut self, s: LockSurface, output: String) {
        if let Some(e) = &mut self.ext {
            e.surfaces.push((s, output));
        }
    }

    pub fn ext_unlock(&mut self) {
        self.ext = None;
        // unlocking through the locking app also ends sakura's own lock
        self.builtin = None;
    }

    /// The locking app drew its first frame: the session counts as locked from now on.
    pub fn commit(&mut self, surface: &WlSurface) {
        if let Some(e) = &mut self.ext {
            if e.surfaces.iter().any(|s| s.0.wl_surface() == surface) {
                let has = with_renderer_surface_state(surface, |s| s.buffer().is_some()).unwrap_or(false);
                if has {
                    if let Some(l) = e.locker.take() {
                        l.lock();
                    }
                }
            }
        }
    }

    /// A key while sakura's own lock is up. Returns true when handled.
    pub fn key(&mut self, sym: Keysym, ch: Option<char>, ctrl: bool) -> bool {
        let Some(b) = &mut self.builtin else { return false };
        if b.status == Status::Checking {
            return true;
        }
        match edit(&mut b.input, sym, ch, ctrl) {
            Entry::Submit => {
                if b.input.is_empty() {
                    return true;
                }
                b.status = Status::Checking;
                let (user, pw) = (b.user.clone(), std::mem::take(&mut b.input));
                if let Some(tx) = self.pam_tx.clone() {
                    std::thread::spawn(move || {
                        let ok = crate::pam::check(&user, &pw);
                        let _ = tx.send(ok);
                    });
                }
            }
            Entry::Cancel => b.input.clear(),
            Entry::Edited => b.status = Status::Idle,
            Entry::Ignored => {}
        }
        true
    }

    pub fn pam_result(&mut self, ok: bool) {
        if let Some(b) = &mut self.builtin {
            if ok {
                self.builtin = None;
            } else {
                b.status = Status::Wrong;
                b.input.clear();
            }
        }
    }
}

fn clock() -> (String, String) {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        let days = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
        let months = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
        (
            format!("{:02}:{:02}", tm.tm_hour, tm.tm_min),
            format!("{} {:02} {} {}", days[tm.tm_wday as usize % 7], tm.tm_mday, months[tm.tm_mon as usize % 12], 1900 + tm.tm_year),
        )
    }
}

/// A password field: label, box, dots, status line. Shared with the polkit prompt.
#[allow(clippy::too_many_arguments)]
pub fn field(state: &mut State, r: &mut GlesRenderer, key: &str, x: f64, y: f64, w: f64, n: usize, status: Status, out: &mut Vec<Elem>) {
    let h = 46.0;
    let dots: String = "●".repeat(n.min(32));
    if !dots.is_empty() {
        if let Some((e, _, th)) = text_el(r, &mut state.text, Style::Mono, &dots, 16.0, FG, x + 16.0, y + (h - 20.0) / 2.0) {
            let _ = th;
            out.push(e);
        }
    } else if status != Status::Checking {
        if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Mono, "PASSWORD", 12.0, DIM, x + 16.0, y + 15.0) {
            out.push(e);
        }
    }
    let msg = match status {
        Status::Idle => None,
        Status::Checking => Some(("CHECKING…", DIM)),
        Status::Wrong => Some(("WRONG PASSWORD — TRY AGAIN", EMBER)),
    };
    if let Some((m, c)) = msg {
        if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Mono, m, 12.0, c, x, y + h + 12.0) {
            out.push(e);
        }
    }
    let edge = if status == Status::Wrong { EMBER } else { LINE };
    out.push(state.deco.rect(&format!("{key}-caret"), Rect::new(x, y, 3.0, h), rgba(EMBER, 1.0)));
    out.push(state.deco.rect(&format!("{key}-t"), Rect::new(x, y, w, 1.0), rgba(edge, 1.0)));
    out.push(state.deco.rect(&format!("{key}-b"), Rect::new(x, y + h - 1.0, w, 1.0), rgba(edge, 1.0)));
    out.push(state.deco.rect(&format!("{key}-r"), Rect::new(x + w - 1.0, y, 1.0, h), rgba(edge, 1.0)));
    out.push(state.deco.rect(&format!("{key}-bg"), Rect::new(x, y, w, h), rgba(SURF, 1.0)));
}

pub fn elements(state: &mut State, r: &mut GlesRenderer, full: Rect) -> Vec<Elem> {
    let mut out = vec![];
    // a locking app's own surface, if it has one
    if let Some(e) = &state.lock.ext {
        let here = state.output.as_ref().map(|o| o.name()).unwrap_or_default();
        for (s, on) in &e.surfaces {
            if *on != here {
                continue;
            }
            // the lock surface covers its screen: drawn at the screen's top-left
            let els = render_elements_from_surface_tree(
                r,
                s.wl_surface(),
                Point::<i32, Physical>::from((0, 0)),
                Scale::from(state.deco.scale.max(0.25)),
                1.0,
                Kind::Unspecified,
            );
            out.extend(els.into_iter().map(Elem::Surface));
        }
        if state.lock.builtin.is_none() {
            out.push(state.deco.rect("lock-bg", full, rgba("#000000", 1.0)));
            return out;
        }
    }
    let Some(b) = &state.lock.builtin else { return out };
    let (n, status, user) = (b.input.chars().count(), b.status, b.user.clone());
    let cx = full.x + full.w / 2.0;
    let (time, date) = clock();
    // sized to the screen: a 1280×800 logical screen gets the full design, smaller ones (high scale,
    // small laptops) shrink it so nothing overlaps
    let k = (full.h / 800.0).min(full.w / 1280.0).clamp(0.45, 1.0);
    let clock_px = (150.0 * k) as f32;
    let clock_y = (full.y + full.h * 0.16).max(full.y + 110.0);
    let tw = state.text.width(Style::Face, &time, clock_px) as f64;
    if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Face, &time, clock_px, FG, cx - tw / 2.0, clock_y) {
        out.push(e);
    }
    let date_y = clock_y + clock_px as f64 * 1.12;
    let dw = state.text.width(Style::Mono, &date, 16.0) as f64;
    if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Mono, &date, 16.0, DIM, cx - dw / 2.0, date_y) {
        out.push(e);
    }
    let fw = 420.0f64.min(full.w * 0.8);
    let fx = cx - fw / 2.0;
    let fy = (full.y + full.h * 0.58).max(date_y + 60.0);
    field(state, r, "lock", fx, fy, fw, n, status, &mut out);
    if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Mono, &format!("USER  {}", user.to_uppercase()), 12.0, DIM, fx, fy - 26.0) {
        out.push(e);
    }
    if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Face, "shdntw//sakura", 22.0, FG, full.x + 60.0, full.y + 48.0) {
        out.push(e);
    }
    let hint = "ENTER UNLOCK · ESC CLEAR · 施錠 LOCKED";
    let hw = state.text.width(Style::Mono, hint, 12.0) as f64;
    if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Mono, hint, 12.0, DIM, cx - hw / 2.0, full.y + full.h - 60.0) {
        out.push(e);
    }
    // the big faint 桜 and the prism ticks
    if let Some((e, _, _)) = text_el(r, &mut state.text, Style::Face, "桜", full.h as f32 * 0.7, "#2a1a14", full.x + full.w * 0.58, full.y + full.h * 0.12) {
        out.push(e);
    }
    for (i, c) in PRISM.iter().enumerate() {
        out.push(state.deco.rect(&format!("lock-p{i}"), Rect::new(full.x + 60.0 + i as f64 * 40.0, full.y + 84.0, 30.0, 4.0), rgba(c, 1.0)));
    }
    out.push(state.deco.rect("lock-ember", Rect::new(full.x + 36.0, full.y + 50.0, 12.0, 12.0), rgba(EMBER, 1.0)));
    out.push(state.deco.rect("lock-bg", full, rgba(VOID, 1.0)));
    out
}
