from shdntw import desktop


def test_exec_argv_drops_field_codes():
    assert desktop.exec_argv('firefox %U') == ["firefox"]
    assert desktop.exec_argv('sh -c "echo 100%%" %f') == ["sh", "-c", "echo 100%"]


def test_read_and_apps(tmp_path, monkeypatch):
    apps = tmp_path / "data" / "applications"
    apps.mkdir(parents=True)
    (apps / "good.desktop").write_text("[Desktop Entry]\nType=Application\nName=Good\nExec=true %U\n"
                                       "Terminal=true\nCategories=Utility;\n")
    (apps / "hidden.desktop").write_text("[Desktop Entry]\nType=Application\nName=Hidden\nExec=true\nNoDisplay=true\n")
    (apps / "missing.desktop").write_text("[Desktop Entry]\nType=Application\nName=Gone\nExec=true\n"
                                          "TryExec=/nonexistent/program\n")
    monkeypatch.setenv("XDG_DATA_DIRS", str(tmp_path / "nowhere"))
    got = {a.id: a for a in desktop.apps()}
    assert set(got) == {"good.desktop"}
    a = got["good.desktop"]
    assert a.name == "Good" and a.terminal and a.launch_id == "good"
