//! Reads the niri config the desktop already has (~/.config/niri/config.kdl): binds, spawn-at-startup,
//! environment, layout gaps / widths, keyboard layout, touchpad, and the window rules sakura understands.
//! Anything else in the file is ignored, so the same file keeps working for niri (the fallback).

use kdl::{KdlDocument, KdlNode, KdlValue};
use regex::Regex;

use crate::layout;

#[derive(Debug, Clone)]
pub struct Bind {
    pub mods: Mods,
    pub key: String,
    pub action: Action,
    pub allow_locked: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mods {
    pub logo: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

#[derive(Debug, Clone)]
pub struct Action {
    pub name: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Rule {
    pub app_id: Option<Regex>,
    pub title: Option<Regex>,
    /// every `match` line of the rule: (app id, title); the rule applies when any of them matches, as in niri
    pub matches: Vec<(Option<Regex>, Option<Regex>)>,
    pub floating: Option<bool>,
    /// `open-focused false`: the window opens without taking focus
    pub focused: Option<bool>,
    pub fullscreen: Option<bool>,
    pub width: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct Keyboard {
    pub layout: String,
    pub variant: String,
    pub options: String,
    pub model: String,
}

#[derive(Debug, Clone)]
pub struct Touchpad {
    pub tap: bool,
    pub natural_scroll: bool,
}

/// An `output "name" { … }` block: what 設定 SETTINGS → DISPLAY writes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OutputCfg {
    pub name: String,
    /// "1920x1080" or "1920x1080@60.000"
    pub mode: Option<(u16, u16, Option<f64>)>,
    pub scale: Option<f64>,
    /// niri's names: normal 90 180 270 flipped flipped-90 flipped-180 flipped-270
    pub transform: Option<String>,
    pub off: bool,
    /// `position x=1920 y=0` (logical pixels), else screens sit side by side
    pub position: Option<(i32, i32)>,
    /// `focus-at-startup` (niri's name for it): the primary screen — focused at start and when it's
    /// plugged in, and where a removed screen's windows go. Settings → DISPLAY → PRIMARY writes it.
    pub primary: bool,
}

pub fn parse_mode(s: &str) -> Option<(u16, u16, Option<f64>)> {
    let (res, hz) = match s.split_once('@') {
        Some((a, b)) => (a, b.parse::<f64>().ok()),
        None => (s, None),
    };
    let (w, h) = res.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?, hz))
}

#[derive(Debug, Clone)]
pub struct Config {
    pub binds: Vec<Bind>,
    pub startup: Vec<Vec<String>>,
    pub env: Vec<(String, Option<String>)>,
    pub layout: layout::Config,
    pub keyboard: Keyboard,
    pub touchpad: Touchpad,
    pub rules: Vec<Rule>,
    pub outputs: Vec<OutputCfg>,
    pub warp_mouse: bool,
    /// niri's `focus-follows-mouse`: hovering a window makes it the active one (only windows already fully on
    /// screen while `max-scroll-amount` is 0%, so the strip never slides under the pointer)
    pub focus_follows_mouse: bool,
    pub ffm_scroll: bool,
    pub path: Option<std::path::PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            binds: default_binds(),
            startup: vec![],
            env: vec![],
            layout: layout::Config::default(),
            keyboard: Keyboard::default(),
            touchpad: Touchpad { tap: true, natural_scroll: true },
            rules: vec![],
            outputs: vec![],
            warp_mouse: false,
            focus_follows_mouse: false,
            ffm_scroll: false,
            path: None,
        }
    }
}

