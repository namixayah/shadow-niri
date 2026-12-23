"""Password logic shared by shadow-lock (PAM) and shadow-polkit (polkit's helper). No GTK in here.

    edit(buf, key, ch, ctrl)   one key press on a password field → (buf, SUBMIT | CANCEL | EDITED | IGNORED)
    pam_check(user, pw)        True / False from PAM, the same rules as the console login
    polkit_check(user, cookie, pw)
                               True / False from polkit's own agent helper (polkit decides, never us)

Both checks block (run them in a thread) and raise CheckUnavailable when the checker itself can't run
(no libpam, no polkit helper): that must not look like a wrong password.
"""
import ctypes
import ctypes.util
import os
import pwd
import socket
import subprocess
from typing import Optional, TextIO, Tuple

# what a password field's state is (drawn by authui.field)
IDLE, CHECKING, WRONG = "idle", "checking", "wrong"
# what one key did (edit())
SUBMIT, CANCEL, EDITED, IGNORED = "submit", "cancel", "edited", "ignored"


class CheckUnavailable(Exception):
    """The password couldn't be checked at all (this is not "wrong password")."""


def edit(buf: str, key: str, ch: Optional[str], ctrl: bool) -> Tuple[str, str]:
    """One key on a password field. `key` is the GDK key name (Gdk.keyval_name: "Return", "BackSpace", …),
    `ch` the character it types (or None), `ctrl` whether Ctrl is held."""
    if key in ("Return", "KP_Enter"):
        return buf, SUBMIT
    if key == "Escape":
        return buf, CANCEL
    if key == "BackSpace":
        return ("" if ctrl else buf[:-1]), EDITED
    if ctrl and key in ("u", "U"):
        return "", EDITED
    if ch and ch.isprintable() and not ctrl:
        return buf + ch, EDITED
    return buf, IGNORED


def user_name(uid: Optional[int] = None) -> str:
    try:
        return pwd.getpwuid(os.getuid() if uid is None else uid).pw_name
    except KeyError:
        return os.environ.get("USER", "user")


# ---- PAM (the lock screen) -------------------------------------------------------------------------------

_PAM_PROMPT_ECHO_OFF, _PAM_PROMPT_ECHO_ON = 1, 2
_PAM_BUF_ERR, _PAM_REFRESH_CRED = 5, 0x0008


class _Msg(ctypes.Structure):
    _fields_ = [("msg_style", ctypes.c_int), ("msg", ctypes.c_char_p)]


class _Resp(ctypes.Structure):
    _fields_ = [("resp", ctypes.c_char_p), ("resp_retcode", ctypes.c_int)]


_CONV = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_int, ctypes.POINTER(ctypes.POINTER(_Msg)),
                         ctypes.POINTER(ctypes.POINTER(_Resp)), ctypes.c_void_p)


class _Conv(ctypes.Structure):
    _fields_ = [("conv", _CONV), ("appdata_ptr", ctypes.c_void_p)]


def pam_service() -> str:
    """The PAM service to check against: shadow-lock's own (installed by install.sh), else a locker's."""
    for s in ("shadow-lock", "hyprlock", "swaylock", "login"):
        if os.path.exists(f"/etc/pam.d/{s}"):
            return s
    return "login"


def _libs() -> "tuple[ctypes.CDLL, ctypes.CDLL]":
    try:
        libpam = ctypes.CDLL(ctypes.util.find_library("pam") or "libpam.so.0")
        libc = ctypes.CDLL(ctypes.util.find_library("c"))
    except OSError as e:
        raise CheckUnavailable(f"PAM isn't available: {e}") from e
    libc.calloc.restype = ctypes.c_void_p
    libc.strdup.restype = ctypes.c_void_p
    libc.strdup.argtypes = [ctypes.c_char_p]
    libpam.pam_start.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.POINTER(_Conv),
                                 ctypes.POINTER(ctypes.c_void_p)]
    libpam.pam_authenticate.argtypes = [ctypes.c_void_p, ctypes.c_int]
    libpam.pam_setcred.argtypes = [ctypes.c_void_p, ctypes.c_int]
    libpam.pam_end.argtypes = [ctypes.c_void_p, ctypes.c_int]
    return libpam, libc


