from conftest import load_script

hy = load_script("bin/shadow-hybrid")


def test_never_touches_games_dialogs_and_discord():
    for app in ("steam_app_570", "gamescope", "foo.exe", "xdg-desktop-portal-gtk", "discord", "dev.vencord.Vesktop"):
        assert hy.never({"app_id": app}), app
    assert hy.never({"app_id": "firefox", "title": "Picture-in-Picture"})
    assert not hy.never({"app_id": "firefox", "title": "Mozilla Firefox"})


def test_user_never_list_from_settings():
    from shdntw import settings
    settings.set_key("hybrid_never", ["^krita$", "(bad regex"])
    assert hy.never({"app_id": "krita"})
    assert not hy.never({"app_id": "gimp"})


def test_terminals():
    assert hy.is_term({"app_id": "kitty"}) and hy.is_term({"app_id": "foot"})
    assert not hy.is_term({"app_id": "firefox"})


def test_fill_templates():
    assert hy.fill(["yazi", "{dir}"], {"dir": "/tmp"}) == ["yazi", "/tmp"]
    assert hy.fill(["w3m", "{url|dir}"], {"dir": "/srv"}) == ["w3m", "/srv"]       # first value that is set


def test_fit_width_counts_wide_characters_twice():
    assert hy.fit_width("abc", 5) == "abc  "
    assert hy.fit_width("箱箱箱", 5) == "箱箱 "
    assert len(hy.fit_width("x" * 20, 6)) == 6


def test_faces_from_the_user_file_come_first(tmp_path):
    import json
    import os
    os.makedirs(hy.CFG, exist_ok=True)
    with open(os.path.join(hy.CFG, "faces.json"), "w") as f:
        json.dump([{"name": "notes", "gui": [["gedit"]], "tui": [["nvim"]], "tui_bins": ["nvim"]}], f)
    faces = hy.load_faces()
    assert faces[0]["name"] == "notes" and faces[0]["close_gui"] is False
    assert any(f["name"] == "files" for f in faces)


def test_face_launch_explains_a_missing_side(monkeypatch):
    face = {"name": "x", "gui": [["no-such-gui"]], "tui": [["no-such-tui"]], "gui_ids": "^x$"}
    assert hy._face_launch(face, "gui", {}).startswith("⇄ NO GUI FACE INSTALLED|")
    assert hy._face_launch(face, "tui", {}).startswith("⇄ NO TUI FACE INSTALLED|")