fn s(v: &KdlValue) -> Option<String> {
    match v {
        KdlValue::String(s) => Some(s.clone()),
        KdlValue::Integer(i) => Some(i.to_string()),
        KdlValue::Float(f) => Some(f.to_string()),
        KdlValue::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn args(n: &KdlNode) -> Vec<String> {
    n.entries().iter().filter(|e| e.name().is_none()).filter_map(|e| s(e.value())).collect()
}

fn prop(n: &KdlNode, key: &str) -> Option<KdlValue> {
    n.entries().iter().find(|e| e.name().map(|x| x.value()) == Some(key)).map(|e| e.value().clone())
}

fn first_f(n: &KdlNode) -> Option<f64> {
    n.entries().iter().find(|e| e.name().is_none()).and_then(|e| match e.value() {
        KdlValue::Integer(i) => Some(*i as f64),
        KdlValue::Float(f) => Some(*f),
        _ => None,
    })
}

fn children(n: &KdlNode) -> &[KdlNode] {
    n.children().map(|d| d.nodes()).unwrap_or(&[])
}

/// "true"/"false" child flag, or a bare node meaning true
fn flag(n: &KdlNode) -> bool {
    match n.entries().first().map(|e| e.value()) {
        Some(KdlValue::Bool(b)) => *b,
        _ => true,
    }
}

fn width_of(n: &KdlNode) -> Option<f64> {
    children(n).iter().find(|c| c.name().value() == "proportion").and_then(first_f)
}

pub fn parse_key(k: &str) -> Option<(Mods, String)> {
    let mut m = Mods::default();
    let parts: Vec<&str> = k.split('+').collect();
    let (key, mods) = parts.split_last()?;
    for p in mods {
        match p.to_ascii_lowercase().as_str() {
            "mod" | "super" | "win" | "logo" | "mod4" => m.logo = true,
            "ctrl" | "control" => m.ctrl = true,
            "alt" | "mod1" => m.alt = true,
            "shift" => m.shift = true,
            "iso_level3_shift" | "mod5" => {}
            _ => return None,
        }
    }
    Some((m, key.to_string()))
}

impl Config {
    pub fn output(&self, name: &str) -> OutputCfg {
        self.outputs.iter().rev().find(|o| o.name == name).cloned().unwrap_or_default()
    }

    /// The primary screen's name (the first `focus-at-startup` output that isn't switched off).
    pub fn primary(&self) -> Option<String> {
        // a later block for the same screen wins, as everywhere else
        self.outputs.iter().map(|o| self.output(&o.name)).find(|o| o.primary && !o.off).map(|o| o.name)
    }

    pub fn path() -> std::path::PathBuf {
        if let Ok(p) = std::env::var("SAKURA_CONFIG") {
            return p.into();
        }
        let base = std::env::var("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config"));
        base.join("niri/config.kdl")
    }

    pub fn mtime() -> Option<std::time::SystemTime> {
        std::fs::metadata(Self::path()).and_then(|m| m.modified()).ok()
    }

    /// For a reload: the new config, or None when the file is there but doesn't parse (half-written by an
    /// editor, a typo) — then the running settings stay, as in niri, instead of dropping to defaults.
    pub fn reload() -> Option<Self> {
        let path = Self::path();
        let txt = std::fs::read_to_string(&path).ok()?;
        match Self::parse(&txt) {
            Ok(mut c) => {
                c.path = Some(path);
                Some(c)
            }
            Err(e) => {
                tracing::warn!("config {path:?}: {e} — keeping the settings already in use");
                None
            }
        }
    }

    pub fn load() -> Self {
        let path = Self::path();
        let mut c = match std::fs::read_to_string(&path) {
            Ok(txt) => Self::parse(&txt).unwrap_or_else(|e| {
                tracing::warn!("config {path:?}: {e} — using defaults");
                Self::default()
            }),
            Err(_) => {
                tracing::info!("no config at {path:?} — using defaults");
                Self::default()
            }
        };
        c.path = Some(path);
        c
    }

    pub fn parse(txt: &str) -> anyhow::Result<Self> {
        let doc: KdlDocument = txt.parse().map_err(|e| anyhow::anyhow!("{e:?}"))?;
        let mut c = Config { binds: vec![], ..Default::default() };
        for n in doc.nodes() {
            match n.name().value() {
                "spawn-at-startup" => c.startup.push(args(n)),
                "spawn-sh-at-startup" => {
                    if let Some(cmd) = args(n).first() {
                        c.startup.push(vec!["sh".into(), "-c".into(), cmd.clone()]);
                    }
                }
                "environment" => {
                    for e in children(n) {
                        let v = e.entries().first().and_then(|x| match x.value() {
                            KdlValue::Null => None,
                            v => s(v),
                        });
                        c.env.push((e.name().value().to_string(), v));
                    }
                }
                "binds" => {
                    for b in children(n) {
                        let Some((mods, key)) = parse_key(b.name().value()) else { continue };
                        let Some(a) = children(b).first() else { continue };
                        let allow_locked = matches!(prop(b, "allow-when-locked"), Some(KdlValue::Bool(true)));
                        c.binds.push(Bind {
                            mods,
                            key,
                            action: Action { name: a.name().value().to_string(), args: args(a) },
                            allow_locked,
                        });
                    }
                }
                "layout" => {
                    for l in children(n) {
                        match l.name().value() {
                            "gaps" => {
                                if let Some(g) = first_f(l) {
                                    c.layout.gaps = g;
                                }
                            }
                            "default-column-width" => {
                                if let Some(w) = width_of(l) {
                                    c.layout.default_width = w;
                                }
                            }
                            "preset-column-widths" => {
                                let v: Vec<f64> = children(l)
                                    .iter()
                                    .filter(|x| x.name().value() == "proportion")
                                    .filter_map(first_f)
                                    .collect();
                                if !v.is_empty() {
                                    c.layout.presets = v;
                                }
                            }
                            "always-center-single-column" => c.layout.center_single = flag(l),
                            _ => {}
                        }
                    }
                }
                "input" => {
                    for i in children(n) {
                        match i.name().value() {
                            "keyboard" => {
                                for k in children(i) {
                                    if k.name().value() == "xkb" {
                                        for x in children(k) {
                                            let v = args(x).first().cloned().unwrap_or_default();
                                            match x.name().value() {
                                                "layout" => c.keyboard.layout = v,
                                                "variant" => c.keyboard.variant = v,
                                                "options" => c.keyboard.options = v,
                                                "model" => c.keyboard.model = v,
                                                _ => {}
                                            }
                                        }
                                    }
                                }
                            }
                            "touchpad" => {
                                c.touchpad.tap = children(i).iter().any(|x| x.name().value() == "tap");
                                c.touchpad.natural_scroll =
                                    children(i).iter().any(|x| x.name().value() == "natural-scroll");
                            }
                            "warp-mouse-to-focus" => c.warp_mouse = true,
                            "focus-follows-mouse" => {
                                c.focus_follows_mouse = true;
                                // max-scroll-amount="0%" (or unset → niri's default, any amount)
                                c.ffm_scroll = i
                                    .entries()
                                    .iter()
                                    .find(|e| e.name().map(|n| n.value()) == Some("max-scroll-amount"))
                                    .and_then(|e| e.value().as_string().map(|v| v.trim_end_matches('%').trim().parse::<f64>().unwrap_or(0.0) > 0.0))
                                    .unwrap_or(true);
                            }
                            _ => {}
                        }
                    }
                }
                "output" => {
                    let mut o = OutputCfg { name: args(n).first().cloned().unwrap_or_default(), ..Default::default() };
                    for x in children(n) {
                        match x.name().value() {
                            "scale" => o.scale = first_f(x).filter(|v| (0.5..=4.0).contains(v)),
                            "mode" => o.mode = args(x).first().and_then(|m| parse_mode(m)),
                            "transform" => o.transform = args(x).first().cloned(),
                            "off" => o.off = true,
                            "focus-at-startup" => o.primary = true,
                            "position" => {
                                let num = |k: &str| match prop(x, k) {
                                    Some(KdlValue::Integer(v)) => Some(v as i32),
                                    Some(KdlValue::Float(v)) => Some(v as i32),
                                    _ => None,
                                };
                                if let (Some(px), Some(py)) = (num("x"), num("y")) {
                                    o.position = Some((px, py));
                                }
                            }
                            _ => {}
                        }
                    }
                    c.outputs.push(o);
                }
                "window-rule" => {
                    let mut r = Rule::default();
                    for x in children(n) {
                        match x.name().value() {
                            "match" => {
                                let a = match prop(x, "app-id") { Some(KdlValue::String(a)) => Regex::new(&a).ok(), _ => None };
                                let t = match prop(x, "title") { Some(KdlValue::String(t)) => Regex::new(&t).ok(), _ => None };
                                if a.is_some() || t.is_some() {
                                    r.app_id = a.clone().or(r.app_id.take());
                                    r.title = t.clone().or(r.title.take());
                                    r.matches.push((a, t));
                                }
                            }
                            "open-floating" => r.floating = Some(flag(x)),
                            "open-focused" => r.focused = Some(flag(x)),
                            "open-fullscreen" => r.fullscreen = Some(flag(x)),
                            "default-column-width" => r.width = width_of(x),
                            _ => {}
                        }
                    }
                    if !r.matches.is_empty() {
                        c.rules.push(r);
                    }
                }
                _ => {}
            }
        }
        if c.binds.is_empty() {
            c.binds = default_binds();
        }
        Ok(c)
    }

    /// What the window rules say for a new window.
    pub fn rules_for(&self, app_id: &str, title: &str) -> Rule {
        let mut out = Rule::default();
        for r in &self.rules {
            let hit = r.matches.iter().any(|(a, t)| {
                a.as_ref().map(|re| re.is_match(app_id)).unwrap_or(true) && t.as_ref().map(|re| re.is_match(title)).unwrap_or(true)
            });
            if hit {
                out.floating = r.floating.or(out.floating);
                out.focused = r.focused.or(out.focused);
                out.fullscreen = r.fullscreen.or(out.fullscreen);
                out.width = r.width.or(out.width);
            }
        }
        out
    }
}

fn b(k: &str, name: &str, args: &[&str]) -> Bind {
    let (mods, key) = parse_key(k).unwrap();
    Bind {
        mods,
        key,
        action: Action { name: name.into(), args: args.iter().map(|s| s.to_string()).collect() },
        allow_locked: false,
    }
}

/// When there is no config: enough to get around.
fn default_binds() -> Vec<Bind> {
    vec![
        b("Mod+Return", "spawn", &["kitty"]),
        b("Mod+T", "spawn", &["kitty"]),
        b("Mod+Space", "spawn", &["fuzzel"]),
        b("Mod+Q", "close-window", &[]),
        b("Mod+H", "focus-column-left", &[]),
        b("Mod+L", "focus-column-right", &[]),
        b("Mod+Left", "focus-column-left", &[]),
        b("Mod+Right", "focus-column-right", &[]),
        b("Mod+J", "focus-window-or-workspace-down", &[]),
        b("Mod+K", "focus-window-or-workspace-up", &[]),
        b("Mod+Down", "focus-workspace-down", &[]),
        b("Mod+Up", "focus-workspace-up", &[]),
        b("Mod+F", "maximize-column", &[]),
        b("Mod+Shift+F", "fullscreen-window", &[]),
        b("Mod+V", "toggle-window-floating", &[]),
        b("Mod+Z", "minimize-window", &[]),
        b("Mod+Shift+Z", "restore-window", &[]),
        b("Mod+Alt+L", "lock", &[]),
        b("Mod+Shift+E", "quit", &[]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_desktop_config() {
        let txt = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../niri/config.kdl")).unwrap();
        let c = Config::parse(&txt).unwrap();
        assert!(c.binds.len() > 40, "binds: {}", c.binds.len());
        assert!(c.startup.iter().any(|s| s.first().map(|x| x == "waybar").unwrap_or(false)));
        assert!(c.binds.iter().any(|b| b.action.name == "spawn"));
        assert!(!c.rules.is_empty());
    }
}

#[cfg(test)]
mod output_tests {
    /// The block 設定 SETTINGS → DISPLAY writes.
    #[test]
    fn settings_output_block() {
        let c = super::Config::parse("output \"eDP-1\" {\n    mode \"2560x1600@165.000\"\n    scale 1.25\n    transform \"90\"\n}\n").unwrap();
        let o = c.output("eDP-1");
        assert_eq!(o.mode, Some((2560, 1600, Some(165.0))));
        assert_eq!(o.scale, Some(1.25));
        assert_eq!(o.transform.as_deref(), Some("90"));
        assert_eq!(c.output("HDMI-A-1").scale, None);
    }
    #[test]
    fn rule_with_several_matches() {
        let c = super::Config::parse("window-rule {\n    match app-id=\"^pavucontrol$\"\n    match app-id=\"^nm-connection-editor$\"\n    open-floating true\n}\nwindow-rule {\n    match app-id=\"^shelf$\"\n    open-focused false\n}\n").unwrap();
        assert_eq!(c.rules_for("pavucontrol", "").floating, Some(true));
        assert_eq!(c.rules_for("nm-connection-editor", "").floating, Some(true));
        assert_eq!(c.rules_for("firefox", "").floating, None);
        assert_eq!(c.rules_for("shelf", "").focused, Some(false));
    }

    #[test]
    fn primary_screen() {
        let c = super::Config::parse("output \"eDP-1\" {\n    scale 1.5\n}\noutput \"DP-2\" {\n    focus-at-startup\n}\n").unwrap();
        assert_eq!(c.primary().as_deref(), Some("DP-2"));
        let c = super::Config::parse("output \"DP-2\" {\n    focus-at-startup\n    off\n}\n").unwrap();
        assert_eq!(c.primary(), None);
        assert!(super::Config::parse("output \"x\" {\n# not kdl\n}\n").is_err());
    }

    #[test]
    fn focus_follows_mouse() {
        let c = super::Config::parse("input {\n    focus-follows-mouse max-scroll-amount=\"0%\"\n}\n").unwrap();
        assert!(c.focus_follows_mouse && !c.ffm_scroll);
        let c = super::Config::parse("input {\n    focus-follows-mouse\n}\n").unwrap();
        assert!(c.focus_follows_mouse && c.ffm_scroll);
        let c = super::Config::parse("input {\n    warp-mouse-to-focus\n}\n").unwrap();
        assert!(!c.focus_follows_mouse);
    }

}
