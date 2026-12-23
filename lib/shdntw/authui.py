"""authui — how the lock screen (shadow-lock) and the admin-password box (shadow-polkit) are drawn.

cairo + Pango, one look for both: VOID background, ember edge, the four prism colours. The password logic
(PAM, polkit's helper, key editing) is in shdntw.auth; this module only draws.

Every drawing helper takes the cairo context first, then where (x, y[, w]), then what, with options as
keywords. The field and the box take a FieldView / PromptView instead of a long row of arguments.
"""
import time
from dataclasses import dataclass, field as dc_field
from typing import Optional, Sequence, Tuple

import gi

gi.require_version("Pango", "1.0")
gi.require_version("PangoCairo", "1.0")
from gi.repository import Pango, PangoCairo  # noqa: E402

from .auth import CHECKING, WRONG  # noqa: E402

VOID, SURF, LINE, DIM, FG, EMBER, AMBER = "#141414", "#1A1A1A", "#2C2C2C", "#8E8E8A", "#ECECE8", "#E8491D", "#FFB31A"
PRISM = ("#FF2E88", "#2EE86B", "#22E5F0", "#FFB31A")
FACE = "shdntw sakura, JetBrains Mono, Noto Sans CJK JP, monospace"
MONO = "JetBrains Mono, Noto Sans CJK JP, monospace"

FIELD_H = 46
PROMPT_W, PROMPT_H = 560, 300
PROMPT_HINT = "ENTER CONFIRM · ESC CANCEL"
LOCK_HINT = "ENTER UNLOCK · ESC CLEAR · 施錠 LOCKED"


@dataclass
class FieldView:
    """What a password field shows: how many characters are typed (never the password), the state, Caps Lock."""
    typed: int = 0
    status: str = "idle"
    caps: bool = False


@dataclass
class PromptView:
    """What the admin-password box shows."""
    message: str
    action: str
    user: str
    field: FieldView = dc_field(default_factory=FieldView)
    hint: str = PROMPT_HINT


def rgb(color: str, alpha: float = 1.0) -> Tuple[float, float, float, float]:
    c = color.lstrip("#")
    return int(c[0:2], 16) / 255, int(c[2:4], 16) / 255, int(c[4:6], 16) / 255, alpha


def rect(cr, x: float, y: float, w: float, h: float, color: str, alpha: float = 1.0) -> None:
    cr.set_source_rgba(*rgb(color, alpha))
    cr.rectangle(x, y, w, h)
    cr.fill()


def _layout(cr, s: str, family: str, px: float):
    lay = PangoCairo.create_layout(cr)
    fd = Pango.FontDescription.from_string(family)
    fd.set_absolute_size(px * Pango.SCALE)
    lay.set_font_description(fd)
    lay.set_text(s, -1)
    return lay


def text_width(cr, s: str, family: str, px: float) -> int:
    return _layout(cr, s, family, px).get_pixel_size()[0]


def text(cr, x: float, y: float, s: str, *, family: str = MONO, px: float = 12, color: str = FG,
         max_w: Optional[float] = None) -> int:
    """Draw s with its top-left at x, y, cut with … to fit max_w. Returns the width drawn."""
    lay = _layout(cr, s, family, px)
    if max_w:
        lay.set_width(int(max_w * Pango.SCALE))
        lay.set_ellipsize(Pango.EllipsizeMode.END)
    cr.set_source_rgba(*rgb(color))
    cr.move_to(x, y)
    PangoCairo.show_layout(cr, lay)
    return lay.get_pixel_size()[0]


def centered(cr, cx: float, y: float, s: str, **kw) -> None:
    w = text_width(cr, s, kw.get("family", MONO), kw.get("px", 12))
    text(cr, cx - w / 2, y, s, **kw)


