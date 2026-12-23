import pytest

from conftest import load_script

wf = load_script("bin/shadow-wfmsg")

OUT = {"id": 1, "name": "eDP-1", "geometry": {"x": 0, "y": 0, "width": 1000, "height": 800},
       "workspace": {"x": 1, "y": 0, "grid_width": 3, "grid_height": 3}}


def view(x, y, w=200, h=100, **kw):
    return dict({"id": 7, "output-id": 1, "geometry": {"x": x, "y": y, "width": w, "height": h}}, **kw)


def test_split_msg_args_only_leading_json_flags():
    assert wf.split_msg_args(["-j", "windows"]) == (True, ["windows"])
    assert wf.split_msg_args(["action", "spawn", "--", "grep", "-j"]) == (False, ["action", "spawn", "--", "grep", "-j"])


def test_workspace_ids_and_grid_positions():
    assert wf.ws_id(OUT, 5) == 1005
    assert wf.xy(OUT, 1) == (0, 0) and wf.xy(OUT, 5) == (1, 1) and wf.xy(OUT, 9) == (2, 2)


def test_view_workspace_follows_the_current_one():
    # geometry is relative to the current workspace (x=1, y=0): a view at x=1500 is one to the right
    assert wf.view_ws(view(100, 100), [OUT])[1] == 2
    assert wf.view_ws(view(1500, 100), [OUT])[1] == 3
    assert wf.view_ws(view(100, 900), [OUT])[1] == 5
    assert wf.view_ws(view(100, 100, minimized=True), [OUT])[1] == 10      # the 箱 shelf, after the grid
    assert wf.view_ws(dict(view(0, 0), **{"output-id": 9}), [OUT]) == (None, None)


def test_resolve_workspace_references():
    wss = [{"name": "web", "output": "eDP-1", "idx": 4}]
    assert wf.resolve_ws("3", [OUT], 1, wss) == (OUT, 3)
    assert wf.resolve_ws("99", [OUT], 1, wss) == (OUT, 9)               # clamped to the grid
    assert wf.resolve_ws("1007", [OUT], 1, wss) == (OUT, 7)             # one of our own workspace ids
    assert wf.resolve_ws("web", [OUT], 1, wss) == (OUT, 4)
    with pytest.raises(wf.WfError):
        wf.resolve_ws("nope", [OUT], 1, wss)


def test_opt_takes_values_and_flags_out():
    args = ["--id", "5", "--focus=false", "--x"]
    assert wf.opt(args, "--id") == "5"
    assert wf.opt(args, "--focus") == "false"
    assert wf.opt(args, "--x", flag=True) is True
    assert args == []


def test_niri_window_shape():
    w = wf.niri_window(dict(view(10, 20), **{"title": "T", "app-id": "kitty", "pid": 4}), [OUT], 7)
    assert w["id"] == 7 and w["app_id"] == "kitty" and w["is_focused"] and w["workspace_id"] == 1002
    assert w["layout"]["window_size"] == [200, 100]


def test_bad_arguments_end_as_an_error_message(capsys, monkeypatch):
    monkeypatch.setattr(wf, "call", lambda *a, **k: [])
    rc = wf.main(["msg", "action", "focus-workspace"])
    assert rc == 1
    assert "Error" in capsys.readouterr().err
