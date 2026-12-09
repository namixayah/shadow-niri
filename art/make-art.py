#!/usr/bin/env python3
"""Draws the shdntw//sakura artwork that is generated rather than hand-made (SVG, rendered at install):

  art/login/login.svg                 the login screen picture (ReGreet), 1920×1080
  art/wallpapers/shadow-kanji.svg     a giant blocky 桜 with prism offset outlines
  art/wallpapers/shadow-stencil.svg   wordmark rows as a texture, one row lit, a glass band across
  art/wallpapers/shadow-specimen.svg  the typeface as a poster: Latin + katakana + kanji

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


if __name__ == "__main__":
    login()
    kanji()
    stencil()
    specimen()
