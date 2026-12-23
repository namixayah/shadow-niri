"""The UI mode, kept in settings.json and shown by the bar's 端 / 窓 button.

    "ui":          "gui" | "tui"              what the hotkeys open: windows, or shadow-tui / yazi in a terminal
    "hybrid_mode": "gui" | "hybrid" | "tui"   how the session places TUI and GUI windows (shadow-hybrid)

Every writer goes through set_ui / set_hybrid_mode, which also refreshes the bar's button.
"""
import subprocess

from . import settings

UI_MODES = ("gui", "tui")
HYBRID_MODES = ("gui", "hybrid", "tui")
BAR_SIGNAL = "-RTMIN+10"           # waybar's custom/mode module listens for SIGRTMIN+10


def ui() -> str:
    return "tui" if settings.get("ui") == "tui" else "gui"


def hybrid_mode() -> str:
    m = settings.get("hybrid_mode", "hybrid")
    return m if m in HYBRID_MODES else "hybrid"


def refresh_bar() -> None:
    try:
        subprocess.run(["pkill", BAR_SIGNAL, "-x", "waybar"], stdout=subprocess.DEVNULL,
                       stderr=subprocess.DEVNULL, timeout=5)
    except (OSError, subprocess.SubprocessError):
        pass


def set_ui(mode: str) -> None:
    """Raises ValueError for an unknown mode, settings.SettingsError when the file can't be written."""
    if mode not in UI_MODES:
        raise ValueError(f"ui mode: gui or tui — not {mode}")
    settings.set_key("ui", mode)
    refresh_bar()


def set_hybrid_mode(mode: str) -> None:
    if mode not in HYBRID_MODES:
        raise ValueError(f"mode: {', '.join(HYBRID_MODES)} — not {mode}")
    settings.set_key("hybrid_mode", mode)
    refresh_bar()
