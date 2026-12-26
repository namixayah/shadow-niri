"""GTK start-up shared by the shdntw//sakura windows.

    preload_layer_shell(...)   load gtk4-layer-shell before libwayland (re-exec once), then keep the preload
                               away from everything this program starts
    CrashGuard("始 START", "shadow-apps").require_gtk()
                               import GTK 4 or log the reason and show a notification, instead of dying
                               silently in the journal when started from a hotkey
    layer_shell()              the Gtk4LayerShell module, or None where it can't work
    shadow_icons()             the repo's icons, Papirus (day) / Papirus-Dark (night), light or dark widgets
    apply_css(CSS)             load a style sheet; @accent is the accent chosen in 設定 SETTINGS

Nothing here imports GTK at module level, so programs (and tests) can import it without a display.
"""
import os
import sys
import traceback
from typing import Callable, NoReturn, Optional, Sequence

from . import notices, runlog, theme

LAYER_LIBS = ("/usr/lib/libgtk4-layer-shell.so", "/usr/lib/libgtk4-layer-shell.so.0",
              "/usr/lib64/libgtk4-layer-shell.so", "/usr/lib64/libgtk4-layer-shell.so.0",
              "/usr/lib/x86_64-linux-gnu/libgtk4-layer-shell.so.0")
# what must never reach a program started from here: with libgtk-4 preloaded every GTK 3 app hangs on
# "cannot register existing type GdkDisplayManager" and never shows a window
_PRELOAD_TAINT = ("gtk4-layer-shell", "libgtk-4")


def layer_lib() -> str:
    """Path of libgtk4-layer-shell, or "" when it isn't installed."""
    return next((p for p in LAYER_LIBS if os.path.exists(p)), "")


def clean_preload(value: str) -> str:
    """LD_PRELOAD without the GTK libraries we preload into ourselves; the user's own entries stay."""
    return " ".join(p for p in value.replace(":", " ").split() if not any(t in p for t in _PRELOAD_TAINT))


def _scrub_environ() -> None:
    kept = clean_preload(os.environ.get("LD_PRELOAD", ""))
    if kept:
        os.environ["LD_PRELOAD"] = kept
    else:
        os.environ.pop("LD_PRELOAD", None)


def child_env(env: Optional[dict] = None) -> dict:
    """A copy of env (default: os.environ) safe to hand to a program we start."""
    out = dict(os.environ if env is None else env)
    kept = clean_preload(out.pop("LD_PRELOAD", ""))
    if kept:
        out["LD_PRELOAD"] = kept
    return out


def preload_layer_shell(want: bool = True, before_exec: Optional[Callable[[], None]] = None,
                        script: Optional[str] = None) -> bool:
    """gtk4-layer-shell must be loaded before libwayland-client, so re-exec this program once with it in
    LD_PRELOAD. Afterwards the preload is taken out of os.environ (the library is mapped already), so
    nothing started from here inherits it. Returns True when the library is loaded in this process.

    want         False (or no Wayland) skips the re-exec, e.g. for a --window or --preview mode
    before_exec  runs right before the re-exec (shadow-apps marks "overlay starting" there)
    script       the program to re-exec (default: the running one)
    """
    lib = layer_lib()
    loaded = bool(lib) and lib in os.environ.get("LD_PRELOAD", "")
    if want and lib and not loaded and os.environ.get("WAYLAND_DISPLAY"):
        if before_exec:
            before_exec()
        prog = os.path.realpath(script or sys.argv[0])
        env = dict(os.environ, LD_PRELOAD=(lib + " " + os.environ.get("LD_PRELOAD", "")).strip())
        os.execve(sys.executable, [sys.executable, prog, *sys.argv[1:]], env)
    _scrub_environ()
    return loaded


