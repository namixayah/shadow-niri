"""Hotkeys: one spelling for key combos, the niri actions the editor offers, and how a bind is written
into niri's config (KDL) and Wayfire's (wayfire.ini [command] section).

A bind in settings.json ("binds" → "custom"):
    {"key": "Mod+B", "type": "command", "command": "firefox", "title": "…", "locked": false, "no_repeat": false}
    {"key": "Mod+Alt+3", "type": "action", "action": "focus-workspace", "arg": "3"}
"""
import os
import re
import shlex
from typing import Dict, List, Mapping, Optional

from . import paths

TEMPLATE = os.path.join(paths.repo_dir(), "niri", "config.kdl")


def kdl_str(v: object) -> str:
    """A KDL string literal."""
    s = str(v).replace("\\", "\\\\").replace('"', '\\"')
    return '"' + s.replace("\n", "\\n").replace("\r", "\\r").replace("\t", "\\t") + '"'


# niri actions offered in the editor: (action, argument kind, label). kind: None | "int" | "str"
NIRI_ACTIONS = [
    ("close-window", None, "close window"), ("fullscreen-window", None, "fullscreen"),
    ("toggle-windowed-fullscreen", None, "windowed fullscreen"), ("maximize-column", None, "maximize column"),
    ("center-column", None, "center column"), ("toggle-window-floating", None, "float / tile window"),
    ("switch-focus-between-floating-and-tiling", None, "focus floating ↔ tiling"),
    ("toggle-column-tabbed-display", None, "tabbed column"), ("toggle-overview", None, "overview"),
    ("focus-column-left", None, "focus column left"), ("focus-column-right", None, "focus column right"),
    ("focus-column-first", None, "focus first column"), ("focus-column-last", None, "focus last column"),
    ("focus-window-down", None, "focus window down"), ("focus-window-up", None, "focus window up"),
    ("focus-window-or-workspace-down", None, "focus window / workspace down"),
    ("focus-window-or-workspace-up", None, "focus window / workspace up"),
    ("move-column-left", None, "move column left"), ("move-column-right", None, "move column right"),
    ("move-window-down", None, "move window down"), ("move-window-up", None, "move window up"),
    ("consume-or-expel-window-left", None, "pull window into column ←"),
    ("consume-or-expel-window-right", None, "pull window into column →"),
    ("expel-window-from-column", None, "expel window from column"),
    ("focus-workspace", "int", "go to workspace N"), ("move-column-to-workspace", "int", "move column to workspace N"),
    ("move-window-to-workspace", "int", "move window to workspace N"),
    ("focus-workspace-down", None, "next workspace"), ("focus-workspace-up", None, "previous workspace"),
    ("focus-workspace-previous", None, "last used workspace"),
    ("move-column-to-workspace-down", None, "move column to next workspace"),
    ("move-column-to-workspace-up", None, "move column to previous workspace"),
    ("focus-monitor-left", None, "focus monitor left"), ("focus-monitor-right", None, "focus monitor right"),
    ("move-column-to-monitor-left", None, "move column to monitor left"),
    ("move-column-to-monitor-right", None, "move column to monitor right"),
    ("switch-preset-column-width", None, "cycle column width"), ("switch-preset-window-height", None, "cycle window height"),
    ("reset-window-height", None, "reset window height"), ("expand-column-to-available-width", None, "fill free width"),
    ("set-column-width", "str", "set column width (e.g. 50% or +10%)"),
    ("set-window-height", "str", "set window height (e.g. 50% or -10%)"),
    ("screenshot", None, "screenshot (pick area)"), ("screenshot-screen", None, "screenshot screen"),
    ("screenshot-window", None, "screenshot window"), ("power-off-monitors", None, "monitors off"),
    ("show-hotkey-overlay", None, "show all hotkeys"), ("toggle-keyboard-shortcuts-inhibit", None, "let apps grab keys"),
    ("quit", None, "log out (asks first)"),
]
ACTION_KIND = {a: k for a, k, _ in NIRI_ACTIONS}
MODS = {"mod": "Mod", "super": "Super", "win": "Super", "ctrl": "Ctrl", "control": "Ctrl", "shift": "Shift",
        "alt": "Alt", "iso_level3_shift": "ISO_Level3_Shift", "mod5": "Mod5", "hyper": "Hyper"}
