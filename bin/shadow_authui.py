"""shadow_authui — the drawing and the password logic shared by shadow-lock and shadow-polkit.

Both draw with cairo + Pango the same way sakura's built-in lock screen and password box do (sakura/src/lock.rs,
sakura/src/polkit.rs): same colours, fonts, sizes and layout, so the screens look the same whichever compositor
runs. Not a program on its own.
"""
import ctypes
import ctypes.util
import os
import pwd
import socket
import subprocess
import time

import gi

gi.require_version("Pango", "1.0")
gi.require_version("PangoCairo", "1.0")
from gi.repository import Pango, PangoCairo  # noqa: E402

VOID, SURF, LINE, DIM, FG, EMBER = "#141414", "#1A1A1A", "#2C2C2C", "#8E8E8A", "#ECECE8", "#E8491D"
PRISM = ("#FF2E88", "#2EE86B", "#22E5F0", "#FFB31A")
FACE = "shdntw sakura, JetBrains Mono, Noto Sans CJK JP, monospace"
MONO = "JetBrains Mono, Noto Sans CJK JP, monospace"

IDLE, CHECKING, WRONG = "idle", "checking", "wrong"


def rgb(c, a=1.0):
    c = c.lstrip("#")
    return int(c[0:2], 16) / 255, int(c[2:4], 16) / 255, int(c[4:6], 16) / 255, a


def rect(cr, x, y, w, h, color, a=1.0):
    cr.set_source_rgba(*rgb(color, a))
    cr.rectangle(x, y, w, h)
    cr.fill()


def _layout(cr, text, family, px, bold=False):
    lay = PangoCairo.create_layout(cr)
    fd = Pango.FontDescription.from_string(family)
    fd.set_absolute_size(px * Pango.SCALE)
    if bold:
        fd.set_weight(Pango.Weight.BOLD)
    lay.set_font_description(fd)
    lay.set_text(text, -1)
    return lay


def text_width(cr, text, family, px):
    return _layout(cr, text, family, px).get_pixel_size()[0]


def text(cr, s, family, px, color, x, y, max_w=None):
    """Draws `s` with its top-left at x, y; cut with … to fit max_w. Returns the width drawn."""
    lay = _layout(cr, s, family, px)
    if max_w:
        lay.set_width(int(max_w * Pango.SCALE))
        lay.set_ellipsize(Pango.EllipsizeMode.END)
    cr.set_source_rgba(*rgb(color))
    cr.move_to(x, y)
    PangoCairo.show_layout(cr, lay)
    return lay.get_pixel_size()[0]


def field(cr, x, y, w, n, status, caps=False):
    """The password field: the same box sakura draws (lock.rs `field`)."""
    h = 46
    rect(cr, x, y, w, h, SURF)
    edge = EMBER if status == WRONG else LINE
    rect(cr, x, y, w, 1, edge)
    rect(cr, x, y + h - 1, w, 1, edge)
    rect(cr, x + w - 1, y, 1, h, edge)
    rect(cr, x, y, 3, h, EMBER)
    if n:
        text(cr, "●" * min(n, 32), MONO, 16, FG, x + 16, y + (h - 20) / 2)
    elif status != CHECKING:
        text(cr, "PASSWORD", MONO, 12, DIM, x + 16, y + 15)
    msg = {CHECKING: ("CHECKING…", DIM), WRONG: ("WRONG PASSWORD — TRY AGAIN", EMBER)}.get(status)
    if msg:
        text(cr, msg[0], MONO, 12, msg[1], x, y + h + 12)
    if caps:
        cw = text_width(cr, "CAPS LOCK", MONO, 11)
        text(cr, "CAPS LOCK", MONO, 11, "#FFB31A", x + w - cw - 14, y + 16)


def clock():
    t = time.localtime()
    days = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"]
    months = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"]
    return f"{t.tm_hour:02}:{t.tm_min:02}", f"{days[t.tm_wday]} {t.tm_mday:02} {months[t.tm_mon - 1]} {t.tm_year}"


