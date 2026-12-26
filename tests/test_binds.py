import os
import re
import pytest

from conftest import REPO

from shdntw import binds


@pytest.mark.parametrize("raw, want", [
    ("mod+shift+q", "Mod+Shift+Q"),
    ("shift + mod + Return", "Mod+Shift+Return"),
    ("ctrl+alt+bracketleft", "Ctrl+Alt+BracketLeft"),
    ("super+space", "Super+Space"),
    ("Mod+Mod+x", "Mod+X"),
    ("hyperduper+x", ""),
    ("", ""),
])
def test_norm_key(raw, want):
    assert binds.norm_key(raw) == want


def test_valid_key_refuses_odd_characters():
    assert binds.valid_key("Mod+T")
    assert not binds.valid_key("Mod+é")
    assert not binds.valid_key("Mod+Nope+T")
    assert not binds.valid_key("")


def test_bind_line_command_and_action():
    assert binds.bind_line({"key": "mod+t", "command": "kitty"}) == '    Mod+T { spawn "sh" "-c" "kitty"; }'
    line = binds.bind_line({"key": "Mod+1", "type": "action", "action": "focus-workspace", "arg": "3",
                            "title": "Third", "locked": True})
    assert line == '    Mod+1 hotkey-overlay-title="Third" allow-when-locked=true { focus-workspace 3; }'


@pytest.mark.parametrize("b", [
    {"key": "Mod+T"},                                                     # no command
    {"key": "nonsense+T", "command": "kitty"},                            # bad modifier
    {"key": "Mod+T", "type": "action", "action": "no-such-action"},
    {"key": "Mod+T", "type": "action", "action": "focus-workspace", "arg": "three"},
])
def test_bind_line_incomplete(b):
    assert binds.bind_line(b) is None


def test_kdl_strings_are_escaped():
    assert binds.kdl_str('say "hi"\\') == '"say \\"hi\\"\\\\"'


@pytest.mark.parametrize("niri_key, wf", [
    ("Mod+Shift+Z", "<super> <shift> KEY_Z"),
    ("Mod+Return", "<super> KEY_ENTER"),
    ("Ctrl+Alt+Delete", "<ctrl> <alt> KEY_DELETE"),
    ("Mod+Comma", "<super> KEY_COMMA"),
])
def test_wayfire_keys_round_trip(niri_key, wf):
    assert binds.wf_key(niri_key) == wf
    assert binds.niri_key_of_wf(wf) == binds.key_id(niri_key)


def test_wayfire_key_refuses_what_wayfire_cannot_write():
    assert binds.wf_key("Hyper+X") == ""
    assert binds.niri_key_of_wf("<hyper> KEY_X") == ""
    assert binds.niri_key_of_wf("BTN_LEFT") == ""


def test_wayfire_command_of_bind():
    assert binds.wf_command_of_bind({"type": "action", "action": "focus-workspace", "arg": "2"}) == \
        "niri msg action focus-workspace 2"
    assert binds.wf_command_of_bind({"command": "  kitty  "}) == "kitty"
    assert binds.wf_command_of_bind({"type": "action", "action": "rm-rf"}) == ""


def test_template_binds_read_the_shipped_config():
    keys = {b["key"] for b in binds.template_binds()}
    assert "Mod+Return" in keys or "Mod+T" in keys
    assert all(binds.valid_key(k) for k in keys)


@pytest.mark.parametrize("typed,canonical,wayfire", [
    ("Mod+Tab", "Mod+Tab", "<super> KEY_TAB"),
    ("Mod+ISO_Left_Tab", "Mod+Shift+Tab", "<super> <shift> KEY_TAB"),   # GTK's name for Shift+Tab
    ("Super+`", "Super+Grave", "<super> KEY_GRAVE"),
    ("Super+~", "Super+Shift+Grave", "<super> <shift> KEY_GRAVE"),
    ("Mod+asciitilde", "Mod+Shift+Grave", "<super> <shift> KEY_GRAVE"),
    ("Mod+Shift+asciitilde", "Mod+Shift+Grave", "<super> <shift> KEY_GRAVE"),
    ("Mod+quoteleft", "Mod+Grave", "<super> KEY_GRAVE"),
    ("Mod+dead_grave", "Mod+Grave", "<super> KEY_GRAVE"),
    ("Mod+?", "Mod+Shift+Slash", "<super> <shift> KEY_SLASH"),
    ("Mod+Shift+exclam", "Mod+Shift+1", "<super> <shift> KEY_1"),
    ("Mod++", "Mod+Shift+Equal", "<super> <shift> KEY_EQUAL"),
    ("Super + =", "Super+Equal", "<super> KEY_EQUAL"),
    ("Mod+Page_Up", "Mod+Page_Up", "<super> KEY_PAGEUP"),
])
def test_every_spelling_of_a_key_binds_the_physical_key(typed, canonical, wayfire):
    assert binds.valid_key(typed)
    assert binds.norm_key(typed) == canonical
    assert binds.wf_key(typed) == wayfire


