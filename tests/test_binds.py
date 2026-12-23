import pytest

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
    assert not binds.valid_key("Mod+{")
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