MOD_ORDER = ["Mod", "Super", "Hyper", "Ctrl", "Alt", "Shift", "ISO_Level3_Shift", "Mod5"]


# A key can arrive under several names: typed as a symbol (Super+~, Mod+`), from a key recorder that reports
# the shifted symbol (asciitilde, ISO_Left_Tab, exclam) or from another tool (quoteleft, dead_grave). They all
# mean one physical key; the ones that need Shift say so. niri and Wayfire both bind the physical key.
KEY_ALIASES = {
    "`": ("grave", False), "~": ("grave", True), "quoteleft": ("grave", False), "asciitilde": ("grave", True),
    "dead_grave": ("grave", False), "dead_tilde": ("grave", True),
    "iso_left_tab": ("tab", True), "\t": ("tab", False),
    "-": ("minus", False), "_": ("minus", True), "underscore": ("minus", True),
    "=": ("equal", False), "plus": ("equal", True),
    "[": ("bracketleft", False), "{": ("bracketleft", True), "braceleft": ("bracketleft", True),
    "]": ("bracketright", False), "}": ("bracketright", True), "braceright": ("bracketright", True),
    ";": ("semicolon", False), ":": ("semicolon", True), "colon": ("semicolon", True),
    "'": ("apostrophe", False), '"': ("apostrophe", True), "quotedbl": ("apostrophe", True),
    ",": ("comma", False), "<": ("comma", True), "less": ("comma", True),
    ".": ("period", False), ">": ("period", True), "greater": ("period", True),
    "/": ("slash", False), "?": ("slash", True), "question": ("slash", True),
    "\\": ("backslash", False), "|": ("backslash", True), "bar": ("backslash", True),
    "!": ("1", True), "exclam": ("1", True), "@": ("2", True), "at": ("2", True),
    "#": ("3", True), "numbersign": ("3", True), "$": ("4", True), "dollar": ("4", True),
    "%": ("5", True), "percent": ("5", True), "^": ("6", True), "asciicircum": ("6", True),
    "&": ("7", True), "ampersand": ("7", True), "*": ("8", True), "asterisk": ("8", True),
    "(": ("9", True), "parenleft": ("9", True), ")": ("0", True), "parenright": ("0", True),
    "enter": ("return", False), "esc": ("escape", False), "del": ("delete", False),
    "pgup": ("page_up", False), "prior": ("page_up", False), "pgdn": ("page_down", False),
    "next": ("page_down", False), "sysrq": ("print", False),
}
NAMED_KEYS = ("space", "return", "escape", "tab", "backspace", "delete", "home", "end", "print", "left", "right",
              "up", "down", "comma", "period", "slash", "minus", "equal", "grave", "bracketleft", "bracketright",
              "semicolon", "apostrophe", "backslash", "insert", "page_up", "page_down")


def _split_combo(k: str) -> List[str]:
    """'Mod+Shift++' and 'Super + =' split into their parts; a trailing '+' is the plus key."""
    k = k.replace("\t", "Tab").strip()          # a recorder can hand over the Tab key as a tab character
    plus_key = k.endswith("+") and (len(k) == 1 or k[-2] in "+ ")
    parts = [p for p in re.split(r"\s*\+\s*", k.rstrip("+ ") if plus_key else k) if p]
    return parts + (["plus"] if plus_key else [])


def norm_key(k: Optional[str]) -> str:
    """Canonical spelling of a key combo: modifiers in a fixed order, then the physical key ('mod+shift+q' →
    Mod+Shift+Q, 'super+~' → Super+Shift+Grave, 'Mod+ISO_Left_Tab' → Mod+Shift+Tab). '' when it isn't a key
    combo (unknown modifier, or only modifiers). Super stays Super here; key_id treats it as Mod."""
    parts = _split_combo(k or "")
    if not parts:
        return ""
    mods, key = [], parts[-1]
    if key.lower() in MODS:                     # 'Mod' or 'Ctrl+Shift' alone: no key to press
        return ""
    alias = KEY_ALIASES.get(key) or KEY_ALIASES.get(key.lower())
    if alias:
        key, needs_shift = alias
        if needs_shift:
            parts = parts[:-1] + ["shift", key]
    for p in parts[:-1]:
        m = MODS.get(p.lower())
        if not m:
            return ""
        if m not in mods:
            mods.append(m)
    mods.sort(key=MOD_ORDER.index)
    if len(key) == 1:
        key = key.upper()
    elif key.lower() in NAMED_KEYS:
        key = key[0].upper() + key[1:].lower()
        key = {"Bracketleft": "BracketLeft", "Bracketright": "BracketRight", "Page_up": "Page_Up",
               "Page_down": "Page_Down"}.get(key, key)
    return "+".join(mods + [key])