def field(cr, x: float, y: float, w: float, view: FieldView) -> None:
    """The password box: dots for what is typed, CHECKING… / WRONG PASSWORD under it, CAPS LOCK inside."""
    h = FIELD_H
    rect(cr, x, y, w, h, SURF)
    edge = EMBER if view.status == WRONG else LINE
    rect(cr, x, y, w, 1, edge)
    rect(cr, x, y + h - 1, w, 1, edge)
    rect(cr, x + w - 1, y, 1, h, edge)
    rect(cr, x, y, 3, h, EMBER)
    if view.typed:
        text(cr, x + 16, y + (h - 20) / 2, "●" * min(view.typed, 32), px=16)
    elif view.status != CHECKING:
        text(cr, x + 16, y + 15, "PASSWORD", color=DIM)
    under = {CHECKING: ("CHECKING…", DIM), WRONG: ("WRONG PASSWORD — TRY AGAIN", EMBER)}.get(view.status)
    if under:
        text(cr, x, y + h + 12, under[0], color=under[1])
    if view.caps:
        cw = text_width(cr, "CAPS LOCK", MONO, 11)
        text(cr, x + w - cw - 14, y + 16, "CAPS LOCK", px=11, color=AMBER)


def clock(now: Optional[time.struct_time] = None) -> Tuple[str, str]:
    """("HH:MM", "MON 01 JAN 2027")"""
    t = now or time.localtime()
    days = ("MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN")
    months = ("JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC")
    return f"{t.tm_hour:02}:{t.tm_min:02}", f"{days[t.tm_wday]} {t.tm_mday:02} {months[t.tm_mon - 1]} {t.tm_year}"


def _prism_bar(cr, x: float, y: float, seg_w: float, gap: float, h: float, colors: Sequence[str] = PRISM) -> None:
    for i, c in enumerate(colors):
        rect(cr, x + i * (seg_w + gap), y, seg_w, h, c)


def draw_lock(cr, W: float, H: float, user: str, view: FieldView, notice: str = "") -> None:
    """The whole lock screen for one monitor of W × H."""
    rect(cr, 0, 0, W, H, VOID)
    rect(cr, 36, 50, 12, 12, EMBER)
    _prism_bar(cr, 60, 84, 30, 10, 4)
    text(cr, W * 0.58, H * 0.12, "桜", family=FACE, px=H * 0.7, color="#2a1a14")
    text(cr, 60, 48, "shdntw//sakura", family=FACE, px=22)
    cx = W / 2
    tm, date = clock()
    k = max(0.45, min(1.0, min(H / 800, W / 1280)))
    clock_px = 150 * k
    clock_y = max(H * 0.16, 110)
    centered(cr, cx, clock_y, tm, family=FACE, px=clock_px)
    date_y = clock_y + clock_px * 1.12
    centered(cr, cx, date_y, date, px=16, color=DIM)
    fw = min(420, W * 0.8)
    fx = cx - fw / 2
    fy = max(H * 0.58, date_y + 60)
    text(cr, fx, fy - 26, f"USER  {user.upper()}", color=DIM)
    field(cr, fx, fy, fw, view)
    if notice:
        text(cr, fx, fy + 86, notice, color=DIM, max_w=fw)
    centered(cr, cx, H - 60, LOCK_HINT, color=DIM)


def draw_prompt(cr, x: float, y: float, view: PromptView, screen: Optional[Tuple[float, float]] = None) -> None:
    """The admin-password box with its top-left at x, y; `screen` (W, H) also dims everything behind it."""
    w, h = PROMPT_W, PROMPT_H
    if screen:
        rect(cr, 0, 0, screen[0], screen[1], "#000000", 0.55)
    rect(cr, x - 1, y - 1, w + 2, h + 2, LINE)
    rect(cr, x, y, w, h, SURF)
    rect(cr, x, y, 3, h, EMBER)
    _prism_bar(cr, x, y, 30, 0, 3)
    inner = w - 56
    text(cr, x + 28, y + 26, "認証 AUTHENTICATION", family=FACE, px=20)
    text(cr, x + 28, y + 74, view.message, px=13, max_w=inner)
    text(cr, x + 28, y + 98, view.action, px=11, color=DIM, max_w=inner)
    text(cr, x + 28, y + 132, f"PASSWORD FOR  {view.user.upper()}", px=11, color=DIM, max_w=inner)
    field(cr, x + 28, y + 152, inner, view.field)
    text(cr, x + 28, y + h - 34, view.hint, px=11, color=DIM)


def caps_lock_on() -> bool:
    """Caps Lock state of the default keyboard (False when GTK can't tell)."""
    from gi.repository import Gdk
    try:
        return bool(Gdk.Display.get_default().get_default_seat().get_keyboard().get_caps_lock_state())
    except AttributeError:
        return False
