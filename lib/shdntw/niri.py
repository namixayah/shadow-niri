"""The `niri msg` client every program uses.

Under the Wayfire session `niri` on PATH is shadow-wfmsg, which answers the same requests through
Wayfire's IPC; under the niri fallback session it is niri itself. Either way:

    msg("windows")                 parsed JSON (raises NiriError on any failure)
    action("focus-workspace", 2)   run an action; returns its output text
    try_msg(...) / try_action(...) the same, but None on failure (for best-effort callers)
"""
import json
import os
import shutil
import subprocess
from typing import Any, Optional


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
