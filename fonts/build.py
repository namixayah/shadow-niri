#!/usr/bin/env python3
"""Builds the shdntw//sakura display font: fonts/shdntw-sakura/ShdntwSakura-Regular.ttf

  python3 fonts/build.py [path/to/DotGothic16-Regular.ttf]

Latin (A–Z, a–z drawn as caps, 0–9, punctuation, ¥ $ …) is drawn here on a 20-unit cap grid: heavy
slabs, 45° chamfers, stencil slits, a slashed zero. It is the shdntw//sakura specimen as a font.

Japanese (kana, CJK punctuation, all JIS X 0208 kanji, fullwidth forms, arrows, shapes, Greek and
Cyrillic) comes from DotGothic16 (OFL-1.1, The DotGothic16 Project Authors). Every glyph is read back
as its 16×16 dot bitmap, doubled to half-dots, thickened to 1.5–2 dots without closing any counter,
and every outer corner gets a small chamfer, so kana and kanji have the same chunky, cut-corner look
as the Latin.
The one JIS character DotGothic16 lacks (牙) is drawn from Noto Sans CJK JP (OFL-1.1) at 16 px.
Accented Latin (À É Ñ Ü Č Ł…) is built from the capitals here plus blocky marks.
Because of that, this font is OFL-1.1 too (fonts/shdntw-sakura/OFL.txt).

Needs: pip install fonttools shapely pillow (Pillow only for the Noto gap glyphs)   ·   DotGothic16 (Arch: ttf-dotgothic16 from AUR, Debian:
fonts-dotgothic16, or github.com/fontworks-fonts/DotGothic16).
"""
import os
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.recordingPen import RecordingPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from shapely import contains_xy
from shapely.geometry import Polygon, box
from shapely.geometry.polygon import orient
from shapely.ops import unary_union

HERE = os.path.dirname(os.path.realpath(__file__))
OUT = os.path.join(HERE, "shdntw-sakura", "ShdntwSakura-Regular.ttf")
DG_PATHS = ["/usr/share/fonts/TTF/DotGothic16-Regular.ttf",
            "/usr/share/fonts/truetype/dotgothic16/DotGothic16-Regular.ttf",
            "/usr/share/fonts/dotgothic16/DotGothic16-Regular.ttf",
            os.path.expanduser("~/.local/share/fonts/DotGothic16-Regular.ttf")]

NOTO_PATHS = ["/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
              "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"]
NOTO_JP_INDEX = {"NotoSansCJK-Regular.ttc": 0}       # index 0 of the collection is JP
UPM = 1000
U = 35            # one design unit (cap height = 20 units = 700)
H = 20
SB = 1.2          # side bearing, design units
SLIT = 0.8        # stencil slit
CJK_BOTTOM = -120  # the ideographic em box: -120 … 880

# ---------------------------------------------------------------- Latin design (units, y up, baseline 0)
def R(x0, y0, x1, y1):
    return box(x0, y0, x1, y1)


def P(*pts):
    return Polygon(pts)


def tl(x, y, c):
    return P((x, y), (x + c, y), (x, y - c))


def tr(x, y, c):
    return P((x, y), (x - c, y), (x, y - c))


def bl(x, y, c):
    return P((x, y), (x + c, y), (x, y + c))


def br(x, y, c):
    return P((x, y), (x - c, y), (x, y + c))


def slit(x, y0=0, y1=H):
    return R(x, y0 - 1, x + SLIT, y1 + 1)


def G(width, add, sub=()):
    shape = unary_union(add)
    if sub:
        shape = shape.difference(unary_union(list(sub)))
    return width, shape


