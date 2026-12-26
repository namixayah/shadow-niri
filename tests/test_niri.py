"""shdntw.niri, the one `niri msg` client, against a stand-in `niri` on PATH."""
import os
import stat

import pytest

from shdntw import niri

FAKE = """#!/bin/sh
case "$*" in
  "msg --json event-stream") echo '{"WorkspacesChanged":{}}'; echo 'not json'; echo '{"WindowClosed":{"id":1}}';;
  "msg --json windows") echo '[{"id":1,"app_id":"foot"}]';;
  "msg --json focused-window") echo 'null';;
  "msg action spawn -- foot") ;;
  *) echo "unknown: $*" >&2; exit 1;;
esac
"""


@pytest.fixture
def fake_niri(tmp_path, monkeypatch):
    b = tmp_path / "bin"
    b.mkdir()
    (b / "niri").write_text(FAKE)
    (b / "niri").chmod(stat.S_IRWXU)
    monkeypatch.setenv("PATH", f"{b}:{os.environ['PATH']}")
    monkeypatch.setenv("NIRI_SOCKET", str(tmp_path / "sock"))


def test_queries(fake_niri):
    assert niri.windows() == [{"id": 1, "app_id": "foot"}]
    assert niri.focused_window() is None
    assert niri.try_msg("outputs") is None


def test_event_stream_skips_junk(fake_niri):
    assert list(niri.event_stream()) == [{"WorkspacesChanged": {}}, {"WindowClosed": {"id": 1}}]


def test_spawn(fake_niri, monkeypatch):
    assert niri.spawn(["foot"]) is True
    assert niri.spawn(["nothing"]) is False
    monkeypatch.delenv("NIRI_SOCKET")
    assert niri.spawn(["foot"]) is False          # no compositor: the caller starts it itself


def test_event_stream_without_niri(monkeypatch, tmp_path):
    monkeypatch.setenv("PATH", str(tmp_path))
    with pytest.raises(niri.NiriError):
        next(niri.event_stream())
