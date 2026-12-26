import pytest

from shdntw import screens


@pytest.mark.parametrize("name, px, mm_w, mm_h, want", [
    ("eDP-1", 2560, 301, 188, 1.5),      # Dell 14 Plus panel
    ("DP-1", 3840, 597, 336, 1.5),       # 27" 4K monitor
    ("HDMI-A-1", 1920, 527, 296, 1.0),   # 24" 1080p
    ("HDMI-A-1", 1920, 160, 90, 1.0),    # EDID nonsense
    ("DP-2", 0, 0, 0, 1.0),              # no size at all
])
def test_auto_scale(name, px, mm_w, mm_h, want):
    assert screens.auto_scale(name, px, mm_w, mm_h) == want


def test_auto_scale_keeps_1024_logical_pixels():
    s = screens.auto_scale("eDP-1", 1366, 180, 101)
    assert 1366 / s >= 1024


@pytest.mark.parametrize("raw, want", [
    ("2560x1600@60.001", (2560, 1600, 60.001)),
    ("1920×1080", (1920, 1080, None)),
    ("auto", None),
    (None, None),
])
def test_parse_mode(raw, want):
    assert screens.parse_mode(raw) == want


def test_configured_cleans_bad_values():
    got = screens.configured({"outputs": {
        "eDP-1": {"scale": "1.25", "transform": "90", "primary": True},
        "DP-1": {"scale": -3, "transform": "sideways", "off": 1},
        "junk": "not a dict",
    }})
    assert set(got) == {"eDP-1", "DP-1"}
    assert got["eDP-1"].scale == 1.25 and got["eDP-1"].turned and got["eDP-1"].primary
    assert got["DP-1"].scale is None and got["DP-1"].transform == "normal" and got["DP-1"].off


RANDR = """[{"name": "eDP-1", "physical_size": {"width": 301, "height": 188},
  "modes": [{"width": 2560, "height": 1600, "refresh": 60.0, "preferred": true, "current": true}]},
 {"name": "DP-1", "physical_size": {"width": 597, "height": 336},
  "modes": [{"width": 3840, "height": 2160, "refresh": 60.0, "preferred": true, "current": false},
            {"width": 1920, "height": 1080, "refresh": 60.0, "current": true}]}]"""


@pytest.fixture
def two_screens(tmp_path, monkeypatch):
    b = tmp_path / "bin"
    b.mkdir()
    (b / "wlr-randr").write_text(f"#!/bin/sh\ncat <<'J'\n{RANDR}\nJ\n")
    (b / "wlr-randr").chmod(0o755)
    monkeypatch.setenv("PATH", f"{b}:/usr/bin:/bin")
    monkeypatch.setenv("SHDNTW_WAYFIRE", "1")


def test_each_screen_keeps_its_own_scale_in_wayfire_ini(two_screens):
    """Every reload of wayfire.ini used to put both screens back to scale 1: they get [output:…] sections."""
    from shdntw import compositor, settings
    s = settings.deep_merge(settings.DEFAULTS, {"outputs": {"HDMI-A-1": {"scale": 1.25}}})
    text = compositor.render_wayfire(s)
    sect = text.split("# ---- screens", 1)[1]
    # the 4K monitor running at 1080p for now is still scaled for its own (preferred) panel
    assert "[output:eDP-1]\nmode = auto\nscale = 1.5" in sect
    assert "[output:DP-1]\nmode = auto\nscale = 1.5" in sect
    assert "[output:HDMI-A-1]\nmode = auto\nscale = 1.25" in sect          # saved, plugged in later


def test_saved_mode_and_off(two_screens):
    p = screens.plan(None, screens.from_dict("DP-1", {"mode": "1920x1080@59.94", "scale": 1}))
    assert screens.wayfire_sections([p]) == "[output:DP-1]\nmode = 1920x1080@59940\nscale = 1\ntransform = normal"
    off = screens.plan(None, screens.from_dict("DP-2", {"off": True}))
    assert screens.wayfire_sections([off]) == "[output:DP-2]\nmode = off"


def test_unknown_screen_without_saved_scale_gets_no_scale_line():
    p = screens.plan(None, screens.ScreenCfg("DP-3"))
    assert "scale" not in screens.wayfire_sections([p])
