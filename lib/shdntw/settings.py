"""settings.json — the one owner of ~/.config/shadow-niri/settings.json.

Every program reads and writes the file through here, so they agree on its shape and never lose each
other's changes:

  * load()            the settings with every default filled in (what a program should read)
  * get("a.b", d)     one value by dotted path
  * update(fn)        read-modify-write under a lock: fn gets the file's current contents to change
  * set_key(k, v)     update() for one top-level key
  * save(cur, base)   write back what a long-lived window changed since it loaded `base`; everything else
                      keeps what is on disk now (a pin added by the drawer while Settings was open stays)

Writes take an exclusive lock on settings.json.lock (shadow-wallpaper's jq takes the same lock with flock),
go to a unique temporary file and replace the real one atomically. A file that isn't valid JSON is never
silently replaced: it is moved aside to settings.json.broken-TIME first and a line goes to settings.log.
"""
import contextlib
import copy
import fcntl
import json
import os
import tempfile
import time
from typing import Any, Callable, Dict, Iterator, Optional

from . import paths, runlog

Settings = Dict[str, Any]

DEFAULTS: Settings = {
    "keyboard": {"layout": "us", "variant": "", "options": "", "repeat_delay": 250, "repeat_rate": 40},
    "touchpad": {"tap": True, "natural_scroll": True},
    "focus_follows_mouse": True,
    # theme: "paper" (day) or "night" (lib/shdntw/theme.py); accent: the seal red unless you pick another
    "appearance": {"theme": "paper", "accent": "#C8371D", "gaps": 18, "ring_width": 1, "inactive_opacity": 0.82,
                   "cursor_size": 24, "hot_corner": False},
    "idle": {"lock": 600, "screen_off": 900, "suspend": 0},
    # per screen: {"eDP-1": {"scale": 1.5, "mode": "2560x1600@60", "transform": "normal", "off": False, ...}}
    "outputs": {},
    # hotkeys: custom = your binds, disabled = built-in keys turned off, remap = built-in key → new key
    "binds": {"custom": [], "disabled": [], "remap": {}},
    # owned by shadow-wallpaper (bash + jq)
    "wallpaper": {"path": "", "mode": "fill"},
    # what the hotkeys / bar open: "gui" = the GTK windows, "tui" = shadow-tui in kitty
    "ui": "gui",
    # the hybrid layer: "gui" | "hybrid" | "tui", and app-id regexes it must never move or flip
    "hybrid_mode": "hybrid",
    "hybrid_never": [],
    # the app drawer's pinned apps (desktop ids)
    "drawer": {"pinned": []},
}

OLD_DEFAULT_ACCENT = "#5CFFE0"      # the pre-prism default; a file still carrying it gets the new default
# the accents shipped as defaults (pre-prism, prism ember, Paper's seal red by day and night): an accent
# still at one of these follows the theme's own seal red
DEFAULT_ACCENTS = {OLD_DEFAULT_ACCENT, "#E8491D", "#C8371D", "#D9472B"}


class SettingsError(Exception):
    """settings.json couldn't be written."""


def path() -> str:
    return paths.settings_file()


def deep_merge(base: Settings, over: Optional[Settings]) -> Settings:
    """A copy of base with over laid on top, dicts merged key by key."""
    out = copy.deepcopy(base)
    for k, v in (over or {}).items():
        if isinstance(v, dict) and isinstance(out.get(k), dict):
            out[k] = deep_merge(out[k], v)
        else:
            out[k] = copy.deepcopy(v)
    return out


def _read_disk() -> "tuple[Settings, bool]":
    """(contents, ok). A missing file is ({}, True); unreadable or non-object JSON is ({}, False)."""
    try:
        with open(path(), encoding="utf-8") as f:
            data = json.load(f)
    except FileNotFoundError:
        return {}, True
    except (OSError, ValueError):
        return {}, False
    return (data, True) if isinstance(data, dict) else ({}, False)


