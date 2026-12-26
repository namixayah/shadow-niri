"""The `niri msg` client every program uses.

Under the Wayfire session `niri` on PATH is shadow-wfmsg, which answers the same requests through
Wayfire's IPC; under the niri fallback session it is niri itself. Either way:

    msg("windows")                 parsed JSON (raises NiriError on any failure)
    action("focus-workspace", 2)   run an action; returns its output text
    try_msg(...) / try_action(...) the same, but None on failure (for best-effort callers)
    windows() / workspaces() / focused_window()   the common queries ([] / None when there are none)
    spawn(argv)                    start a program through the compositor
    event_stream()                 parsed events, one at a time
"""
import json
import os
import shutil
import subprocess
from typing import Any, Iterator, List, Optional


class NiriError(Exception):
    """niri (or shadow-wfmsg standing in for it) is missing, didn't answer, or refused the request."""


def available() -> bool:
    """A compositor that answers `niri msg` is running in this session."""
    return bool(shutil.which("niri")) and bool(os.environ.get("NIRI_SOCKET"))


def _run(args: "tuple[Any, ...]", js: bool, timeout: float) -> str:
    if not shutil.which("niri"):
        raise NiriError("niri isn't installed")
    cmd = ["niri", "msg"] + (["--json"] if js else []) + [str(a) for a in args]
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired as e:
        raise NiriError("niri didn't answer") from e
    except OSError as e:
        raise NiriError(f"can't run niri: {e}") from e
    if r.returncode:
        raise NiriError((r.stderr or r.stdout).strip() or f"niri msg {' '.join(map(str, args))} failed")
    return r.stdout


def msg(*args: Any, timeout: float = 5) -> Any:
    """`niri msg --json ARGS`, parsed."""
    out = _run(args, True, timeout)
    try:
        return json.loads(out)
    except ValueError as e:
        raise NiriError("niri answered something unexpected: " + out[:120]) from e


def action(*args: Any, timeout: float = 5) -> str:
    """`niri msg action ARGS`; its output text."""
    return _run(("action",) + args, False, timeout)


def try_msg(*args: Any, timeout: float = 5) -> Optional[Any]:
    try:
        return msg(*args, timeout=timeout)
    except NiriError:
        return None


def try_action(*args: Any, timeout: float = 5) -> Optional[str]:
    try:
        return action(*args, timeout=timeout)
    except NiriError:
        return None


def windows() -> list:
    """Every window the compositor knows (niri's JSON shape; shadow-wfmsg gives the same under Wayfire)."""
    return msg("windows") or []


def workspaces() -> list:
    return msg("workspaces") or []


def focused_window() -> Optional[dict]:
    return msg("focused-window")


def spawn(argv: List[str]) -> bool:
    """Start a program through the compositor, so it gets the session's environment (not the caller's).
    False when no compositor answers (the caller starts it itself then)."""
    if not available():
        return False
    return try_action("spawn", "--", *argv) is not None


def event_stream() -> Iterator[dict]:
    """The compositor's events, parsed, until the stream ends (niri msg --json event-stream).
    Raises NiriError when it can't be started."""
    if not shutil.which("niri"):
        raise NiriError("niri isn't on PATH")
    try:
        p = subprocess.Popen(["niri", "msg", "--json", "event-stream"], stdout=subprocess.PIPE, text=True)
    except OSError as e:
        raise NiriError(f"event stream: {e}") from e
    try:
        for line in p.stdout:
            try:
                yield json.loads(line)
            except ValueError:
                continue
    finally:
        p.stdout.close()
        p.wait()
