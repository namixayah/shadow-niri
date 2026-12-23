"""Installed apps from their .desktop files (the freedesktop menu spec, the parts the shdntw tools use).

    apps()            every app a menu would show: visible, launchable, its program installed
    exec_argv(line)   a desktop Exec line as an argv, without its %f %u … field codes

The search order is the spec's: XDG_DATA_HOME, then XDG_DATA_DIRS, then the Flatpak export dirs; the first
file with a given desktop id wins (a copy in ~/.local/share/applications overrides the system one).
"""
import configparser
import glob
import os
import shlex
import shutil
from dataclasses import dataclass
from typing import List

from . import paths


@dataclass(frozen=True)
class App:
    id: str               # desktop id, e.g. org.mozilla.firefox.desktop
    name: str
    about: str            # Comment, else GenericName
    exec: str             # the Exec line as written
    terminal: bool        # Terminal=true: a TUI app
    categories: str
    path: str             # the .desktop file

    @property
    def launch_id(self) -> str:
        """The id gtk-launch takes (without .desktop)."""
        return self.id[:-8] if self.id.endswith(".desktop") else self.id


def search_dirs() -> List[str]:
    dirs = [os.path.join(paths.data_home(), "applications")]
    dirs += [os.path.join(d, "applications") for d in
             (os.environ.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share").split(":") if d]
    dirs += ["/var/lib/flatpak/exports/share/applications",
             os.path.join(paths.data_home(), "flatpak/exports/share/applications")]
    return dirs


def exec_argv(line: str) -> List[str]:
    """A desktop Exec line without its %f %u … field codes ('%%' is a literal %)."""
    try:
        words = shlex.split(line, posix=True)
    except ValueError:
        return []
    return [w.replace("%%", "%") for w in words if not (len(w) == 2 and w[0] == "%" and w != "%%")]


def _installed(entry: configparser.SectionProxy) -> bool:
    argv = exec_argv(entry.get("TryExec") or entry.get("Exec") or "")
    exe = argv[0] if argv else ""
    return bool(exe) and ((os.path.isabs(exe) and os.path.exists(exe)) or shutil.which(exe) is not None)


def read(path: str, desktop_id: str) -> "App | None":
    """One .desktop file as an App, or None when a menu wouldn't show it."""
    cp = configparser.RawConfigParser(strict=False, interpolation=None)
    try:
        cp.read(path, encoding="utf-8")
        e = cp["Desktop Entry"]
    except (configparser.Error, KeyError, OSError, UnicodeDecodeError):
        return None
    if e.get("Type", "Application") != "Application" or e.get("NoDisplay", "").lower() == "true" \
            or e.get("Hidden", "").lower() == "true" or not e.get("Exec") or not _installed(e):
        return None
    return App(id=desktop_id, name=e.get("Name", desktop_id),
               about=e.get("Comment", "") or e.get("GenericName", ""), exec=e.get("Exec", ""),
               terminal=e.get("Terminal", "").lower() == "true", categories=e.get("Categories", ""), path=path)


def apps() -> List[App]:
    seen, out = set(), []
    for d in search_dirs():
        for p in sorted(glob.glob(os.path.join(d, "**", "*.desktop"), recursive=True)):
            did = os.path.relpath(p, d).replace("/", "-")
            if did in seen:
                continue
            seen.add(did)          # a hidden copy still hides the system one, as the spec says
            app = read(p, did)
            if app:
                out.append(app)
    out.sort(key=lambda a: a.name.lower())
    return out