def read_raw() -> Settings:
    """Exactly what is in the file (no defaults); {} when it is missing or broken."""
    return _read_disk()[0]


# desktop ids from before every shdntw window shared the org.shdntw.sakura.* app id family
RENAMED_DESKTOP_IDS = {f"shadow.niri.{n}.desktop": f"org.shdntw.sakura.{n}.desktop" for n in ("Apps", "Fix", "Settings")}


def _migrate(data: Settings) -> Settings:
    ap = data.get("appearance")
    if isinstance(ap, dict) and str(ap.get("accent", "")).upper() == OLD_DEFAULT_ACCENT:
        ap["accent"] = DEFAULTS["appearance"]["accent"]
    drawer = data.get("drawer")
    if isinstance(drawer, dict) and isinstance(drawer.get("pinned"), list):
        drawer["pinned"] = [RENAMED_DESKTOP_IDS.get(p, p) for p in drawer["pinned"]]
    return data


def load() -> Settings:
    """The settings, every default filled in."""
    return deep_merge(DEFAULTS, _migrate(read_raw()))


def get(dotted: str, default: Any = None) -> Any:
    """One value by dotted path ("appearance.accent"), defaults included."""
    v: Any = load()
    for k in dotted.split("."):
        if not isinstance(v, dict) or k not in v:
            return default
        v = v[k]
    return v


@contextlib.contextmanager
def _locked() -> Iterator[None]:
    os.makedirs(paths.config_dir(), exist_ok=True)
    with open(path() + ".lock", "a") as lk:
        fcntl.flock(lk, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(lk, fcntl.LOCK_UN)


def write_json(target: str, data: Any) -> None:
    """Write JSON atomically: a unique temp file in the same folder, then os.replace (readers never see a
    half-written file, and two writers never share a temp name). Raises OSError."""
    folder = os.path.dirname(target) or "."
    os.makedirs(folder, exist_ok=True)
    fd, tmp = tempfile.mkstemp(prefix="." + os.path.basename(target) + ".", suffix=".tmp", dir=folder)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            json.dump(data, f, indent=2, ensure_ascii=False)
            f.write("\n")
        os.replace(tmp, target)
    except BaseException:
        with contextlib.suppress(OSError):
            os.unlink(tmp)
        raise


def _write(data: Settings) -> None:
    write_json(path(), data)


def update(change: Callable[[Settings], None]) -> Settings:
    """Read-modify-write under the lock. `change` edits the file's current contents in place.
    Returns what was written. Raises SettingsError when the file can't be written."""
    try:
        with _locked():
            data, ok = _read_disk()
            if not ok and os.path.exists(path()):
                aside = path() + ".broken-" + time.strftime("%Y%m%d-%H%M%S")
                os.replace(path(), aside)
                runlog.log("settings", "settings.json was not valid JSON; kept it as", aside)
            change(data)
            _write(data)
            return data
    except OSError as e:
        raise SettingsError(f"can't write {path()}: {e}") from e


def set_key(key: str, value: Any) -> Settings:
    """Replace one top-level key."""
    def change(d: Settings) -> None:
        d[key] = copy.deepcopy(value)
    return update(change)


_MISSING = object()


def _apply_diff(disk: Settings, base: Settings, cur: Settings) -> None:
    """Make disk carry every change from base → cur (added, changed and removed keys); leave the rest."""
    for k in set(base) | set(cur):
        b, c = base.get(k, _MISSING), cur.get(k, _MISSING)
        if b == c:
            continue
        if c is _MISSING:
            disk.pop(k, None)
        elif isinstance(b, dict) and isinstance(c, dict) and isinstance(disk.get(k), dict):
            _apply_diff(disk[k], b, c)
        else:
            disk[k] = copy.deepcopy(c)


def save(current: Settings, base: Settings) -> Settings:
    """Write what changed between `base` (what this program loaded) and `current` (what it holds now).
    Keys it didn't touch keep what is on disk, so other programs' changes since then survive."""
    return update(lambda disk: _apply_diff(disk, base, current))