def latin():
    S, C = 6, 5                # stem, chamfer (the bars sit at fixed heights per letter)
    g = {}
    W = 24
    full = R(0, 0, W, H)
    g["A"] = G(W, [full], [tl(0, H, 7), R(S, 12.5, W - S, 15), R(S, -1, W - S, 7.5)])
    g["B"] = G(W, [full], [tr(W, H, C), br(W, 0, C), R(S, 12.5, W - S, 15), R(S, 5, W - S, 7.5),
                           P((W + .1, 8.5), (W - 2.5, 10), (W + .1, 11.5)), slit(S)])
    g["C"] = G(W, [full], [tl(0, H, C), bl(0, 0, C), R(S, 5, W + 1, 15)])
    g["D"] = G(W, [full], [tr(W, H, 7), br(W, 0, 7), R(S, 5, W - S, 15), slit(S)])
    g["E"] = G(W, [full], [R(S, 12.5, W + 1, 15), R(S, 5, W + 1, 7.5), R(W - 3, 7.5, W + 1, 12.5), slit(S)])
    g["F"] = G(22, [R(0, 0, 22, H)], [R(S, 12.5, 23, 15), R(S, -1, 23, 7.5), R(19, 7.5, 23, 12.5), slit(S)])
    g["G"] = G(W, [full], [tl(0, H, C), bl(0, 0, C), R(S, 5, W - S, 15), R(W - S, 10, W + 1, 15)],)
    g["G"] = (W, unary_union([g["G"][1], R(12, 7.5, W - S, 10)]))
    g["H"] = G(W, [full], [R(S, 12.5, W - S, H + 1), R(S, -1, W - S, 7.5)])
    g["I"] = G(18, [R(0, 0, 18, H)], [R(-1, 5, 6, 15), R(12, 5, 19, 15)])
    g["J"] = G(22, [R(0, 0, 22, H)], [R(-1, 9, 22 - S, H + 1), R(S, 5, 22 - S, 9), bl(0, 0, C)])
    g["K"] = G(W, [full], [P((S, H + .1), (W - 8, H + .1), (S + 4.5, 12.5), (S, 12.5)),
                           P((S, -.1), (W - 8, -.1), (S + 4.5, 7.5), (S, 7.5)),
                           P((W + .1, 14), (S + 12.5, 10), (W + .1, 6)), slit(S)])
    g["L"] = G(22, [R(0, 0, 22, H)], [R(S, 5, 23, H + 1)])
    g["M"] = G(28, [R(0, 0, 28, H)], [tl(0, H, C), R(6, -1, 11, 15), R(17, -1, 22, 15)])
    g["N"] = G(W, [full], [P((S, -.1), (S, H - 8), (W - S - 8, -.1)), P((W - S, H + .1), (W - S, 8), (S + 8, H + .1))])
    g["O"] = G(W, [full], [tl(0, H, C), tr(W, H, C), bl(0, 0, C), br(W, 0, C), R(S, 5, W - S, 15)])
    g["P"] = G(W, [full], [tr(W, H, C), R(S, -1, W + 1, 7.5), R(S, 12.5, W - S, 15),
                           P((W + .1, 7.4), (W + .1, 11.5), (W - 4, 7.4)), slit(S)])
    g["Q"] = G(W, [full], [tl(0, H, C), tr(W, H, C), bl(0, 0, C), R(S, 5, W - S, 15),
                           R(W - S - SLIT, -1, W - S, 5)])
    g["R"] = G(W, [full], [tr(W, H, C), R(S, 12.5, W - S, 15), R(S, -1, W - S, 7.5),
                           P((W + .1, 9), (W - 2.5, 10), (W + .1, 11)), slit(S)])
    g["S"] = G(W, [full], [tl(0, H, C), br(W, 0, C), R(S, 12.5, W + 1, 15), R(-1, 5, W - S, 7.5)])
    g["T"] = G(W, [full], [R(-1, -1, 9, 15), R(15, -1, W + 1, 15)])
    g["U"] = G(W, [full], [R(S, 5, W - S, H + 1), bl(0, 0, C), br(W, 0, C), slit(W / 2 - SLIT / 2, -1, 5)])
    g["V"] = G(W, [full], [R(S, 7, W - S, H + 1), bl(0, 0, 8), br(W, 0, 8), slit(W / 2 - SLIT / 2, -1, 7)])
    g["W"] = G(30, [R(0, 0, 30, H)], [R(6, 5, 12, H + 1), R(18, 5, 24, H + 1), bl(0, 0, C), br(30, 0, C),
                                      slit(15 - SLIT / 2, -1, H + 1)])
    g["X"] = G(W, [full], [P((S, H + .1), (W - S, H + .1), (W / 2, 12.5)), P((S, -.1), (W - S, -.1), (W / 2, 7.5)),
                           P((-.1, 14), (W / 2 - 5, 10), (-.1, 6)), P((W + .1, 14), (W / 2 + 5, 10), (W + .1, 6))])
    g["Y"] = G(W, [full], [P((S, H + .1), (W - S, H + .1), (W / 2, 11)),
                           P((-.1, -.1), (9, -.1), (9, 8), (-.1, 13)), P((W + .1, -.1), (15, -.1), (15, 8), (W + .1, 13))])
    g["Z"] = G(W, [full], [P((-.1, 15), (W - 8, 15), (-.1, 7)), P((W + .1, 5), (8, 5), (W + .1, 13))])

    # digits
    g["0"] = G(W, [full], [tl(0, H, C), tr(W, H, C), bl(0, 0, C), br(W, 0, C),
                           P((S, 5), (W - S - 4.5, 5), (S, 13.5)), P((W - S, 15), (S + 4.5, 15), (W - S, 6.5))])
    g["1"] = G(12, [R(4, 0, 10, H), R(0, 14.5, 4, H)], [tl(0, H, 2.5)])
    g["2"] = G(W, [full], [tr(W, H, C), R(-1, 12.5, W - S, 15), R(S, 5, W + 1, 7.5)])
    g["3"] = G(W, [full], [tr(W, H, C), br(W, 0, C), R(-1, 12.5, W - S, 15), R(-1, 5, W - S, 7.5), R(-1, 7.4, 7, 12.6)])
    g["4"] = G(W, [full], [tl(0, H, 3), R(S, 12, W - S, H + 1), R(-1, -1, W - S, 7)])
    g["5"] = G(W, [full], [br(W, 0, C), R(S, 12.5, W + 1, 15), R(-1, 5, W - S, 7.5)])
    g["6"] = G(W, [full], [tl(0, H, C), br(W, 0, C), R(S, 12.5, W + 1, 15), R(S, 5, W - S, 7.5)])
    g["7"] = (W, unary_union([R(0, 15, W, H), P((W - 8, 15), (W, 15), (W, 13), (10, 0), (3, 0))]).difference(tl(0, H, 3)))
    g["8"] = G(W, [full], [tl(0, H, C), tr(W, H, C), bl(0, 0, C), br(W, 0, C), R(S, 12.5, W - S, 15), R(S, 5, W - S, 7.5),
                           P((-.1, 8.5), (2.5, 10), (-.1, 11.5)), P((W + .1, 8.5), (W - 2.5, 10), (W + .1, 11.5))])
    g["9"] = G(W, [full], [tl(0, H, C), br(W, 0, C), R(-1, 5, W - S, 7.5), R(S, 12.5, W - S, 15)])

    # punctuation and symbols
    g["."] = G(5, [R(0, 0, 5, 5)])
    g[","] = G(5, [R(0, 0, 5, 5), P((1, 0.1), (5, 0.1), (2, -4), (0, -4))])
    g[":"] = G(5, [R(0, 0, 5, 5), R(0, 10, 5, 15)])
    g[";"] = G(5, [R(0, 0, 5, 5), P((1, 0.1), (5, 0.1), (2, -4), (0, -4)), R(0, 10, 5, 15)])
    g["-"] = G(12, [R(0, 7.5, 12, 12.5)])
    g["‐"] = g["-"]
    g["–"] = G(16, [R(0, 7.5, 16, 12.5)])
    g["—"] = G(28, [R(0, 7.5, 28, 12.5)])
    g["+"] = G(14, [R(0, 7.5, 14, 12.5), R(4.5, 3, 9.5, 17)])
    g["="] = G(14, [R(0, 4, 14, 8.5), R(0, 11.5, 14, 16)])
    g["_"] = G(16, [R(0, 0, 16, 4)])
    g["/"] = G(14, [P((0, 0), (5, 0), (14, H), (9, H))])
    g["\\"] = G(14, [P((14, 0), (9, 0), (0, H), (5, H))])
    g["|"] = G(4, [R(0, -3, 4, 23)])
    g["!"] = G(5, [R(0, 6, 5, H), R(0, 0, 5, 4)])
    g["?"] = G(16, [R(0, 15, 16, H), R(11, 9, 16, H), R(5, 7, 16, 11), R(5, 0, 10, 4)], [tl(0, H, 4), br(16, 7, 3)])
    g['"'] = G(10, [R(0, 13, 4, H), R(6, 13, 10, H)])
    g["'"] = G(4, [R(0, 13, 4, H)])
    g["`"] = G(5, [P((0, H), (4, H), (5, 16), (2, 16))])
    g["("] = G(8, [R(0, -2, 8, 22)], [R(4, 2, 9, 18), tl(0, 22, 4), bl(0, -2, 4)])
    g[")"] = G(8, [R(0, -2, 8, 22)], [R(-1, 2, 4, 18), tr(8, 22, 4), br(8, -2, 4)])
    g["["] = G(8, [R(0, -2, 8, 22)], [R(4, 2, 9, 18)])
    g["]"] = G(8, [R(0, -2, 8, 22)], [R(-1, 2, 4, 18)])
    g["{"] = G(11, [R(3, -2, 11, 22), R(0, 8, 3, 12)], [R(7, 2, 12, 18)])
    g["}"] = G(11, [R(0, -2, 8, 22), R(8, 8, 11, 12)], [R(-1, 2, 4, 18)])
    g["<"] = G(14, [P((14, H), (0, 12), (0, 8), (14, 0), (14, 5.5), (6, 10), (14, 14.5))])
    g[">"] = G(14, [P((0, H), (14, 12), (14, 8), (0, 0), (0, 5.5), (8, 10), (0, 14.5))])
    g["^"] = G(14, [P((0, 13), (7, H), (14, 13), (10, 13), (7, 16), (4, 13))])
    g["~"] = G(16, [P((0, 9), (5, 13), (11, 9), (16, 13), (16, 10), (11, 6), (5, 10), (0, 6))])
    g["#"] = G(20, [R(0, 5, 20, 8), R(0, 12, 20, 15), R(4, 0, 8, H), R(12, 0, 16, H)])
    g["%"] = G(18, [R(0, 14, 5, H), P((0, 0), (5, 0), (18, H), (13, H)), R(13, 0, 18, 6)])
    g["*"] = G(12, [P((0, 11), (3, 11), (12, H), (9, H)), P((9, 11), (12, 11), (3, H), (0, H))])
    g["×"] = G(12, [P((0, 4), (3, 4), (12, 15), (9, 15)), P((9, 4), (12, 4), (3, 15), (0, 15))])
    g["·"] = G(4, [R(0, 8, 4, 12)])
    g["@"] = G(W, [full], [tl(0, H, C), tr(W, H, C), bl(0, 0, C), R(4, 4, W - 4, 16), R(W - 4, -1, W + 1, 4.5)])
    g["@"] = (W, unary_union([g["@"][1], R(9, 8, W - 4, 12), R(W - 4, 4, W, 6)]))
    g["&"] = G(22, [R(0, 0, 22, 12), R(3, 12, 17, H)], [bl(0, 0, 4), R(5, 4, 17, 8), R(8, 15, 12, 17),
                                                         tl(3, H, 3), tr(17, H, 3), R(17, 12, 23, 21)])
    sw, sh = g["S"]
    g["$"] = (sw, unary_union([sh, R(sw / 2 - 1.5, -3, sw / 2 + 1.5, H + 3)]))
    yw, yh = g["Y"]
    g["¥"] = (yw, unary_union([yh, R(4, 3.5, 20, 5.5), R(4, 6.5, 20, 8.5)]))
    g["£"] = G(22, [R(4, 0, 10, H), R(4, 15, 20, H), R(0, 7.5, 16, 11), R(0, 0, 22, 5)], [tl(4, H, 3)])
    g["¢"] = G(22, [R(0, 0, 22, H)], [tl(0, H, C), bl(0, 0, C), R(S, 5, 23, 15)])
    g["¢"] = (22, unary_union([g["¢"][1], R(9.5, -3, 12.5, H + 3)]))
    g["€"] = G(W, [full], [tl(0, H, C), bl(0, 0, C), R(S, 5, W + 1, 15)])
    g["€"] = (W, unary_union([g["€"][1], R(-2, 8.5, 16, 11.5)]))
    g["…"] = G(23, [R(0, 0, 5, 5), R(9, 0, 14, 5), R(18, 0, 23, 5)])
    for a, b in (("‘", "'"), ("’", "'"), ("“", '"'), ("”", '"')):
        g[a] = g[b]
    for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ":
        g[c.lower()] = g[c]
    accented(g)
    g[" "] = (10, None)
    g[" "] = g[" "]
    return g