def test_a_custom_super_tab_or_grave_replaces_the_wayfire_built_in():
    from shdntw import compositor, settings
    s = settings.deep_merge(settings.DEFAULTS, {"binds": {"custom": [
        {"key": "Super+Tab", "type": "command", "command": "kitty"},
        {"key": "Mod+`", "type": "command", "command": "foot"}]}})
    text = compositor.render_wayfire(s)
    assert "binding_mine0 = <super> KEY_TAB" in text and "binding_mine1 = <super> KEY_GRAVE" in text
    active = [ln for ln in text.splitlines() if not ln.lstrip().startswith("#")]
    assert sum(ln.endswith("= <super> KEY_TAB") for ln in active) == 1
    assert sum(ln.endswith("= <super> KEY_GRAVE") for ln in active) == 1


def test_super_and_mod_are_the_same_key():
    assert binds.key_id("Super+Tab") == binds.key_id("Mod+Tab") == "mod+tab"
    assert binds.key_id("Super+Mod+Shift+Q") == "mod+shift+q"


def test_plugin_hotkeys_follow_turned_off_moved_and_taken_keys():
    from shdntw import compositor, settings
    s = settings.deep_merge(settings.DEFAULTS, {"appearance": {"hot_corner": True}, "binds": {
        "custom": [{"key": "Mod+O", "type": "command", "command": "x"}],
        "disabled": ["Alt+Tab", "Mod+Tab"], "remap": {"Mod+Alt+S": "Mod+Ctrl+S"}}})
    lines = compositor.render_wayfire(s).splitlines()
    assert any(ln.startswith("toggle = hotspot top-left 10x10 400") for ln in lines)     # expo keeps its corner
    assert any(ln.startswith("activate = <super> KEY_J") and "TAB" not in ln.split("#")[0] for ln in lines)  # Alt+Tab off, Mod+J stays
    assert any(ln.startswith("toggle_all = <super> <ctrl> KEY_S") for ln in lines)       # moved


def test_switching_windows_never_needs_tab():
    """A dead Tab key must not strand you: every way to reach another window has a binding without Tab."""
    from shdntw import compositor, settings
    text = compositor.render_wayfire(settings.DEFAULTS)
    sect = {}
    cur = None
    for ln in text.splitlines():
        if ln.startswith("["):
            cur = ln.strip("[]")
        elif "=" in ln and cur:
            k, v = ln.split("=", 1)
            sect[(cur, k.strip())] = v.strip()
    for key in (("fast-switcher", "activate"), ("fast-switcher", "activate_backward"), ("scale", "toggle")):
        alts = [a.strip() for a in sect[key].split("|")]
        assert any(a and "KEY_TAB" not in a for a in alts), (key, sect[key])
    with open(os.path.join(REPO, "niri", "config.kdl")) as f:
        niri = f.read()
    assert "Mod+Tab repeat=false { toggle-overview; }" in niri and "focus-window-down-or-column-right" not in niri.split("Mod+Tab")[1].split("\n")[0]
    assert re.search(r"Mod\+J\s+\{ focus-window", niri)


@pytest.mark.parametrize("k,want", [("Mod+WheelScrollDown", ""), ("Mod", ""), ("Mod+F12", "<super> KEY_F12"),
                                    ("Mod+\t", "<super> KEY_TAB"), ("Ctrl+Shift", ""), ("Mod+F25", "")])
def test_wf_key_only_writes_keys_wayfire_knows(k, want):
    assert binds.wf_key(k) == want


def test_a_bare_modifier_is_not_a_hotkey():
    assert not binds.valid_key("Mod") and not binds.valid_key("Ctrl+Shift")
    assert binds.valid_key("Mod+\t") and binds.norm_key("Mod+\t") == "Mod+Tab"