def key_id(k: Optional[str]) -> str:
    """Identity of a combo for finding clashes: case-free, and Super is Mod (niri's Mod is the Super key on a
    real session, and Wayfire writes both as <super>), so Super+Tab clashes with a built-in Mod+Tab."""
    parts = norm_key(k).lower().split("+")
    if "super" in parts[:-1]:
        parts = [p for p in parts[:-1] if p not in ("super", "mod")] + [parts[-1]]
        parts.insert(0, "mod")
    return "+".join(parts)


def valid_key(k: Optional[str]) -> bool:
    n = norm_key(k)
    return bool(n) and re.fullmatch(r"[A-Za-z0-9_+]+", n) is not None


def template_binds(template: str = "") -> List[Dict[str, str]]:
    """The built-in binds of the niri template: [{"key", "title", "action"}] in file order."""
    try:
        with open(template or TEMPLATE, encoding="utf-8") as f:
            lines = f.read().splitlines()
    except OSError:
        return []
    out, inside = [], False
    for ln in lines:
        if re.match(r"^binds\s*\{", ln):
            inside = True
            continue
        if inside and re.match(r"^\}", ln):
            break
        m = inside and re.match(r"^\s+([A-Za-z0-9_+]+)(\s.*)?\{(.*)\}\s*$", ln)
        if not m:
            continue
        props, body = m.group(2) or "", m.group(3).strip().rstrip(";").strip()
        t = re.search(r'hotkey-overlay-title="([^"]*)"', props)
        out.append({"key": m.group(1), "title": t.group(1) if t else "", "action": body})
    return out


def bind_line(b: Mapping) -> Optional[str]:
    """One custom bind → a KDL line for the binds block (None if it is incomplete)."""
    key = norm_key(b.get("key"))
    if not valid_key(key):
        return None
    props = []
    if b.get("title"):
        props.append(f"hotkey-overlay-title={kdl_str(b['title'])}")
    if b.get("locked"):
        props.append("allow-when-locked=true")
    if b.get("no_repeat"):
        props.append("repeat=false")
    if b.get("type") == "action":
        act = b.get("action", "")
        if act not in ACTION_KIND:
            return None
        arg, kind = str(b.get("arg", "")).strip(), ACTION_KIND[act]
        if kind == "int":
            if not arg.isdigit():
                return None
            body = f"{act} {arg};"
        elif kind == "str":
            if not arg:
                return None
            body = f"{act} {kdl_str(arg)};"
        else:
            body = f"{act};"
    else:
        cmd = (b.get("command") or "").strip()
        if not cmd:
            return None
        body = f"spawn \"sh\" \"-c\" {kdl_str(cmd)};"
    return f"    {key}{' ' + ' '.join(props) if props else ''} {{ {body} }}"


def render_binds_block(lines: List[str], binds: Mapping) -> List[str]:
    """Rewrite the template's binds block: remaps, disabled keys, and your own binds (which win on a clash)."""
    custom = [b for b in binds.get("custom", []) if bind_line(b)]
    disabled = {key_id(k) for k in binds.get("disabled", [])}
    remap = {key_id(k): norm_key(v) for k, v in binds.get("remap", {}).items() if valid_key(v)}
    taken = {key_id(b["key"]) for b in custom}           # yours first
    taken |= {key_id(v) for v in remap.values()}           # then built-ins moved onto a new key
    out = []
    for ln in lines:
        m = re.match(r"^(\s+)([A-Za-z0-9_+]+)((\s.*)?\{.*\}\s*)$", ln)
        if not m:
            out.append(ln)
            continue
        kid = key_id(m.group(2))
        if kid in disabled:
            out.append(f"{m.group(1)}// off in 設定 SETTINGS: {m.group(2)}{m.group(3)}")
        elif kid in remap:
            new = remap[kid]
            if key_id(new) in {key_id(b["key"]) for b in custom}:
                out.append(f"{m.group(1)}// moved to {new}, but that key is yours: {m.group(2)}{m.group(3)}")
            else:
                out.append(f"{m.group(1)}{new}{m.group(3)}   // was {m.group(2)}")
        elif kid in taken:
            out.append(f"{m.group(1)}// replaced in 設定 SETTINGS: {m.group(2)}{m.group(3)}")
        else:
            out.append(ln)
    if custom:
        out.append("")
        out.append("    // ---- your hotkeys (設定 SETTINGS → 鍵 KEYS)")
        out.extend(bind_line(b) for b in custom)
    return out