def accented(g):
    """À É Ñ Ü Č Ł… : the base capital plus a blocky mark (Latin-1 and Latin Extended-A)."""
    import unicodedata

    def mark(m, c):
        return {
            "\u0300": P((c - 3.5, 26), (c - 0.5, 26), (c + 2.5, 22), (c - 0.5, 22)),
            "\u0301": P((c + 3.5, 26), (c + 0.5, 26), (c - 2.5, 22), (c + 0.5, 22)),
            "\u0302": P((c - 5, 22), (c - 1.5, 26), (c + 1.5, 26), (c + 5, 22), (c + 2, 22), (c, 24), (c - 2, 22)),
            "\u030c": P((c - 5, 26), (c - 1.5, 22), (c + 1.5, 22), (c + 5, 26), (c + 2, 26), (c, 24), (c - 2, 26)),
            "\u0303": unary_union([R(c - 5, 22, c - 2, 25), R(c - 2, 24, c + 2, 26), R(c + 2, 23, c + 5, 26), R(c - 2, 22, c - 0.5, 24.1)]),
            "\u0308": unary_union([R(c - 5, 22, c - 1.5, 25.5), R(c + 1.5, 22, c + 5, 25.5)]),
            "\u030a": R(c - 3.5, 21.5, c + 3.5, 27).difference(R(c - 1.5, 23, c + 1.5, 25.5)),
            "\u0304": R(c - 5, 22, c + 5, 24.5),
            "\u0306": R(c - 4.5, 22, c + 4.5, 26).difference(R(c - 2, 24, c + 2, 27)),
            "\u0307": R(c - 2, 22, c + 2, 25.5),
            "\u030b": unary_union([P((c + 0.5, 26), (c + 3, 26), (c + 0.5, 22), (c - 1.5, 22)),
                                    P((c + 5.5, 26), (c + 8, 26), (c + 5.5, 22), (c + 3.5, 22))]),
            "\u0327": unary_union([R(c - 1.5, -4.5, c + 1.5, 0.1), R(c - 1.5, -4.5, c + 3.5, -2.8)]),
            "\u0328": unary_union([R(c + 4, -4.5, c + 7, 0.1), R(c + 4, -4.5, c + 9, -2.8)]),
        }.get(m)
    for cp in list(range(0xC0, 0x180)):
        ch = chr(cp)
        if ch in g:
            continue
        d = unicodedata.normalize("NFD", ch)
        base = d[0].upper()
        if base not in g or len(d) < 2 or g[base][1] is None:
            continue
        w, shape = g[base]
        if base == "I":
            w, shape = g["I"]
        marks = [mark(m, w / 2) for m in d[1:]]
        if any(m is None for m in marks):
            continue
        if base == "L" and d[1] == "\u0301":           # Ĺ: the mark sits over the stem
            marks = [mark("\u0301", 4)]
        g[ch] = (w, unary_union([shape, *marks]))
    # the few that don't decompose
    g["\u0141"] = g["\u0142"] = (22, unary_union([g["L"][1], P((0, 6), (11, 13), (11, 16.5), (0, 9.5))]))
    g["\u00d8"] = g["\u00f8"] = (24, unary_union([g["O"][1], P((2, -1.5), (5, -1.5), (22, 21.5), (19, 21.5))]))
    g["\u0110"] = g["\u0111"] = g["\u00d0"] = g["\u00f0"] = (24, unary_union([g["D"][1], R(-2, 8.5, 9, 11.5)]))
    g["\u00df"] = g["B"]


