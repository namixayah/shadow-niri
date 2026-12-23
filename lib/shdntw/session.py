"""Which desktop session this is, decided one way for every program.

The Wayfire session script exports SHDNTW_WAYFIRE=1 (and a placeholder NIRI_SOCKET, so tools that only ask
"can I use `niri msg`?" keep working: shadow-wfmsg answers it). The niri fallback session has a real
NIRI_SOCKET and no SHDNTW_WAYFIRE.
"""
import os

WAYFIRE, NIRI, NONE = "wayfire", "niri", "none"


def kind() -> str:
    if os.environ.get("SHDNTW_WAYFIRE") == "1":
        return WAYFIRE
    if os.environ.get("NIRI_SOCKET"):
        return NIRI
    return NONE


def in_wayfire() -> bool:
    return kind() == WAYFIRE


def in_niri() -> bool:
    return kind() == NIRI


def in_desktop() -> bool:
    """Inside a shdntw//sakura session (either compositor)."""
    return kind() != NONE


def graphical() -> bool:
    return bool(os.environ.get("WAYLAND_DISPLAY") or os.environ.get("DISPLAY"))
