"""Paper: the palette, painting the prism-written styles, and shadow-theme writing the user's files."""
import json
import os
import re
import subprocess
import sys

import pytest

from conftest import REPO
from shdntw import compositor, settings, theme

THEME = os.path.join(REPO, "bin", "shadow-theme")


def set_settings(xdg, data):
    d = xdg / "config" / "shadow-niri"
    d.mkdir(parents=True, exist_ok=True)
    (d / "settings.json").write_text(json.dumps(data))


def test_mode_defaults_to_paper_and_rejects_junk(xdg):
    assert theme.mode() == "paper"
    set_settings(xdg, {"appearance": {"theme": "night"}})
    assert theme.mode() == "night"
    set_settings(xdg, {"appearance": {"theme": "neon"}})
    assert theme.mode() == "paper"


@pytest.mark.parametrize("mode,void,fg,seal", [("paper", "#F4F1EA", "#1A1A1A", "#C8371D"),
                                                ("night", "#121212", "#E9E4D8", "#D9472B")])
def test_paint_maps_prism_colours(mode, void, fg, seal):
    css = "a { background: #141414; color: #ecece8; border: 1px solid #E8491D33; } b { x: \\#E8491DFF }"
    out = theme.paint(css, mode)
    assert void in out and fg in out
    assert f"{seal}33" in out and f"\\{seal}FF" in out
    assert "#141414" not in out and "#E8491D" not in out


def test_paint_leaves_other_colours_and_longer_hex_alone():
    text = "#123456 #ECECE8DDEE url(#E8491D)x"
    out = theme.paint(text, "paper")
    assert out.startswith("#123456 #ECECE8DDEE ")        # not a theme colour / longer than RRGGBBAA


def test_paint_tokens_bare_hex_and_fonts():
    out = theme.paint('@strong@ {fmt.fg._E8491D} rgb(ecece8) rgba(e8491d1a) '
                      'font-family: "JetBrains Mono", "Noto Sans CJK JP", monospace;', "paper")
    assert out.startswith("#1A1A1A {fmt.fg._C8371D} rgb(1a1a1a) rgba(c8371d1a)")
    assert '"IBM Plex Sans"' in out and "JetBrains" not in out


def test_paint_is_idempotent_on_tokens_free_text():
    """Painting twice must not be needed anywhere: the paper colours are not all prism-free (ink #1A1A1A is
    also prism's sheet), so the second pass would change them. Guard the one place that could double-paint."""
    once = theme.paint("#1A1A1A", "paper")
    assert once == "#FBF9F4"


def test_seal_follows_theme_unless_custom(xdg):
    assert theme.seal("paper") == "#C8371D" and theme.seal("night") == "#D9472B"
    set_settings(xdg, {"appearance": {"accent": "#E8491D"}})      # the old prism default
    assert theme.seal("night") == "#D9472B"
    set_settings(xdg, {"appearance": {"accent": "#2f5e73"}})
    assert theme.seal("night") == "#2F5E73"


def test_wayfire_frame_is_ink_by_day_washi_at_night(xdg):
    t = compositor.render_wayfire(settings.load())
    assert "active_color = \\#1A1A1AFF" in t and "font = IBM Plex Sans 10" in t
    assert not re.search(r"@[a-z_]+@", t)
    set_settings(xdg, {"appearance": {"theme": "night"}})
    t = compositor.render_wayfire(settings.load())
    assert "active_color = \\#E9E4D8FF" in t and "font_color = \\#121212FF" in t


def test_wayfire_keeps_a_custom_accent(xdg):
    set_settings(xdg, {"appearance": {"accent": "#1A1A1A"}})      # a prism colour, picked on purpose
    t = compositor.render_wayfire(settings.load())
    assert "active_color = \\#1A1A1AFF" in t


def run_theme(xdg, *args):
    env = dict(os.environ, HOME=str(xdg / "home"), PATH="/usr/bin:/bin")
    (xdg / "home").mkdir(exist_ok=True)
    return subprocess.run([sys.executable, THEME, *args], env=env, capture_output=True, text=True, timeout=60)


def test_apply_writes_files_and_replaces_repo_links(xdg):
    cfg = xdg / "config"
    (cfg / "waybar").mkdir(parents=True)
    (cfg / "waybar" / "style.css").symlink_to(os.path.join(REPO, "waybar", "style.css"))
    r = run_theme(xdg, "apply")
    assert r.returncode == 0, r.stderr
    css = cfg / "waybar" / "style.css"
    assert not css.is_symlink()
    text = css.read_text()
    assert "@define-color paper  #F4F1EA;" in text
    assert "@void@" in open(os.path.join(REPO, "waybar", "style.css")).read()     # the template untouched
    kitty = (cfg / "kitty" / "kitty.conf").read_text()
    assert "background            #F4F1EA" in kitty and "color0  #1A1A1A" in kitty
    ini = (cfg / "gtk-4.0" / "settings.ini").read_text()
    assert "gtk-application-prefer-dark-theme=0" in ini and "gtk-icon-theme-name=Papirus" in ini
    assert run_theme(xdg, "check").returncode == 0
    icon = xdg / "data" / "icons" / "hicolor" / "scalable" / "apps" / "shadow-settings.svg"
    assert icon.is_file() and not icon.is_symlink()


def test_apply_night_switches_and_check_sees_stale(xdg):
    assert run_theme(xdg, "apply").returncode == 0
    r = run_theme(xdg, "apply", "night")
    assert r.returncode == 0, r.stderr
    assert json.loads((xdg / "config" / "shadow-niri" / "settings.json").read_text())["appearance"]["theme"] == "night"
    css = (xdg / "config" / "swaync" / "style.css").read_text()
    assert "@define-color paper #121212;" in css
    ini = (xdg / "config" / "gtk-3.0" / "settings.ini").read_text()
    assert "gtk-theme-name=adw-gtk3-dark" in ini and "gtk-application-prefer-dark-theme=1" in ini
    set_settings(xdg, {"appearance": {"theme": "paper"}})
    assert run_theme(xdg, "check").returncode == 1
    assert run_theme(xdg, "apply", "neon").returncode == 2


def test_paint_command_for_the_boot_screens(xdg):
    env = dict(os.environ, HOME=str(xdg))
    r = subprocess.run([sys.executable, THEME, "paint", "night"], input="fill=@signal@ #141414",
                       env=env, capture_output=True, text=True, timeout=30)
    assert r.stdout == "fill=#D9472B #121212"


def test_templates_have_no_unknown_tokens():
    known = set(theme.palette("paper"))
    for rel in ("waybar/style.css", "swaync/style.css", "kitty/kitty.conf", "boot/greetd/regreet.css",
                "boot/grub/background.svg", "art/login/login.svg", "boot/plymouth/pieces.sh",
                "wayfire/wayfire.ini"):
        with open(os.path.join(REPO, rel), encoding="utf-8") as f:
            text = f.read()
        tokens = set(re.findall(r"@([a-z_]+)@", text)) - {"role", "DISTRO", "SCALE"}
        assert tokens <= known, (rel, tokens - known)
