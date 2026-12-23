"""Per-program log files under ~/.local/state/shadow-niri. Logging never raises: a full disk or an
unwritable folder must not take a desktop tool down with it."""
import os
import time

from . import paths


def log_path(name: str) -> str:
    return os.path.join(paths.state_dir(), name if name.endswith(".log") else name + ".log")


def stamp() -> str:
    return time.strftime("%Y-%m-%d %H:%M:%S")


def log(name: str, *parts: object) -> None:
    """Append one time-stamped line to NAME.log."""
    try:
        os.makedirs(paths.state_dir(), exist_ok=True)
        with open(log_path(name), "a", encoding="utf-8") as f:
            f.write(stamp() + " " + " ".join(str(p) for p in parts) + "\n")
    except OSError:
        pass