# ---------------------------------------------------------------- Japanese from DotGothic16
def dot_bitmap(glyphset, name):
    """The 16×16 dots of one DotGothic16 glyph (rows bottom→top). Dots are 72-unit squares on a 61.75 pitch."""
    pen = RecordingPen()
    glyphset[name].draw(pen)
    rings, cur = [], []
    for op, args in pen.value:
        if op == "moveTo":
            cur = [args[0]]
        elif op == "lineTo":
            cur.append(args[0])
        elif op in ("closePath", "endPath"):
            if len(cur) >= 3:
                rings.append(Polygon(cur).buffer(0))
            cur = []
        else:                       # curves: not in DotGothic16, approximate by the end point
            cur.append(args[-1])
    if not rings:
        return None
    # even-odd: holes are inner rings
    shape = None
    for r in sorted(rings, key=lambda p: -p.area):
        shape = r if shape is None else (shape.difference(r) if shape.contains(r) else shape.union(r))
    bm = []
    for k in range(16):
        y = -89 + 61.75 * k + 36
        xs = [31 + 61.75 * i + 36 for i in range(16)]
        bm.append([bool(v) for v in contains_xy(shape, xs, [y] * 16)])
    return bm


def chamfer(poly, c):
    """Cut every convex corner of a rectilinear polygon by c (if both edges are long enough)."""
    poly = orient(poly, 1.0)

    def ring(coords, hole):
        pts = list(coords)[:-1]
        n = len(pts)
        out = []
        for i in range(n):
            p0, p1, p2 = pts[i - 1], pts[i], pts[(i + 1) % n]
            ax, ay = p1[0] - p0[0], p1[1] - p0[1]
            bx, by = p2[0] - p1[0], p2[1] - p1[1]
            la, lb = abs(ax) + abs(ay), abs(bx) + abs(by)
            cross = ax * by - ay * bx
            if cross > 0 and la >= 2 * c and lb >= 2 * c:
                out.append((p1[0] - ax / la * c, p1[1] - ay / la * c))
                out.append((p1[0] + bx / lb * c, p1[1] + by / lb * c))
            else:
                out.append(p1)
        return out
    return Polygon(ring(poly.exterior.coords, False), [ring(h.coords, True) for h in poly.interiors])


