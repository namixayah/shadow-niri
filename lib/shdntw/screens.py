"""Screen settings (settings.json → "outputs"), read one way for niri's config and for wlr-randr.

    {"eDP-1": {"scale": 1.5, "mode": "2560x1600@60.001", "transform": "normal", "vrr": false,
               "off": false, "primary": true}}

A screen without a saved scale gets one from its pixel density (auto_scale).
"""
import re
from dataclasses import dataclass
from typing import Dict, Mapping, Optional, Tuple

from . import settings

TRANSFORMS = ("normal", "90", "180", "270", "flipped", "flipped-90", "flipped-180", "flipped-270")
TURNED = ("90", "270", "flipped-90", "flipped-270")       # the short side goes across
SCALE_MIN, SCALE_MAX = 0.5, 4.0


@dataclass(frozen=True)
class ScreenCfg:
    name: str
    off: bool = False
    mode: str = ""                     # "WIDTHxHEIGHT[@HZ]" or "" for the screen's own choice
    scale: Optional[float] = None      # None: automatic
    transform: str = "normal"
    vrr: bool = False
    primary: bool = False

    @property
    def turned(self) -> bool:
        return self.transform in TURNED

    def mode_parts(self) -> Optional[Tuple[int, int, Optional[float]]]:
        return parse_mode(self.mode)


def parse_mode(mode: object) -> Optional[Tuple[int, int, Optional[float]]]:
    """"2560x1600@60.001" → (2560, 1600, 60.001); "1920×1080" → (1920, 1080, None); else None."""
    m = re.fullmatch(r"\s*(\d+)\s*[x×]\s*(\d+)(?:\s*@\s*([\d.]+))?.*", str(mode or ""))
    if not m:
        return None
    return int(m[1]), int(m[2]), (float(m[3]) if m[3] else None)


def _scale(v: object) -> Optional[float]:
    try:
        f = float(v)  # type: ignore[arg-type]
    except (TypeError, ValueError):
        return None
    return max(SCALE_MIN, min(SCALE_MAX, f)) if f > 0 else None


def from_dict(name: str, o: Mapping) -> ScreenCfg:
    tf = str(o.get("transform") or "normal")
    return ScreenCfg(name=name, off=bool(o.get("off")), mode=str(o.get("mode") or ""), scale=_scale(o.get("scale")),
                     transform=tf if tf in TRANSFORMS else "normal", vrr=bool(o.get("vrr")),
                     primary=bool(o.get("primary")))


def configured(s: Optional[Mapping] = None) -> Dict[str, ScreenCfg]:
    """Every screen with saved settings, by connector name."""
    outs = (s if s is not None else settings.load()).get("outputs") or {}
    if not isinstance(outs, dict):
        return {}
    return {name: from_dict(name, o) for name, o in sorted(outs.items()) if isinstance(o, dict)}


def auto_scale(name: str, px_w: int, mm_w: float, mm_h: float) -> float:
    """A scale from pixel density: a 14" 2560×1600 laptop panel 1.5, a 27" 4K monitor 1.5, 24" 1080p 1.
    Steps of 0.25, between 1 and 3, never leaving less than 1024 logical pixels across."""
    if px_w <= 0 or mm_w < 180 or mm_h < 100:         # no size, or EDID nonsense (16×9 cm as "160×90 mm")
        return 1.0
    dpi = px_w / (mm_w / 25.4)
    laptop = name.startswith(("eDP", "LVDS", "DSI"))
    s = round((dpi / (135.0 if laptop else 110.0)) * 4) / 4
    s = min(3.0, max(1.0, s))
    while s > 1.0 and px_w / s < 1024:
        s -= 0.25
    return s
