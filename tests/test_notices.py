from shdntw import notices, paths


def test_notice_argv(monkeypatch):
    monkeypatch.setattr(notices.shutil, "which", lambda n: "/usr/bin/" + n)
    argv = notices.notice_argv("T", "b", icon="discord", urgent=True, replace_tag="x", timeout_ms=2500)
    assert argv == ["notify-send", "-a", "shdntw//sakura", "-i", "discord", "-u", "critical",
                    "-h", "string:x-canonical-private-synchronous:x", "-t", "2500", "T", "b"]


def test_without_notify_send_the_notice_goes_to_stderr(monkeypatch, capsys):
    monkeypatch.setattr(notices.shutil, "which", lambda n: None)
    assert notices.notify("撮影 Screenshot failed", "no grim") is False
    assert "撮影 Screenshot failed  no grim" in capsys.readouterr().err


def test_a_hung_daemon_never_stops_a_tool(monkeypatch, capsys):
    monkeypatch.setattr(notices.shutil, "which", lambda n: "/usr/bin/" + n)

    def hang(*a, **k):
        raise notices.subprocess.TimeoutExpired("notify-send", 5)
    monkeypatch.setattr(notices.subprocess, "run", hang)
    assert notices.notify("T", wait=True) is False


def test_find_tool_is_none_when_missing_and_tool_always_runs(monkeypatch):
    monkeypatch.setattr(paths.shutil, "which", lambda n: None)
    assert paths.find_tool("no-such-program-xyz") is None
    assert paths.tool("no-such-program-xyz") == "no-such-program-xyz"
    assert paths.find_tool("shadow-hybrid").endswith("bin/shadow-hybrid")
