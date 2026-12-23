"""shadow-config — settings and compositor configs from a terminal (no window, no display needed).

    shadow-config --apply           render Wayfire's and niri's configs from settings.json (and, inside the
                                    Wayfire session, apply the screens)
    shadow-config --apply-wayfire   only ~/.config/wayfire.ini (the session runs this before Wayfire starts)
    shadow-config --get KEY         print one setting (dotted path, e.g. idle.lock)

  hotkeys (the same as 設定 SETTINGS → 鍵 KEYS):
    shadow-config --binds                       every hotkey: built-in, changed, yours
    shadow-config --bind KEY COMMAND…           run a command, e.g. --bind Mod+B firefox
    shadow-config --bind KEY --action ACTION [ARG]
                                                a niri action, e.g. --bind Mod+Shift+O --action toggle-overview
    shadow-config --unbind KEY                  remove your hotkey, or turn a built-in one off
    shadow-config --rebind OLD NEW              move a built-in hotkey to another key
    shadow-config --reset-binds                 back to the built-in key map

Everything is saved in ~/.config/shadow-niri/settings.json. `shadow-settings` accepts the same options.
"""
import copy
import json
import sys
from typing import List, Mapping

from . import binds, compositor, settings
from .binds import key_id, norm_key, valid_key

BIND_OPTS = ("--binds", "--bind", "--unbind", "--rebind", "--reset-binds")
OPTS = ("-h", "--help", "--apply", "--apply-wayfire", "--get") + BIND_OPTS


def handles(argv: List[str]) -> bool:
    """argv (without the program name) is a command-line request, not "open the window"."""
    return bool(argv) and argv[0] in OPTS


def _print_binds(b: Mapping) -> int:
    dis = {key_id(k) for k in b["disabled"]}
    rem = {key_id(k): v for k, v in b["remap"].items()}
    mine = {key_id(c["key"]) for c in b["custom"]}
    for t in binds.template_binds():
        k = key_id(t["key"])
        state = "OFF" if k in dis else f"→ {rem[k]}" if k in rem else "REPLACED" if k in mine else ""
        print(f"  {t['key']:<26} {state:<16} {t['title'] or t['action']}")
    for c in b["custom"]:
        what = c.get("command") if c.get("type") != "action" else f"{c.get('action')} {c.get('arg', '')}".strip()
        print(f"★ {norm_key(c['key']):<26} {'YOURS':<16} {c.get('title') or what}")
    return 0


def _is_builtin(key: str) -> bool:
    return any(key_id(t["key"]) == key_id(key) for t in binds.template_binds())


def _change_binds(a: List[str], b: dict) -> int:
    """Edit b (the "binds" settings) for one command; 0 when it changed, else the exit status."""
    cmd = a[0]
    if cmd == "--reset-binds":
        b.clear()
        b.update(copy.deepcopy(settings.DEFAULTS["binds"]))
    elif cmd == "--unbind" and len(a) == 2:
        k = key_id(a[1])
        before = len(b["custom"])
        b["custom"] = [c for c in b["custom"] if key_id(c["key"]) != k]
        if len(b["custom"]) == before:
            if not _is_builtin(a[1]):
                print(f"no hotkey {a[1]}", file=sys.stderr)
                return 1
            b["disabled"] = sorted(set(b["disabled"]) | {norm_key(a[1])})
    elif cmd == "--rebind" and len(a) == 3:
        if not _is_builtin(a[1]) or not valid_key(a[2]):
            print("usage: --rebind BUILT-IN-KEY NEW-KEY (see --binds)", file=sys.stderr)
            return 2
        b["remap"] = {k: v for k, v in b["remap"].items() if key_id(k) != key_id(a[1])}
        b["remap"][norm_key(a[1])] = norm_key(a[2])
    elif cmd == "--bind" and len(a) >= 3:
        if not valid_key(a[1]):
            print(f"not a key combo: {a[1]} (e.g. Mod+Shift+B)", file=sys.stderr)
            return 2
        if a[2] == "--action":
            new = {"key": norm_key(a[1]), "type": "action", "action": a[3] if len(a) > 3 else "",
                   "arg": a[4] if len(a) > 4 else ""}
        else:
            new = {"key": norm_key(a[1]), "type": "command", "command": " ".join(a[2:])}
        if not binds.bind_line(new):
            print("unknown action or missing argument — actions: " + " ".join(binds.ACTION_KIND), file=sys.stderr)
            return 2
        b["custom"] = [c for c in b["custom"] if key_id(c["key"]) != key_id(a[1])] + [new]
    else:
        print("see --help", file=sys.stderr)
        return 2
    return 0


def cli_binds(a: List[str]) -> int:
    s = settings.load()
    if a[0] == "--binds":
        return _print_binds(s["binds"])
    rc = _change_binds(a, s["binds"])
    if rc:
        return rc
    try:
        settings.set_key("binds", s["binds"])
    except settings.SettingsError as e:
        print(f"▲ {e}", file=sys.stderr)
        return 1
    r = compositor.apply_all(s)
    print(r.line())
    return 0 if r.ok else 1


def main(argv: List[str], doc: str = "") -> int:
    if not argv or argv[0] in ("-h", "--help"):
        print((doc or __doc__).strip())
        return 0
    cmd = argv[0]
    if cmd in ("--apply-wayfire", "--apply"):
        r = compositor.apply_wayfire() if cmd == "--apply-wayfire" else compositor.apply_all()
        print(r.line())
        return 0 if r.ok else 1
    if cmd in BIND_OPTS:
        return cli_binds(argv)
    if cmd == "--get" and len(argv) > 1:
        v = settings.get(argv[1], "")
        print(json.dumps(v, ensure_ascii=False) if isinstance(v, (dict, list)) else v)
        return 0
    print(f"unknown option {cmd} — see --help", file=sys.stderr)
    return 2
