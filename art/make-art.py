#!/usr/bin/env python3
"""Draws the shdntw//sakura artwork that is generated rather than hand-made (SVG, rendered at install):

  art/login/login.svg                 the login screen picture (ReGreet), 1920×1080
  art/wallpapers/shadow-kanji.svg     a giant blocky 桜 with prism offset outlines
  art/wallpapers/shadow-stencil.svg   wordmark rows as a texture, one row lit, a glass band across
  art/wallpapers/shadow-specimen.svg  the typeface as a poster: Latin + katakana + kanji
  art/wallpapers/shadow-gulag.svg     off to the gulag: an agouti bun in an ushanka, dewlap visible

  python3 art/make-art.py        (the text uses the "shdntw sakura" face: install it before rendering)
"""
import math
import os
import random

HERE = os.path.dirname(os.path.realpath(__file__))
VOID, SURF, LINE, EDGE, DIM, FG = "#141414", "#1A1A1A", "#2C2C2C", "#3D3D3D", "#8E8E8A", "#ECECE8"
EMBER, PINK, GREEN, CYAN, AMBER = "#E8491D", "#FF2E88", "#2EE86B", "#22E5F0", "#FFB31A"
PRISM = [PINK, GREEN, CYAN, AMBER]
FACE = 'font-family="shdntw sakura, JetBrains Mono, monospace"'
MONO = 'font-family="JetBrains Mono, monospace"'


def head(w, h):
    return [f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">',
            '<defs>'
            '<radialGradient id="vig" cx="50%" cy="48%" r="75%"><stop offset="0" stop-color="#1c1c1c"/>'
            '<stop offset="1" stop-color="#0d0d0d"/></radialGradient>'
            '<filter id="glow" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="12"/></filter>'
            '<filter id="soft" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="40"/></filter>'
            '</defs>',
            f'<rect width="{w}" height="{h}" fill="url(#vig)"/>']


def scratches(o, w, h, n, seed):
    rnd = random.Random(seed)
    o.append(f'<g stroke="{FG}" stroke-opacity="0.035" fill="none">')
    for _ in range(n):
        x, y = rnd.uniform(0, w), rnd.uniform(0, h)
        a = rnd.uniform(-.6, .6) + (math.pi / 4 if rnd.random() < .5 else -math.pi / 5)
        L = rnd.uniform(30, 190)
        x2, y2 = x + L * math.cos(a), y + L * math.sin(a)
        o.append(f'<path d="M{x:.0f} {y:.0f} Q{(x + x2) / 2 + rnd.uniform(-18, 18):.0f} '
                 f'{(y + y2) / 2 + rnd.uniform(-18, 18):.0f} {x2:.0f} {y2:.0f}"/>')
    o.append('</g>')


def header(o, w, left, mid, right, y=89, pad=120, size=15):
    o.append(f'<g {MONO} font-size="{size}" letter-spacing="5" fill="{DIM}">'
             f'<rect x="{pad}" y="{y - 19}" width="24" height="24" fill="{EMBER}"/>'
             f'<text x="{pad + 40}" y="{y}" fill="{FG}">{left}</text>'
             f'<text x="{w / 2}" y="{y}" text-anchor="middle">{mid}</text>'
             f'<text x="{w - pad}" y="{y}" text-anchor="end">{right}</text></g>')
    o.append(f'<rect x="{pad}" y="{y + 31}" width="{w - 2 * pad}" height="1" fill="{LINE}"/>')