def heavy(bm):
    """16×16 dots → 32×32 half-dots, made heavy, as one chamfered shape.

    Strokes grow right and down: one half-dot always, a second half-dot only where it doesn't run into
    the next stroke. So strokes are 1.5–2 dots (heavy, like the Latin) and no counter ever closes."""
    N = 34                                       # half-dot grid plus room to grow (index 0 = below row 0)

    def get(g, k, i):
        return 0 <= k < N and 0 <= i < N and g[k][i]
    g = [[False] * N for _ in range(N)]
    for k in range(32):
        for i in range(32):
            g[k + 2][i] = bm[k // 2][i // 2]    # rows shifted up two: room to grow downward
    # pass 1: half a dot right + down, always
    g = [[g[k][i] or get(g, k, i - 1) for i in range(N)] for k in range(N)]
    g = [[g[k][i] or get(g, k + 1, i) for i in range(N)] for k in range(N)]
    # pass 2: another half dot, but never into the last half-dot of a gap
    g = [[g[k][i] or (get(g, k, i - 1) and not get(g, k, i + 1)) for i in range(N)] for k in range(N)]
    g = [[g[k][i] or (get(g, k + 1, i) and not get(g, k - 1, i)) for i in range(N)] for k in range(N)]
    th = g
    q = 1000 / 32
    boxes = []
    for k, row in enumerate(th):
        i = 0
        while i < len(row):
            if row[i]:
                j = i
                while j < len(row) and row[j]:
                    j += 1
                y0 = CJK_BOTTOM + (k - 2) * q          # th rows start two half-dots below row 0
                boxes.append(box(i * q, y0, j * q, y0 + q))
                i = j
            else:
                i += 1
    if not boxes:
        return None
    shape = unary_union(boxes).simplify(0.01)
    polys = list(shape.geoms) if shape.geom_type == "MultiPolygon" else [shape]
    return unary_union([chamfer(p, q * 0.42) for p in polys])


# ---------------------------------------------------------------- font assembly
def draw(shape, scale=1.0, dx=0.0):
    pen = TTGlyphPen(None)
    if shape is not None and not shape.is_empty:
        polys = list(shape.geoms) if shape.geom_type in ("MultiPolygon", "GeometryCollection") else [shape]
        for p in polys:
            if p.geom_type != "Polygon" or p.is_empty:
                continue
            p = orient(p, -1.0)                  # TrueType: outer contours clockwise
            for r in [p.exterior, *p.interiors]:
                pts = []
                for x, y in list(r.coords)[:-1]:
                    pt = (round(x * scale + dx), round(y * scale))
                    if not pts or pts[-1] != pt:
                        pts.append(pt)
                if len(pts) > 1 and pts[0] == pts[-1]:
                    pts.pop()
                if len(pts) < 3:
                    continue
                pen.moveTo(pts[0])
                for pt in pts[1:]:
                    pen.lineTo(pt)
                pen.closePath()
    return pen.glyph()


CJK_RANGES = [(0x2190, 0x21FF), (0x2500, 0x257F), (0x25A0, 0x25FF), (0x2600, 0x26FF), (0x3000, 0x303F),
              (0x3040, 0x309F), (0x30A0, 0x30FF), (0x31F0, 0x31FF), (0x4E00, 0x9FFF), (0xF900, 0xFAFF),
              (0xFF01, 0xFF60), (0xFF61, 0xFF9F), (0xFFE0, 0xFFEF), (0x2460, 0x24FF), (0x3200, 0x33FF)]


class Glyphs:
    """The glyph order, outlines, metrics and character map the font is built from."""

    def __init__(self):
        self.order, self.glyphs, self.metrics, self.cmap = [], {}, {}, {}

    def add(self, name, glyph, advance, lsb=0, codepoint=None):
        self.order.append(name)
        self.glyphs[name] = glyph
        self.metrics[name] = (advance, lsb)
        if codepoint is not None:
            self.cmap[codepoint] = name

    def add_heavy(self, cp, shape, full_width):
        """A glyph in the heavy-dot style at code point cp (half or full width)."""
        self.add(f"uni{cp:04X}" if cp <= 0xFFFF else f"u{cp:05X}", draw(shape), 1000 if full_width else 500, 0, cp)


def main():
    dg_path = sys.argv[1] if len(sys.argv) > 1 else next((p for p in DG_PATHS if os.path.exists(p)), None)
    if not dg_path:
        sys.exit("DotGothic16 not found: give its path (fonts-dotgothic16 / ttf-dotgothic16)")
    g = Glyphs()
    nd = R(1, 0, 15, H).difference(R(4, 3, 12, H - 3))
    g.add(".notdef", draw(nd, U, SB * U), round((16 + 2 * SB) * U), round(SB * U))

    # Latin: one glyph per distinct shape, several code points can share it
    seen = {}
    for ch, (w, shape) in latin().items():
        key = id(shape) if shape is not None else ("space", w)
        if key in seen:
            g.cmap[ord(ch)] = seen[key]
            continue
        name = f"uni{ord(ch):04X}"
        seen[key] = name
        g.add(name, draw(shape, U, SB * U), round((w + 2 * SB) * U),
              round(SB * U) if shape is not None else 0, ord(ch))

    dg = TTFont(dg_path)
    dcm, dgs = dg.getBestCmap(), dg.getGlyphSet()
    done = 0
    for lo, hi in CJK_RANGES:
        for cp in range(lo, hi + 1):
            if cp in g.cmap or cp not in dcm:
                continue
            if cp == 0x3000:                      # ideographic space
                shape = None
            else:
                bm = dot_bitmap(dgs, dcm[cp])
                if bm is None:
                    continue
                shape = heavy(bm)
            g.add_heavy(cp, shape, dg["hmtx"][dcm[cp]][0] >= 900)
            done += 1
    # everything else DotGothic16 has (Greek and Cyrillic of JIS, maths, letterlike, radicals,
    # vertical forms, the rest of Latin-1/Extended): same heavy conversion, so the JIS set is complete
    for cp in sorted(dcm):
        if cp < 0xA0 or cp in g.cmap:
            continue
        bm = dot_bitmap(dgs, dcm[cp])
        g.add_heavy(cp, heavy(bm) if bm else None, dg["hmtx"][dcm[cp]][0] >= 900)
        done += 1
    # JIS X 0208 characters DotGothic16 lacks (牙): drawn from Noto Sans CJK JP (OFL-1.1) at 16 px,
    # then the same heavy conversion
    jis = set()
    for a in range(0xA1, 0xFF):
        for b in range(0xA1, 0xFF):
            try:
                jis.add(ord(bytes([a, b]).decode("euc_jp")))
            except UnicodeDecodeError:
                pass
    gaps = sorted(c for c in jis if c not in g.cmap)
    noto = next((p for p in NOTO_PATHS if os.path.exists(p)), None)
    if gaps and noto:
        from PIL import Image, ImageDraw, ImageFont
        nf = ImageFont.truetype(noto, 16, index=NOTO_JP_INDEX.get(os.path.basename(noto), 0))
        for cp in gaps:
            im = Image.new("L", (16, 16), 0)
            ImageDraw.Draw(im).text((0, -5), chr(cp), font=nf, fill=255)
            bm = [[im.getpixel((i, 15 - k)) > 140 for i in range(16)] for k in range(16)]
            g.add_heavy(cp, heavy(bm), True)
            done += 1
        print("from Noto Sans CJK JP:", "".join(chr(c) for c in gaps))
    print(f"latin {len(seen)} glyphs · japanese + rest {done} glyphs")

    fb = FontBuilder(UPM, isTTF=True)
    fb.setupGlyphOrder(g.order)
    fb.setupCharacterMap(g.cmap)
    fb.setupGlyf(g.glyphs)
    fb.setupHorizontalMetrics(g.metrics)
    fb.setupHorizontalHeader(ascent=920, descent=-200)
    fb.setupNameTable({
        "familyName": "shdntw sakura",
        "styleName": "Regular",
        "uniqueFontIdentifier": "shdntw sakura Regular 1.000",
        "fullName": "shdntw sakura Regular",
        "psName": "shdntwSakura-Regular",
        "version": "Version 1.000",
        "copyright": "Latin: shdntw//sakura. Japanese derived from DotGothic16, "
                     "Copyright 2020 The DotGothic16 Project Authors (https://github.com/fontworks-fonts/DotGothic16)",
        "licenseDescription": "This Font Software is licensed under the SIL Open Font License, Version 1.1.",
        "licenseInfoURL": "https://openfontlicense.org",
        "designer": "shdntw//sakura",
        "description": "Heavy chamfered stencil display face, Latin + Japanese (kana, JIS level 1+2 kanji).",
    })
    fb.setupOS2(sTypoAscender=880, sTypoDescender=-120, sTypoLineGap=0, usWinAscent=1000, usWinDescent=220,
                sxHeight=700, sCapHeight=700, achVendID="SHDN", fsType=0, usWeightClass=800,
                ulCodePageRange1=(1 << 0) | (1 << 17))      # Latin 1 + JIS/Japan
    fb.setupPost(isFixedPitch=0)
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    fb.save(OUT)
    print(OUT, os.path.getsize(OUT) // 1024, "KiB")


if __name__ == "__main__":
    main()
