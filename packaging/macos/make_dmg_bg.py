#!/usr/bin/env python3
"""Generate dmg_bg.png (660x400) and dmg_bg@2x.png: dark app palette, thin accent arrow between the two icons.
Usage: python3 make_dmg_bg.py   (needs Pillow; run once, the PNGs are committed)"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).parent
FONT = HERE.parent.parent / "assets/fonts/JetBrainsMono-Regular.ttf"
W, H = 660, 400
APP_X, APPS_X, ICON_Y = 170, 490, 190   # icon centres, must match dmg_settings.py
BG, ACCENT, DIM = (14, 15, 18), (99, 102, 241), (160, 165, 180)


def render(s: int) -> Image.Image:
    img = Image.new("RGB", (W * s, H * s), BG)
    px = img.load()
    for y in range(H * s):  # soft vertical gradient
        k = y / (H * s)
        c = tuple(int(v + (28 - v) * k * 0.6) for v in (14, 15, 18))
        for x in range(W * s):
            px[x, y] = c
    d = ImageDraw.Draw(img)
    x0, x1, y = (APP_X + 78) * s, (APPS_X - 78) * s, ICON_Y * s
    w = 3 * s
    d.line([(x0, y), (x1 - 8 * s, y)], fill=ACCENT, width=w)
    d.line([(x1 - 22 * s, y - 14 * s), (x1, y)], fill=ACCENT, width=w)
    d.line([(x1 - 22 * s, y + 14 * s), (x1, y)], fill=ACCENT, width=w)
    for cx in (x0, x1 - 8 * s):  # round caps
        d.ellipse([cx - w // 2, y - w // 2, cx + w // 2, y + w // 2], fill=ACCENT)
    f = ImageFont.truetype(str(FONT), 13 * s)
    t = "Drag MP3Glitch to Applications"
    tw = d.textlength(t, font=f)
    d.text(((W * s - tw) / 2, 332 * s), t, font=f, fill=DIM)
    return img


render(1).save(HERE / "dmg_bg.png")
render(2).save(HERE / "dmg_bg@2x.png")