def pam_check(user: str, password: str, service: Optional[str] = None) -> bool:
    """True when PAM accepts the password."""
    libpam, libc = _libs()
    pw = password.encode()

    @_CONV
    def conv(n, msgs, resp, _data):
        arr = libc.calloc(n, ctypes.sizeof(_Resp))
        if not arr:
            return _PAM_BUF_ERR
        out = ctypes.cast(arr, ctypes.POINTER(_Resp))
        for i in range(n):
            if msgs[i].contents.msg_style in (_PAM_PROMPT_ECHO_OFF, _PAM_PROMPT_ECHO_ON):
                out[i].resp = ctypes.cast(libc.strdup(pw), ctypes.c_char_p)  # PAM frees it
            out[i].resp_retcode = 0
        resp[0] = out
        return 0

    handle = ctypes.c_void_p()
    c = _Conv(conv, None)
    if libpam.pam_start((service or pam_service()).encode(), user.encode(), ctypes.byref(c),
                        ctypes.byref(handle)) != 0:
        raise CheckUnavailable("PAM wouldn't start a session for this check")
    rc = libpam.pam_authenticate(handle, 0)
    if rc == 0:
        libpam.pam_setcred(handle, _PAM_REFRESH_CRED)  # renews a Kerberos ticket, a no-op elsewhere
    libpam.pam_end(handle, rc)
    return rc == 0


# ---- polkit's helper (the password box) ------------------------------------------------------------------

HELPER_SOCKET = "/run/polkit/agent-helper.socket"   # polkit ≥ 126: socket-activated
HELPERS = ("/usr/lib/polkit-1/polkit-agent-helper-1", "/usr/libexec/polkit-agent-helper-1",
           "/usr/lib/policykit-1/polkit-agent-helper-1")


def helper_conversation(rf: TextIO, wf: TextIO, password: str) -> bool:
    """Answer the helper's PAM prompts with the password until it says SUCCESS or FAILURE.
    Lines it sends: PAM_PROMPT_ECHO_OFF/ON <text> (answer them), PAM_ERROR_MSG / PAM_TEXT_INFO (ignored),
    SUCCESS, FAILURE. The end of the stream counts as FAILURE."""
    while True:
        line = rf.readline()
        if not line:
            return False
        line = line.rstrip("\n")
        if line.startswith(("PAM_PROMPT_ECHO_OFF", "PAM_PROMPT_ECHO_ON")):
            wf.write(password + "\n")
            wf.flush()
        elif line == "SUCCESS":
            return True
        elif line == "FAILURE":
            return False


def _via_socket(user: str, cookie: str, password: str) -> Optional[bool]:
    """polkit ≥ 126 reads the user and cookie first. None when the socket isn't usable."""
    if not os.path.exists(HELPER_SOCKET):
        return None
    try:
        s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        s.connect(HELPER_SOCKET)
        with s, s.makefile("r") as rf, s.makefile("w") as wf:
            wf.write(f"{user}\n{cookie}\n")
            wf.flush()
            return helper_conversation(rf, wf, password)
    except OSError:
        return None


def polkit_check(user: str, cookie: str, password: str) -> bool:
    """Runs polkit's agent helper with the password: True when polkit accepts it."""
    via = _via_socket(user, cookie, password)
    if via is not None:
        return via
    helper = next((h for h in HELPERS if os.path.exists(h)), None)
    if not helper:
        raise CheckUnavailable("polkit's agent helper isn't installed")
    try:
        p = subprocess.Popen([helper, user], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                             stderr=subprocess.DEVNULL, text=True)
    except OSError as e:
        raise CheckUnavailable(f"polkit's agent helper won't start: {e}") from e
    stdin, stdout = p.stdin, p.stdout       # both are pipes: Popen was given PIPE for each
    try:
        stdin.write(cookie + "\n")
        stdin.flush()
        return helper_conversation(stdout, stdin, password)
    except OSError:
        return False                  # the helper hung up mid-conversation: polkit said no
    finally:
        try:
            stdin.close()
        except OSError:
            pass
        p.wait()