class CrashGuard:
    """Started from a hotkey or the dock, a crash would vanish into the journal. fail() logs it to
    ~/.local/state/shadow-niri/LOG.log, shows a notification that says what to do, and exits 1."""

    def __init__(self, label: str, log_name: str):
        self.label = label
        self.log_name = log_name

    def fail(self, title: str, detail: Optional[str] = None) -> NoReturn:
        text = detail or traceback.format_exc()
        runlog.log(self.log_name, title + "\n" + text)
        print(title + "\n" + text, file=sys.stderr)
        body = (detail.strip().splitlines() or [""])[-1] if detail else \
            f"details: {runlog.log_path(self.log_name)} · fix: shadow-doctor"
        # without a notification daemon the log and stderr above already have it
        notices.notify(title, body, app=self.label, urgent=True, wait=True)
        sys.exit(1)

    def require_gtk(self, extra: Sequence[str] = ()) -> None:
        """gi.require_version for Gtk 4, Gdk 4 and each "Name/Version" in extra, or fail() with the fix."""
        try:
            import gi
            gi.require_version("Gtk", "4.0")
            gi.require_version("Gdk", "4.0")
            for spec in extra:
                name, _, ver = spec.partition("/")
                gi.require_version(name, ver)
        except (ImportError, ValueError) as e:
            self.fail(f"{self.label} can't start: GTK4 for Python is missing",
                      f"{e}\nInstall it: shadow-pkg install python-gobject gtk4 gtk4-layer-shell"
                      " — or run: shadow-doctor --fix")

    def guard(self, title: str, fn: Callable[[], object]) -> object:
        """Run fn; any exception becomes fail(title)."""
        try:
            return fn()
        except Exception:  # noqa: BLE001 - every crash must reach the log and a notification
            self.fail(title)


def layer_shell() -> Optional[object]:
    """The Gtk4LayerShell module when it is installed and this compositor supports it, else None."""
    try:
        import gi
        gi.require_version("Gtk4LayerShell", "1.0")
        from gi.repository import Gtk4LayerShell
    except (ImportError, ValueError):
        return None
    try:
        return Gtk4LayerShell if Gtk4LayerShell.is_supported() else None
    except AttributeError:          # gtk4-layer-shell < 1.0.2 has no is_supported(): assume it works
        return Gtk4LayerShell


def shadow_icons() -> None:
    """The Shadow tools' own icons (repo/icons) are found even before install linked them, and every
    window uses the same icon theme as the drawer (Papirus by day, Papirus-Dark at night) when installed."""
    from gi.repository import Gdk, Gtk
    from . import paths
    disp = Gdk.Display.get_default()
    if not disp:
        return
    Gtk.IconTheme.get_for_display(disp).add_search_path(os.path.join(paths.repo_dir(), "icons"))
    st = Gtk.Settings.get_default()
    night = theme.mode() == "night"
    icons = "Papirus-Dark" if night else "Papirus"
    if st:
        # Paper by day is light: GTK's own widgets (entries, popovers, scrollbars) follow the theme
        st.set_property("gtk-application-prefer-dark-theme", night)
        if os.path.isdir(f"/usr/share/icons/{icons}") and \
                (st.get_property("gtk-icon-theme-name") or "Papirus").startswith("Papirus"):
            st.set_property("gtk-icon-theme-name", icons)


def accent() -> str:
    """The accent: the colour chosen in 設定 SETTINGS → APPEARANCE, or the Paper theme's seal red."""
    return theme.seal()


def apply_css(css: str, priority: Optional[int] = None, display: object = None) -> object:
    """Load css for the whole display and return the provider (keep it to replace it later).
    `@accent` in css is the user's accent colour. The rest is painted in the Paper theme (lib/shdntw/theme.py):
    the prism colours the styles are written in become the theme's, and the UI font Plex Sans."""
    from gi.repository import Gdk, Gtk
    prov = Gtk.CssProvider()
    text = f"@define-color accent {accent()};\n" + theme.paint(css)
    if hasattr(prov, "load_from_string"):         # GTK >= 4.12
        prov.load_from_string(text)
    else:
        prov.load_from_data(text.encode())
    disp = display or Gdk.Display.get_default()
    if disp is not None:
        Gtk.StyleContext.add_provider_for_display(
            disp, prov, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION if priority is None else priority)
    return prov
