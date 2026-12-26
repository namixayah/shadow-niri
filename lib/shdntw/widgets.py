"""The small GTK 4 building blocks every shdntw window uses, so labels, buttons and boxes behave the same
in Settings, the fix center and the rest. GTK is imported on first use (like gtkboot), so importing this
module needs no display — call gtkboot's CrashGuard.require_gtk() first in a program.

    label(text, *css, xalign=0, wrap=False, selectable=False)
    button(text, callback=None, *css)
    hbox(*children, spacing=8) · vbox(*children, spacing=0)
    clear(container)            remove every child
"""


def _gtk():
    from gi.repository import Gtk  # noqa: PLC0415 — after require_gtk() picked the version
    return Gtk


def label(text, *classes, xalign=0.0, wrap=False, selectable=False):
    Gtk = _gtk()
    lb = Gtk.Label(label=text, xalign=xalign)
    if wrap:
        from gi.repository import Pango  # noqa: PLC0415
        lb.set_wrap(True)
        lb.set_wrap_mode(Pango.WrapMode.WORD_CHAR)      # long paths and package names break too
    lb.set_selectable(selectable)
    for c in classes:
        lb.add_css_class(c)
    return lb


def button(text, cb=None, *classes):
    b = _gtk().Button(label=text)
    for c in classes:
        b.add_css_class(c)
    if cb:
        b.connect("clicked", lambda *_: cb())
    return b


def _box(orientation, kids, spacing):
    Gtk = _gtk()
    b = Gtk.Box(orientation=getattr(Gtk.Orientation, orientation), spacing=spacing)
    for k in kids:
        b.append(k)
    return b


def hbox(*kids, spacing=8):
    return _box("HORIZONTAL", kids, spacing)


def vbox(*kids, spacing=0):
    return _box("VERTICAL", kids, spacing)


def clear(container):
    while (c := container.get_first_child()):
        container.remove(c)
