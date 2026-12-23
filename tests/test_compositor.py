from shdntw import compositor, settings


SAMPLE = {
    "appearance": {"accent": "#ff2e88", "gaps": 12},
    "keyboard": {"layout": "us,jp"},
    "outputs": {"eDP-1": {"scale": 1.5, "transform": "90"}, "DP-1": {"off": True}},
    "binds": {"custom": [{"key": "Mod+Y", "command": "kitty yazi", "title": "Files"}],
              "disabled": ["mod+q"]},
}


def full(s):
    return settings.deep_merge(settings.DEFAULTS, s)


def test_clamp_and_value_checks():
    assert compositor.clamp_num("12", 0, 50) == 12
    assert compositor.clamp_num("900", 0, 50) == 50
    assert compositor.clamp_num("x", 3, 50) == 3
    assert compositor.clamp_num("1.25", 1, 3, float) == 1.25
    assert compositor.valid_color("#FF2E88") == "#FF2E88"
    assert compositor.valid_color("red; }") == settings.DEFAULTS["appearance"]["accent"]
    assert compositor.xkb_value("ctrl:nocaps,grp:alt_shift_toggle") == "ctrl:nocaps,grp:alt_shift_toggle"
    assert compositor.xkb_value("us\nevil=1", "us") == "us"


def test_render_niri_has_outputs_binds_and_keyboard():
    text = compositor.render_niri(full(SAMPLE), (25, 8))
    assert 'output "eDP-1"' in text and "scale 1.5" in text and 'transform "90"' in text
    assert 'output "DP-1"' in text and "off" in text
    assert 'Mod+Y hotkey-overlay-title="Files" { spawn "sh" "-c" "kitty yazi"; }' in text
    assert 'layout "us,jp"' in text
    assert compositor.RENDER_MARK in text


def test_render_wayfire_has_binds_and_keyboard():
    # screens are set through wlr-randr (shadow-wfmsg x-apply-outputs), not in wayfire.ini
    text = compositor.render_wayfire(full(SAMPLE))
    assert "binding_mine0 = <super> KEY_Y" in text and "command_mine0 = kitty yazi" in text
    assert "xkb_layout = us,jp" in text
    assert compositor.WF_MARK in text


def test_render_refuses_values_that_would_add_config_lines():
    bad = full({"appearance": {"accent": "#fff\n[core]\nplugins = evil"}, "keyboard": {"layout": "us\nevil=1"},
                "binds": {"custom": [{"key": "Mod+Y", "command": "kitty\n[core]\nplugins = evil"}]}})
    for text in (compositor.render_wayfire(bad), compositor.render_niri(bad, (25, 8))):
        extra = [ln for ln in text.splitlines() if ln.strip().startswith(("plugins = evil", "evil=1", "[core]\\"))]
        assert not extra, extra
        assert text.count("[core]\n") <= 1


def test_kdl_strings_never_span_lines():
    text = compositor.render_niri(full({"binds": {"custom": [{"key": "Mod+Y", "command": "a\nb"}]}}), (25, 8))
    assert 'spawn "sh" "-c" "a\\nb"' in text


def test_apply_wayfire_writes_the_file_and_reports(monkeypatch):
    settings.update(lambda d: d.update(SAMPLE))
    r = compositor.apply_wayfire()
    assert r.ok, r.message
    with open(compositor.wayfire_out()) as f:
        text = f.read()
    assert compositor.WF_MARK in text and "command_mine0 = kitty yazi" in text
