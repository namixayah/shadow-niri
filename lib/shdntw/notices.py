"""Desktop notices (notify-send) for every shdntw tool: one place that knows the app name, how to replace a
notice instead of stacking them, and that a missing or hung notification daemon must never stop a tool."""
import shutil
import subprocess
import sys
from typing import Optional, Sequence

APP = "shdntw//sakura"


def notify(title: str, body: str = "", *, app: str = APP, icon: Optional[str] = None, urgent: bool = False,
           replace_tag: Optional[str] = None, timeout_ms: Optional[int] = None, wait: bool = False) -> bool:
    """Show a notice. replace_tag: a later notice with the same tag replaces this one. wait=False returns at
    once (screenshots, background tools); wait=True waits at most 5 s. Without notify-send, or when it
    fails, the notice goes to stderr. Returns whether notify-send accepted it."""
    cmd = notice_argv(title, body, app=app, icon=icon, urgent=urgent, replace_tag=replace_tag,
                      timeout_ms=timeout_ms)
    if cmd is None:
        print(f"{title}  {body}".rstrip(), file=sys.stderr)
        return False
    try:
        if wait:
            return subprocess.run(cmd, timeout=5, stdout=subprocess.DEVNULL,
                                  stderr=subprocess.DEVNULL).returncode == 0
        subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return True
    except (OSError, subprocess.SubprocessError):
        print(f"{title}  {body}".rstrip(), file=sys.stderr)
        return False


def notice_argv(title: str, body: str = "", *, app: str = APP, icon: Optional[str] = None,
                urgent: bool = False, replace_tag: Optional[str] = None,
                timeout_ms: Optional[int] = None) -> Optional[Sequence[str]]:
    """The notify-send command for a notice, or None when notify-send isn't installed."""
    if not shutil.which("notify-send"):
        return None
    cmd = ["notify-send", "-a", app]
    if icon:
        cmd += ["-i", icon]
    if urgent:
        cmd += ["-u", "critical"]
    if replace_tag:
        cmd += ["-h", f"string:x-canonical-private-synchronous:{replace_tag}"]
    if timeout_ms is not None:
        cmd += ["-t", str(int(timeout_ms))]
    return cmd + [title, body]