# ---- Wayfire spelling
WF_KEYS = {"return": "KEY_ENTER", "space": "KEY_SPACE", "escape": "KEY_ESC", "tab": "KEY_TAB",
           "backspace": "KEY_BACKSPACE", "delete": "KEY_DELETE", "home": "KEY_HOME", "end": "KEY_END",
           "print": "KEY_SYSRQ", "left": "KEY_LEFT", "right": "KEY_RIGHT", "up": "KEY_UP", "down": "KEY_DOWN",
           "comma": "KEY_COMMA", "period": "KEY_DOT", "slash": "KEY_SLASH", "minus": "KEY_MINUS",
           "equal": "KEY_EQUAL", "grave": "KEY_GRAVE", "bracketleft": "KEY_LEFTBRACE",
           "bracketright": "KEY_RIGHTBRACE", "semicolon": "KEY_SEMICOLON", "apostrophe": "KEY_APOSTROPHE",
           "backslash": "KEY_BACKSLASH", "insert": "KEY_INSERT", "page_up": "KEY_PAGEUP",
           "page_down": "KEY_PAGEDOWN", "xf86audioraisevolume": "KEY_VOLUMEUP",
           "xf86audiolowervolume": "KEY_VOLUMEDOWN", "xf86audiomute": "KEY_MUTE",
           "xf86monbrightnessup": "KEY_BRIGHTNESSUP", "xf86monbrightnessdown": "KEY_BRIGHTNESSDOWN"}
WF_MODS = {"mod": "<super>", "super": "<super>", "ctrl": "<ctrl>", "alt": "<alt>", "shift": "<shift>"}


def wf_key(k: Optional[str]) -> str:
    """niri key (Mod+Shift+Z) → Wayfire binding (<super> <shift> KEY_Z). '' if it can't be written."""
    n = norm_key(k)
    if not n:
        return ""
    *mods, key = n.split("+")
    out = []
    for m in mods:
        w = WF_MODS.get(m.lower())
        if not w:
            return ""
        out.append(w)
    # letters, digits and F1–F24 have the same name in Wayfire; anything else must be in WF_KEYS (mouse wheel
    # "keys" and media names Wayfire doesn't know come back empty instead of a made-up KEY_ name)
    kc = WF_KEYS.get(key.lower()) or ("KEY_" + key.upper() if re.fullmatch(r"[A-Za-z0-9]|F([1-9]|1[0-9]|2[0-4])", key) else "")
    return " ".join(out + [kc]) if kc else ""


def niri_key_of_wf(binding: str) -> str:
    """Wayfire binding (<super> <shift> KEY_Z) → niri key id (mod+shift+z), to match disabled / remapped keys."""
    rev_mods = {"<super>": "Mod", "<ctrl>": "Ctrl", "<alt>": "Alt", "<shift>": "Shift"}
    rev_keys = {v: k for k, v in WF_KEYS.items()}
    first = binding.split("|")[0].strip().split()
    if not first or not first[-1].startswith("KEY_"):
        return ""
    mods = [rev_mods.get(m, "") for m in first[:-1]]
    if "" in mods:
        return ""
    key = rev_keys.get(first[-1]) or first[-1][4:].lower()
    return key_id("+".join(mods + [key]))


def wf_command_of_bind(b: Mapping) -> str:
    """The shell command a custom bind runs under Wayfire (actions go through `niri msg action`)."""
    if b.get("type") == "action":
        act = b.get("action", "")
        if act not in ACTION_KIND:
            return ""
        arg = str(b.get("arg", "")).strip()
        return f"niri msg action {act}" + (f" {shlex.quote(arg)}" if arg else "")
    return (b.get("command") or "").strip()
