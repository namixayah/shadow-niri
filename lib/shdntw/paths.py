"""XDG folders, resolved one way everywhere: an unset *or empty* variable means the default."""
import os
import shutil
from typing import Optional

HOME = os.path.expanduser("~")
APP = "shadow-niri"            # the folder name under each XDG base (kept for existing installs)


def _xdg(var: str, default: str) -> str:
    return os.environ.get(var) or os.path.join(HOME, default)


def config_home() -> str:
    return _xdg("XDG_CONFIG_HOME", ".config")


def data_home() -> str:
    return _xdg("XDG_DATA_HOME", os.path.join(".local", "share"))


def state_home() -> str:
    return _xdg("XDG_STATE_HOME", os.path.join(".local", "state"))


def cache_home() -> str:
    return _xdg("XDG_CACHE_HOME", ".cache")


def runtime_dir() -> str:
    return os.environ.get("XDG_RUNTIME_DIR") or f"/run/user/{os.getuid()}"


def config_dir() -> str:
    """~/.config/shadow-niri"""
    return os.path.join(config_home(), APP)


def state_dir() -> str:
    """~/.local/state/shadow-niri: logs and small state files"""
    return os.path.join(state_home(), APP)


def cache_dir() -> str:
    return os.path.join(cache_home(), APP)


def data_dir() -> str:
    return os.path.join(data_home(), APP)


def settings_file() -> str:
    return os.path.join(config_dir(), "settings.json")


def repo_dir() -> str:
    """The checkout this package lives in (lib/shdntw → the repo)."""
    return os.path.dirname(os.path.dirname(os.path.dirname(os.path.realpath(__file__))))


def bin_dir() -> str:
    return os.path.join(repo_dir(), "bin")


def tool(name: str) -> str:
    """Path of a program in bin/, or the bare name (for PATH to find) when it isn't there: always
    something to run. Use find_tool() to ask whether it exists at all."""
    p = os.path.join(bin_dir(), name)
    return p if os.path.exists(p) else name


def find_tool(name: str) -> Optional[str]:
    """Path of a program that can run: this repo's bin/ copy first, then PATH; None when neither has it."""
    p = os.path.join(bin_dir(), name)
    return p if os.access(p, os.X_OK) else shutil.which(name)
