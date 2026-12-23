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