def ticks(o, w, h, pad=120, labels=True):
    o.append(f'<rect x="{pad}" y="{h - 110}" width="{w - 2 * pad}" height="1" fill="{LINE}"/>')
    o.append(f'<g {MONO} font-size="14" letter-spacing="3">')
    for i, c in enumerate(PRISM + [EMBER, GREEN]):
        x = pad + i * ((w - 2 * pad) // 6)
        o.append(f'<rect x="{x}" y="{h - 100}" width="3" height="40" fill="{c}"/>')
        if labels:
            o.append(f'<text x="{x + 14}" y="{h - 74}" fill="{c}">0{i + 1}</text>')
    o.append('</g>')


def panels(o, bx, top, bot, pw=360, sk=70, dx=120, opacity=.2):
    for i, c in enumerate(PRISM):
        o.append(f'<ellipse cx="{bx + i * dx + 190}" cy="{bot + 20}" rx="220" ry="46" fill="{c}" opacity=".2" filter="url(#soft)"/>')
    for i, c in enumerate(PRISM):
        x = bx + i * dx
        tl, tr, br, bl = (x, top + 40 - i * 6), (x + pw - sk, top - 14 - i * 6), (x + pw, bot - 8), (x + sk, bot)
        pts = " ".join(f"{a:.0f},{b:.0f}" for a, b in (tl, tr, br, bl))
        o.append(f'<polygon points="{pts}" fill="{c}" fill-opacity="{opacity}"/><polygon points="{pts}" fill="{VOID}" fill-opacity=".4"/>')
        o.append(f'<line x1="{tl[0]}" y1="{tl[1]}" x2="{bl[0]}" y2="{bl[1]}" stroke="{c}" stroke-width="16" opacity=".5" filter="url(#glow)"/>')
        o.append(f'<line x1="{tl[0]}" y1="{tl[1]}" x2="{bl[0]}" y2="{bl[1]}" stroke="{c}" stroke-width="5"/>')
        o.append(f'<line x1="{tl[0]}" y1="{tl[1]}" x2="{tr[0]}" y2="{tr[1]}" stroke="{c}" stroke-opacity=".7" stroke-width="2"/>')


def save(path, o):
    o.append('</svg>')
    path = os.path.join(HERE, path)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write("\n".join(o))
    print(path)


# ---------------------------------------------------------------- login (ReGreet sits in the middle)
def login():
    W, H = 1920, 1080
    o = head(W, H)
    o.append('<!-- shdntw//sakura login picture. The ReGreet box sits in the centre: keep it calm there. -->')
    scratches(o, W, H, 240, 21)
    # a huge faint 桜 behind the login box
    o.append(f'<text x="{W / 2}" y="{H / 2 + 260}" text-anchor="middle" font-size="720" fill="{EMBER}" fill-opacity=".05" {FACE}>桜</text>')
    header(o, W, "shdntw//sakura", "ログイン LOGIN // AUTHORIZED ACCESS ONLY", "EDITION 2026")
    # left: the wordmark stack, small
    o.append(f'<g {FACE} font-size="64" letter-spacing="2">'
             f'<text x="120" y="290" fill="{FG}">SHDNTW</text>'
             f'<text x="120" y="370" fill="{EMBER}">SAKURA</text>'
             f'<text x="120" y="450" fill="none" stroke="{FG}" stroke-opacity=".45" stroke-width="1.5">SAKURA</text></g>')
    o.append(f'<g {MONO} font-size="13" letter-spacing="3" fill="{DIM}"><text x="120" y="520">HOST   ARCH LINUX</text>'
             f'<text x="120" y="544">SEAT   SEAT0 // VT1</text><text x="120" y="568">SESSION NIRI · OR 端 TERMINAL</text></g>')
    # right: the glass panels
    panels(o, 1420, 210, 880, pw=300, dx=95)
    # frame for the login box (subtle corner brackets around the middle)
    cx, cy, bw, bh = W / 2, H / 2 + 10, 520, 420
    x0, y0, x1, y1 = cx - bw / 2, cy - bh / 2, cx + bw / 2, cy + bh / 2
    for (x, y, dx_, dy_) in ((x0, y0, 1, 1), (x1, y0, -1, 1), (x0, y1, 1, -1), (x1, y1, -1, -1)):
        o.append(f'<path d="M{x} {y + 34 * dy_} L{x} {y} L{x + 34 * dx_} {y}" fill="none" stroke="{EMBER}" stroke-width="3"/>')
    ticks(o, W, H)
    o.append(f'<text x="{W / 2}" y="{H - 34}" text-anchor="middle" {MONO} font-size="13" letter-spacing="3" fill="{DIM}">'
             'F12 POWER · TAB NEXT FIELD · ↵ SIGN IN</text>')
    save("login/login.svg", o)


# ---------------------------------------------------------------- wallpaper: giant kanji
def kanji():
    W, H = 2560, 1600
    o = head(W, H)
    scratches(o, W, H, 300, 7)
    header(o, W, "shdntw//sakura", "桜 SAKURA // 夜", "EDITION 2026", y=110, pad=160, size=20)
    # prism offset outlines, then the solid ember glyph
    big = 1250
    for i, c in enumerate(PRISM):
        d = (4 - i) * 16
        o.append(f'<text x="{1260 + d}" y="{1300 + d}" font-size="{big}" fill="none" stroke="{c}" stroke-width="3" stroke-opacity=".75" {FACE}>桜</text>')
    o.append(f'<text x="1260" y="1300" font-size="{big}" fill="{EMBER}" {FACE}>桜</text>')
    # left column: reading + meaning, wordmark
    o.append(f'<g {FACE} letter-spacing="3"><text x="160" y="520" font-size="120" fill="{FG}">SAKURA</text>'
             f'<text x="160" y="640" font-size="120" fill="none" stroke="{FG}" stroke-opacity=".5" stroke-width="2">さくら</text></g>')
    o.append(f'<g {MONO} font-size="22" letter-spacing="6" fill="{DIM}"><text x="160" y="740">桜 · U+685C · 10 STROKES</text>'
             f'<text x="160" y="780">CHERRY BLOSSOM // NIGHT EDITION</text></g>')
    for i, c in enumerate(PRISM):
        o.append(f'<rect x="{160 + i * 64}" y="820" width="48" height="8" fill="{c}"/>')
    save("wallpapers/shadow-kanji.svg", o)


# ---------------------------------------------------------------- wallpaper: stencil rows
def stencil():
    W, H = 2560, 1600
    o = head(W, H)
    rows, size = 13, 104
    for r in range(rows):
        y = 150 + r * 112
        shift = -(r * 173) % 900
        lit = r == 7
        attrs = (f'fill="{EMBER}"' if lit else
                 f'fill="none" stroke="{FG}" stroke-opacity="{.05 + .02 * (r % 3)}" stroke-width="1.5"')
        o.append(f'<text x="{-shift}" y="{y}" font-size="{size}" letter-spacing="6" {attrs} {FACE}>'
                 + "SHDNTW//SAKURA  " * 4 + '</text>')
    # a tilted glass band across the rows
    for i, c in enumerate(PRISM):
        x = 1500 + i * 140
        o.append(f'<polygon points="{x},-40 {x + 220},-40 {x - 300},{H + 40} {x - 520},{H + 40}" fill="{c}" fill-opacity=".10"/>')
        o.append(f'<line x1="{x}" y1="-40" x2="{x - 520}" y2="{H + 40}" stroke="{c}" stroke-width="14" opacity=".35" filter="url(#glow)"/>')
        o.append(f'<line x1="{x}" y1="-40" x2="{x - 520}" y2="{H + 40}" stroke="{c}" stroke-width="4"/>')
    o.append(f'<rect x="0" y="{H - 200}" width="{W}" height="200" fill="{VOID}" fill-opacity=".85"/>')
    header(o, W, "shdntw//sakura", "STENCIL // 型", "MADE ONCE.", y=H - 120, pad=160, size=20)
    save("wallpapers/shadow-stencil.svg", o)


# ---------------------------------------------------------------- wallpaper: type specimen poster
def specimen():
    W, H = 2560, 1600
    o = head(W, H)
    scratches(o, W, H, 200, 33)
    header(o, W, "shdntw//sakura", "書体 TYPEFACE // SPECIMEN", "OFL-1.1", y=110, pad=160, size=20)
    o.append(f'<text x="150" y="760" font-size="560" fill="{FG}" {FACE}>Aa</text>')
    o.append(f'<text x="150" y="760" font-size="560" fill="none" stroke="{EMBER}" stroke-width="3" transform="translate(26 26)" {FACE}>Aa</text>')
    o.append(f'<g {FACE} font-size="72" letter-spacing="4">'
             f'<text x="1380" y="330" fill="{FG}">ABCDEFGHIJKLM</text>'
             f'<text x="1380" y="430" fill="{FG}">NOPQRSTUVWXYZ</text>'
             f'<text x="1380" y="530" fill="{EMBER}">0123456789</text>'
             f'<text x="1380" y="640" fill="{FG}">あいうえお</text>'
             f'<text x="1380" y="750" fill="{FG}">アイウエオ</text>'
             f'<text x="1380" y="860" fill="{EMBER}">桜影夜修理</text></g>')
    o.append(f'<g {MONO} font-size="22" letter-spacing="6" fill="{DIM}"><text x="160" y="900">SHDNTW SAKURA — DISPLAY</text>'
             f'<text x="160" y="940">LATIN · KANA · 6,700 KANJI · CHAMFERED STENCIL</text></g>')
    for i, c in enumerate(PRISM):
        o.append(f'<rect x="{160 + i * 300}" y="1040" width="280" height="190" fill="{c}" fill-opacity=".14"/>'
                 f'<rect x="{160 + i * 300}" y="1040" width="5" height="190" fill="{c}"/>'
                 f'<text x="{190 + i * 300}" y="1150" font-size="64" fill="{c}" {FACE}>{"影桜夜光"[i]}</text>'
                 f'<text x="{270 + i * 300}" y="1150" font-size="22" letter-spacing="4" fill="{DIM}" {MONO}>{c}</text>')
    ticks(o, W, H, pad=160)
    save("wallpapers/shadow-specimen.svg", o)


# ---------------------------------------------------------------- wallpaper: off to the gulag
def fur(o, clip, box, n, seed, cols, lmin=10, lmax=26, down=1.3, width=2.4, op=.85):
    """Short fur strokes inside a clip path, flowing down and outwards from the box's top centre."""
    rnd = random.Random(seed)
    x0, y0, x1, y1 = box
    cx = (x0 + x1) / 2
    o.append(f'<g clip-path="url(#{clip})" stroke-linecap="round" fill="none" stroke-width="{width}" stroke-opacity="{op}">')
    for _ in range(n):
        x, y = rnd.uniform(x0, x1), rnd.uniform(y0, y1)
        a = math.atan2(down, (x - cx) / max(1, (x1 - x0) / 2) * 0.9) + rnd.uniform(-.35, .35)
        L = rnd.uniform(lmin, lmax)
        o.append(f'<path d="M{x:.0f} {y:.0f} l{L * math.cos(a):.1f} {L * math.sin(a):.1f}" stroke="{rnd.choice(cols)}"/>')
    o.append('</g>')


def gulag():
    W, H = 2560, 1600
    o = head(W, H)
    o.append('<!-- off to the gulag: one agouti bun in an ushanka, dewlap and all -->')
    o.append('<defs>'
             '<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0c1016"/>'
             '<stop offset=".62" stop-color="#1b2028"/><stop offset="1" stop-color="#262b33"/></linearGradient>'
             '<linearGradient id="snow" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#c9ced6"/>'
             '<stop offset="1" stop-color="#8d939c"/></linearGradient>'
             '<radialGradient id="dew" cx="50%" cy="35%" r="70%"><stop offset="0" stop-color="#b8976a"/>'
             '<stop offset=".7" stop-color="#8a6a45"/><stop offset="1" stop-color="#5e4429"/></radialGradient>'
             '<radialGradient id="cheek" cx="50%" cy="40%" r="65%"><stop offset="0" stop-color="#8a6a46"/>'
             '<stop offset="1" stop-color="#4a3522"/></radialGradient>'
             '<radialGradient id="lamp" cx="50%" cy="50%" r="50%"><stop offset="0" stop-color="#FFB31A" stop-opacity=".55"/>'
             '<stop offset="1" stop-color="#FFB31A" stop-opacity="0"/></radialGradient>'
             '<clipPath id="cBody"><ellipse cx="1700" cy="1050" rx="520" ry="285"/></clipPath>'
             '<clipPath id="cHead"><ellipse cx="1700" cy="905" rx="300" ry="265"/></clipPath>'
             '<clipPath id="cDew"><path d="M1450 1205 C1450 1140 1560 1130 1700 1130 C1840 1130 1950 1140 1950 1205 C1950 1285 1830 1310 1700 1310 C1570 1310 1450 1285 1450 1205 Z"/></clipPath>'
             '<clipPath id="cCrown"><path d="M1440 740 C1440 560 1560 505 1700 505 C1840 505 1960 560 1960 740 Z"/></clipPath>'
             '<clipPath id="cBrim"><rect x="1430" y="690" width="540" height="120" rx="58"/></clipPath>'
             '<clipPath id="cFlapL"><path d="M1418 730 L1508 730 L1500 1000 Q1462 1040 1424 1000 Z"/></clipPath>'
             '<clipPath id="cFlapR"><path d="M1892 730 L1982 730 L1976 1000 Q1938 1040 1900 1000 Z"/></clipPath>'
             '</defs>')
    o.append(f'<rect width="{W}" height="{H}" fill="url(#sky)"/>')
    scratches(o, W, H, 160, 77)
    # far camp: watchtower with a lamp, two barracks
    o.append('<g fill="#11151b"><g transform="translate(2110 0)">'
             '<rect x="250" y="700" width="16" height="420"/><rect x="380" y="700" width="16" height="420"/>'
             '<path d="M250 760 L396 900 M396 760 L250 900 M250 900 L396 1040 M396 900 L250 1040" stroke="#11151b" stroke-width="9"/>'
             '<rect x="222" y="610" width="202" height="96"/><path d="M200 612 L323 540 L446 612 Z"/></g>'
             '<rect x="560" y="1000" width="430" height="140"/><path d="M545 1004 L775 930 L1005 1004 Z"/>'
             '<rect x="1060" y="1030" width="300" height="110"/><path d="M1048 1034 L1210 975 L1372 1034 Z"/></g>')
    o.append('<circle cx="2433" cy="660" r="190" fill="url(#lamp)"/>'
             '<path d="M2433 670 L1900 1250 L2560 1250 Z" fill="#FFB31A" fill-opacity=".05"/>'
             '<rect x="2410" y="640" width="46" height="34" fill="#FFB31A" fill-opacity=".85"/>')
    for x in (600, 680, 760, 860, 1100, 1180, 1280):
        o.append(f'<rect x="{x}" y="1060" width="26" height="22" fill="{AMBER}" fill-opacity=".55"/>')
    # snow ground
    o.append(f'<path d="M0 1150 Q640 1110 1280 1150 T2560 1140 L2560 {H} L0 {H} Z" fill="url(#snow)"/>')
    o.append(f'<path d="M0 1150 Q640 1110 1280 1150 T2560 1140" fill="none" stroke="#e8ecf1" stroke-width="4" stroke-opacity=".7"/>')
    # barbed-wire fence across the middle
    posts = list(range(60, 2561, 230))
    o.append('<g stroke="#1a1e25" stroke-linecap="round">')
    for x in posts:
        o.append(f'<line x1="{x}" y1="880" x2="{x + 6}" y2="1170" stroke-width="18"/>')
    o.append('</g><g fill="none" stroke="#5b616b" stroke-width="3">')
    for y in (915, 975, 1035, 1095):
        o.append(f'<path d="M0 {y} ' + " ".join(f"Q{x + 115} {y + 14} {x + 230} {y}" for x in posts) + '"/>')
    o.append('</g><g stroke="#5b616b" stroke-width="3">')
    for y in (915, 975, 1035, 1095):
        for x in range(30, 2560, 58):
            o.append(f'<path d="M{x - 8} {y - 9} L{x + 8} {y + 9} M{x - 8} {y + 9} L{x + 8} {y - 9}"/>')
    o.append('</g>')
    # the sign
    o.append('<g transform="translate(-200 40) rotate(-4 1160 840)">'
             '<rect x="1150" y="860" width="18" height="300" fill="#1a1e25"/>'
             '<rect x="985" y="770" width="350" height="150" fill="#d9d2c0" stroke="#1a1e25" stroke-width="6"/>'
             f'<text x="1160" y="845" text-anchor="middle" font-size="46" fill="#9e1b12" {FACE}>ГУЛАГ №7</text>'
             f'<text x="1160" y="895" text-anchor="middle" font-size="20" letter-spacing="2" fill="#2a2a2a" {MONO}>→ 4 000 KM · NO CARROTS</text>'
             '<path d="M985 772 Q1160 740 1335 772" stroke="#f4f6f8" stroke-width="14" fill="none" stroke-linecap="round"/></g>')
    # ---- the bun
    o.append('<ellipse cx="1700" cy="1335" rx="600" ry="60" fill="#5d636c" fill-opacity=".55" filter="url(#glow)"/>')
    # body (a loaf) behind the head
    o.append('<ellipse cx="1700" cy="1050" rx="520" ry="285" fill="#33251a"/>')
    fur(o, "cBody", (1180, 760, 2220, 1340), 4800, 101, ["#1f160e", "#4a3522", "#6e5032", "#2c1f14", "#8a6a44", "#3b2a1b"], 14, 30)
    # the head throws a shadow on the body: this is what makes it a head and not a seal
    o.append('<ellipse cx="1700" cy="930" rx="330" ry="285" fill="#0c0805" fill-opacity=".7" filter="url(#glow)"/>')
    o.append('<path d="M1210 960 Q1700 760 2190 960" fill="none" stroke="#c7a46e" stroke-opacity=".18" stroke-width="40" filter="url(#glow)"/>')
    # snow on the back
    o.append('<path d="M1270 900 Q1350 850 1430 880 Q1480 860 1520 885 L1510 905 Q1400 890 1290 925 Z" fill="#eef1f4"/>'
             '<path d="M1900 880 Q1990 845 2080 870 Q2130 880 2150 910 L2130 920 Q2020 890 1910 900 Z" fill="#eef1f4"/>')
    # head
    o.append('<ellipse cx="1700" cy="905" rx="300" ry="265" fill="#5e4429"/>')
    fur(o, "cHead", (1400, 640, 2000, 1170), 3600, 202, ["#3b2a1b", "#6e5032", "#9a7748", "#4a3522", "#b48f5a", "#7d5c38"], 9, 20, down=1.6)
    o.append('<ellipse cx="1700" cy="905" rx="300" ry="265" fill="none" stroke="#1a120b" stroke-opacity=".6" stroke-width="6"/>')
    # cheeks
    for cx in (1545, 1855):
        o.append(f'<ellipse cx="{cx}" cy="1020" rx="160" ry="125" fill="url(#cheek)" fill-opacity=".9"/>')
    o.append('<clipPath id="cCheeks"><ellipse cx="1545" cy="1020" rx="160" ry="125"/><ellipse cx="1855" cy="1020" rx="160" ry="125"/></clipPath>')
    fur(o, "cCheeks", (1385, 895, 2015, 1145), 2200, 303, ["#3b2a1b", "#6e5032", "#8a6a44", "#a3804f"], 8, 17, down=1.0)
    # eyes: sleepy, half shut, on the sides
    for cx, flip in ((1540, 1), (1860, -1)):
        o.append(f'<path d="M{cx - 46 * flip} 915 Q{cx} 885 {cx + 46 * flip} 906 Q{cx} 935 {cx - 46 * flip} 915 Z" fill="#120c08"/>')
        o.append(f'<path d="M{cx - 50 * flip} 912 Q{cx} 878 {cx + 50 * flip} 903" fill="none" stroke="#b8976a" stroke-width="5" stroke-linecap="round"/>')
        o.append(f'<circle cx="{cx + 14 * flip}" cy="910" r="5" fill="#e8e0d0" fill-opacity=".8"/>')
    # whisker pads with the pale rims
    for cx in (1640, 1760):
        o.append(f'<ellipse cx="{cx}" cy="1060" rx="86" ry="64" fill="#4a3522"/>')
        o.append(f'<path d="M{cx - 70} 1092 Q{cx} 1132 {cx + 70} 1092" fill="none" stroke="#e9dcc4" stroke-width="7" stroke-linecap="round" stroke-opacity=".75"/>')
    o.append('<clipPath id="cPads"><ellipse cx="1640" cy="1060" rx="86" ry="64"/><ellipse cx="1760" cy="1060" rx="86" ry="64"/></clipPath>')
    fur(o, "cPads", (1550, 995, 1850, 1125), 900, 404, ["#2c1f14", "#4a3522", "#6e5032"], 6, 12, down=1.0)
    # nose + mouth
    o.append('<path d="M1652 1000 Q1700 978 1748 1000 Q1740 1030 1700 1040 Q1660 1030 1652 1000 Z" fill="#9a7563"/>'
             '<path d="M1668 1004 Q1700 994 1732 1004" fill="none" stroke="#c9a08c" stroke-width="5" stroke-linecap="round"/>'
             '<path d="M1700 1040 L1700 1062 M1700 1062 Q1688 1074 1674 1070 M1700 1062 Q1712 1074 1726 1070" fill="none" stroke="#1d140d" stroke-width="5" stroke-linecap="round"/>')
    # THE DEWLAP: the fur roll under the chin, resting on the snow
    dew = "M1450 1205 C1450 1140 1560 1130 1700 1130 C1840 1130 1950 1140 1950 1205 C1950 1285 1830 1310 1700 1310 C1570 1310 1450 1285 1450 1205 Z"
    o.append(f'<path d="{dew}" transform="translate(0 14)" fill="#0c0805" fill-opacity=".6" filter="url(#glow)"/>')
    o.append(f'<path d="{dew}" fill="url(#dew)"/>')
    fur(o, "cDew", (1440, 1120, 1960, 1315), 3000, 505, ["#8a6a44", "#b48f5a", "#d2b07c", "#9a7748", "#6e5032"], 8, 18, down=1.4, op=.85)
    o.append('<path d="M1500 1170 Q1700 1205 1900 1170" fill="none" stroke="#e9dcc4" stroke-width="22" stroke-opacity=".18" stroke-linecap="round" filter="url(#glow)"/>')
    # the crease between chin and dewlap
    o.append('<path d="M1478 1150 Q1700 1112 1922 1150" fill="none" stroke="#1a120b" stroke-width="12" stroke-opacity=".85" stroke-linecap="round"/>')
    # fluff at its bottom edge
    rnd = random.Random(55)
    o.append('<g stroke="#c4a273" stroke-width="2.5" stroke-linecap="round" stroke-opacity=".8">')
    for k in range(90):
        t = k / 89
        x = 1470 + 460 * t
        y = 1300 - 40 * (2 * t - 1) ** 2 * 1.0 + (6 if 0.1 < t < 0.9 else -10)
        o.append(f'<path d="M{x:.0f} {y:.0f} l{rnd.uniform(-5, 5):.1f} {rnd.uniform(6, 14):.1f}"/>')
    o.append('</g>')
    # whiskers
    o.append('<g stroke="#f2f2ee" stroke-width="2.4" stroke-opacity=".85" fill="none" stroke-linecap="round">')
    for dy, bend in ((0, -30), (18, -6), (36, 22)):
        o.append(f'<path d="M1590 {1060 + dy} Q1300 {1040 + dy + bend} 1040 {1080 + dy + bend * 2}"/>')
        o.append(f'<path d="M1810 {1060 + dy} Q2100 {1040 + dy + bend} 2380 {1080 + dy + bend * 2}"/>')
    o.append('</g>')
    # ---- the ushanka
    for side, clip in (("L", "cFlapL"), ("R", "cFlapR")):
        x0 = 1418 if side == "L" else 1892
        o.append(f'<path d="M{x0} 730 L{x0 + 90} 730 L{x0 + 84} 1000 Q{x0 + 45} 1040 {x0 + 6} 1000 Z" fill="#2b2018"/>')
        fur(o, clip, (x0 - 10, 720, x0 + 100, 1045), 700, 600 + x0, ["#1b140e", "#3a2c20", "#5a4532", "#2b2018"], 8, 16, down=2.0)
    o.append('<path d="M1440 740 C1440 560 1560 505 1700 505 C1840 505 1960 560 1960 740 Z" fill="#2b2018"/>')
    fur(o, "cCrown", (1430, 500, 1970, 750), 2600, 707, ["#1b140e", "#3a2c20", "#5a4532", "#2b2018", "#47382a"], 8, 18, down=0.6)
    o.append('<path d="M1468 600 Q1700 470 1932 600" fill="none" stroke="#7d6a55" stroke-opacity=".35" stroke-width="10"/>')
    o.append('<rect x="1430" y="690" width="540" height="120" rx="58" fill="#5a4532"/>')
    fur(o, "cBrim", (1425, 685, 1975, 815), 2400, 808, ["#3a2c20", "#5a4532", "#7d6a55", "#9a8670", "#47382a"], 7, 15, down=1.0)
    o.append('<path d="M1470 692 Q1700 672 1930 692" fill="none" stroke="#a8957d" stroke-opacity=".5" stroke-width="8" stroke-linecap="round"/>')
    # snow on the crown
    o.append('<path d="M1520 560 Q1600 505 1700 512 Q1810 505 1880 560 Q1840 552 1800 570 Q1760 548 1715 566 Q1660 545 1610 568 Q1565 552 1520 560 Z" fill="#f2f4f7"/>')
    # red star badge on the brim
    pts = []
    for k in range(10):
        r = 44 if k % 2 == 0 else 18
        a = -math.pi / 2 + k * math.pi / 5
        pts.append(f"{1700 + r * math.cos(a):.1f},{752 + r * math.sin(a):.1f}")
    o.append(f'<polygon points="{" ".join(pts)}" fill="#c8241a" stroke="{AMBER}" stroke-width="4" stroke-linejoin="round"/>')
    # ---- falling snow over everything
    rnd = random.Random(1937)
    o.append('<g fill="#f4f6f8">')
    for _ in range(520):
        x, y, r = rnd.uniform(0, W), rnd.uniform(0, H), rnd.choice((1.5, 2, 2.5, 3, 4, 5))
        o.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{r}" fill-opacity="{rnd.uniform(.35, .9):.2f}"/>')
    o.append('</g>')
    # ---- words
    header(o, W, "shdntw//sakura", "ССЫЛКА // DEPORTATION ORDER Nº 0451", "EDITION 2026", y=110, pad=160, size=20)
    o.append(f'<g {MONO} font-size="34" letter-spacing="10" fill="{DIM}"><text x="160" y="300">OFF TO THE</text></g>')
    o.append(f'<g {FACE} letter-spacing="4"><text x="160" y="500" font-size="230" fill="{FG}">GULAG</text>'
             f'<text x="160" y="660" font-size="150" fill="none" stroke="{EMBER}" stroke-width="3">ГУЛАГ</text></g>')
    o.append(f'<g {MONO} font-size="22" letter-spacing="5" fill="{DIM}">'
             '<text x="160" y="730">PRISONER   1 BUN · AGOUTI · LARGE DEWLAP</text>'
             '<text x="160" y="766">CRIME      CHEWED THE CHARGER CABLE</text>'
             '<text x="160" y="802">SENTENCE   10 WINTERS · NO TREATS</text></g>')
    for i, c in enumerate(PRISM):
        o.append(f'<rect x="{160 + i * 64}" y="836" width="48" height="8" fill="{c}"/>')
    o.append(f'<path d="M1915 1240 L2060 1300 L2110 1300" stroke="{EMBER}" stroke-width="3" fill="none"/>'
             f'<circle cx="1915" cy="1240" r="7" fill="{EMBER}"/>'
             f'<text x="2120" y="1308" {MONO} font-size="22" letter-spacing="4" fill="#1a1e25">DEWLAP · EXHIBIT A</text>')
    ticks(o, W, H, pad=160, labels=False)
    save("wallpapers/shadow-gulag.svg", o)

if __name__ == "__main__":
    login()
    kanji()
    stencil()
    specimen()
    gulag()
