"""Starting other programs safely, for every shdntw tool (GTK or not).

    child_env()        a copy of the environment to hand a program we start: without the GTK libraries our
                       windows preload into themselves (the user's own LD_PRELOAD entries stay)
    clean_preload(v)   the same filter for one LD_PRELOAD value

With libgtk-4 or gtk4-layer-shell preloaded, every GTK 3 app hangs on "cannot register existing type
GdkDisplayManager" and Electron apps fail to start, so nothing we launch may inherit them.
"""
import os
from typing import Optional

PRELOAD_TAINT = ("gtk4-layer-shell", "libgtk-4")


def clean_preload(value: str) -> str:
    """LD_PRELOAD without the GTK libraries we preload into ourselves; the user's own entries stay."""
    return " ".join(p for p in value.replace(":", " ").split() if not any(t in p for t in PRELOAD_TAINT))


def child_env(env: Optional[dict] = None) -> dict:
    """A copy of env (default: os.environ) safe to hand to a program we start."""
    out = dict(os.environ if env is None else env)
    kept = clean_preload(out.pop("LD_PRELOAD", ""))
    if kept:
        out["LD_PRELOAD"] = kept
    return out