def draw_lock(cr, W, H, n, status, user, caps=False, notice=""):
    """The lock screen, laid out like sakura's built-in one (lock.rs `elements`)."""
    rect(cr, 0, 0, W, H, VOID)
    rect(cr, 36, 50, 12, 12, EMBER)
    for i, c in enumerate(PRISM):
        rect(cr, 60 + i * 40, 84, 30, 4, c)
    text(cr, "桜", FACE, H * 0.7, "#2a1a14", W * 0.58, H * 0.12)
    text(cr, "shdntw//sakura", FACE, 22, FG, 60, 48)
    cx = W / 2
    tm, date = clock()
    k = max(0.45, min(1.0, min(H / 800, W / 1280)))
    clock_px = 150 * k
    clock_y = max(H * 0.16, 110)
    text(cr, tm, FACE, clock_px, FG, cx - text_width(cr, tm, FACE, clock_px) / 2, clock_y)
    date_y = clock_y + clock_px * 1.12
    text(cr, date, MONO, 16, DIM, cx - text_width(cr, date, MONO, 16) / 2, date_y)
    fw = min(420, W * 0.8)
    fx = cx - fw / 2
    fy = max(H * 0.58, date_y + 60)
    text(cr, f"USER  {user.upper()}", MONO, 12, DIM, fx, fy - 26)
    field(cr, fx, fy, fw, n, status, caps)
    if notice:
        text(cr, notice, MONO, 12, DIM, fx, fy + 86, fw)
    hint = "ENTER UNLOCK · ESC CLEAR · 施錠 LOCKED"
    text(cr, hint, MONO, 12, DIM, cx - text_width(cr, hint, MONO, 12) / 2, H - 60)


PROMPT_W, PROMPT_H = 560, 300


def draw_prompt(cr, x, y, message, action, user, n, status, caps=False, dim=None, full=None):
    """The admin-password box (polkit.rs `elements`); `full` (W, H) also dims the screen behind it."""
    w, h = PROMPT_W, PROMPT_H
    if full:
        rect(cr, 0, 0, full[0], full[1], "#000000", 0.55)
    rect(cr, x - 1, y - 1, w + 2, h + 2, LINE)
    rect(cr, x, y, w, h, SURF)
    rect(cr, x, y, 3, h, EMBER)
    for i, c in enumerate(PRISM):
        rect(cr, x + i * 30, y, 30, 3, c)
    text(cr, "認証 AUTHENTICATION", FACE, 20, FG, x + 28, y + 26)
    text(cr, message, MONO, 13, FG, x + 28, y + 74, w - 56)
    text(cr, action, MONO, 11, DIM, x + 28, y + 98, w - 56)
    text(cr, f"PASSWORD FOR  {user.upper()}", MONO, 11, DIM, x + 28, y + 132, w - 56)
    field(cr, x + 28, y + 152, w - 56, n, status, caps)
    text(cr, dim or "ENTER CONFIRM · ESC CANCEL", MONO, 11, DIM, x + 28, y + h - 34)


def edit(buf, keyval, ch, ctrl):
    """One key on a password field, as sakura does it (lock.rs `edit`): returns (buf, what)."""
    from gi.repository import Gdk
    if keyval in (Gdk.KEY_Return, Gdk.KEY_KP_Enter):
        return buf, "submit"
    if keyval == Gdk.KEY_Escape:
        return buf, "cancel"
    if keyval == Gdk.KEY_BackSpace:
        return ("" if ctrl else buf[:-1]), "edited"
    if ctrl and keyval in (Gdk.KEY_u, Gdk.KEY_U):
        return "", "edited"
    if ch and ch.isprintable() and not ctrl:
        return buf + ch, "edited"
    return buf, "ignored"


def user_name(uid=None):
    try:
        return pwd.getpwuid(os.getuid() if uid is None else uid).pw_name
    except KeyError:
        return os.environ.get("USER", "user")


# ---- PAM (the lock screen): the password is checked by PAM, the same rules as the console login ----------

_PAM_PROMPT_ECHO_OFF, _PAM_PROMPT_ECHO_ON = 1, 2


class _Msg(ctypes.Structure):
    _fields_ = [("msg_style", ctypes.c_int), ("msg", ctypes.c_char_p)]


class _Resp(ctypes.Structure):
    _fields_ = [("resp", ctypes.c_char_p), ("resp_retcode", ctypes.c_int)]


_CONV = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_int, ctypes.POINTER(ctypes.POINTER(_Msg)),
                         ctypes.POINTER(ctypes.POINTER(_Resp)), ctypes.c_void_p)


class _Conv(ctypes.Structure):
    _fields_ = [("conv", _CONV), ("appdata_ptr", ctypes.c_void_p)]


def pam_service():
    for s in ("shadow-lock", "hyprlock", "swaylock", "login"):
        if os.path.exists(f"/etc/pam.d/{s}"):
            return s
    return "login"


def pam_check(user, password, service=None):
    """True when PAM accepts the password. Blocks (call it from a thread)."""
    libpam = ctypes.CDLL(ctypes.util.find_library("pam") or "libpam.so.0")
    libc = ctypes.CDLL(ctypes.util.find_library("c"))
    libc.calloc.restype = ctypes.c_void_p
    libc.strdup.restype = ctypes.c_void_p
    libc.strdup.argtypes = [ctypes.c_char_p]
    pw = password.encode()

    @_CONV
    def conv(n, msgs, resp, _data):
        arr = libc.calloc(n, ctypes.sizeof(_Resp))
        if not arr:
            return 5  # PAM_BUF_ERR
        out = ctypes.cast(arr, ctypes.POINTER(_Resp))
        for i in range(n):
            if msgs[i].contents.msg_style in (_PAM_PROMPT_ECHO_OFF, _PAM_PROMPT_ECHO_ON):
                out[i].resp = ctypes.cast(libc.strdup(pw), ctypes.c_char_p)  # PAM frees it
            out[i].resp_retcode = 0
        resp[0] = out
        return 0

    handle = ctypes.c_void_p()
    libpam.pam_start.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.POINTER(_Conv), ctypes.POINTER(ctypes.c_void_p)]
    libpam.pam_authenticate.argtypes = [ctypes.c_void_p, ctypes.c_int]
    libpam.pam_setcred.argtypes = [ctypes.c_void_p, ctypes.c_int]
    libpam.pam_end.argtypes = [ctypes.c_void_p, ctypes.c_int]
    c = _Conv(conv, None)
    if libpam.pam_start((service or pam_service()).encode(), user.encode(), ctypes.byref(c), ctypes.byref(handle)) != 0:
        return False
    rc = libpam.pam_authenticate(handle, 0)
    if rc == 0:
        libpam.pam_setcred(handle, 0x0008)  # PAM_REFRESH_CRED: renews a Kerberos ticket, a no-op elsewhere
    libpam.pam_end(handle, rc)
    return rc == 0


# ---- polkit's helper (the password box): polkit itself checks the password, never this program ----------

HELPERS = ("/usr/lib/polkit-1/polkit-agent-helper-1", "/usr/libexec/polkit-agent-helper-1",
           "/usr/lib/policykit-1/polkit-agent-helper-1")


def _talk(rf, wf, password):
    while True:
        line = rf.readline()
        if not line:
            return False
        line = line.rstrip("\n")
        if line.startswith("PAM_PROMPT_ECHO_OFF") or line.startswith("PAM_PROMPT_ECHO_ON"):
            wf.write(password + "\n")
            wf.flush()
        elif line == "SUCCESS":
            return True
        elif line == "FAILURE":
            return False


def polkit_check(user, cookie, password):
    """Runs polkit's agent helper with the password, as sakura does (polkit.rs `run_helper`). Blocks."""
    sock = "/run/polkit/agent-helper.socket"      # polkit ≥ 126: socket-activated, reads user and cookie first
    if os.path.exists(sock):
        try:
            s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            s.connect(sock)
            with s, s.makefile("r") as rf, s.makefile("w") as wf:
                wf.write(f"{user}\n{cookie}\n")
                wf.flush()
                return _talk(rf, wf, password)
        except OSError:
            pass
    helper = next((h for h in HELPERS if os.path.exists(h)), None)
    if not helper:
        return False
    p = subprocess.Popen([helper, user], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                         stderr=subprocess.DEVNULL, text=True)
    try:
        p.stdin.write(cookie + "\n")
        p.stdin.flush()
        return _talk(p.stdout, p.stdin, password)
    except OSError:
        return False
    finally:
        try:
            p.stdin.close()
        except OSError:
            pass
        p.wait()
