#!/usr/bin/env python3
"""Bake the walk-in landmark sign atlas (Web `src/map/landmarks.ts` `signAtlas`).

1024 x 512, sixteen 256 x 128 cells, read left to right, top to bottom:
cells 0-8 are the nine shop signs of 剝皮寮 (shop names invented or generic, as in
the Web build), cell 9 is 西門紅樓's plaque and cell 10 its cross hall. Each cell is
the Web's sign: a coloured board, a pale inset frame and the name in bold serif.
Text needs a CJK font, so the atlas is rendered once here (Noto Serif CJK TC Bold,
SIL OFL 1.1) and the PNG is embedded in the game binary.

    python3 tools/generate_landmark_signs.py   # writes assets/textures/landmark_signs.png
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets" / "textures" / "landmark_signs.png"
FONT = "/usr/share/fonts/opentype/noto/NotoSerifCJK-Bold.ttc"

# (text, board, letters): the Web's OLD_SHOPS and the Red House signs
CELLS = [
    ("中藥行", "#3a2a1a", "#f0dcae"),
    ("老旅社", "#1f3a4a", "#f4efe0"),
    ("鹹粥", "#8a2a1a", "#fff3c8"),
    ("柑仔店", "#2f5a3a", "#fff3c8"),
    ("碾米行", "#5a4a2a", "#fff3c8"),
    ("理髮廳", "#2a3f6a", "#ffffff"),
    ("舊書店", "#4a2a4a", "#f0e0c0"),
    ("布行", "#7a3a2a", "#fff3c8"),
    ("雜貨", "#3a4a5a", "#fff3c8"),
    ("紅  樓", "#7a1f14", "#ffe9b0"),
    ("十字樓", "#7a1f14", "#ffe9b0"),
]


def font(size):
    for index in range(0, 10):
        try:
            f = ImageFont.truetype(FONT, size, index=index)
        except OSError:
            break
        if "TC" in " ".join(f.getname()):
            return f
    return ImageFont.truetype(FONT, size)


def main():
    img = Image.new("RGBA", (1024, 512), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    for i, (text, board, letters) in enumerate(CELLS):
        x, y = (i % 4) * 256, (i // 4) * 128
        draw.rectangle([x, y, x + 255, y + 127], fill=board)
        draw.rectangle([x + 5, y + 5, x + 250, y + 122], outline=(255, 240, 200, 140), width=4)
        size = 66
        f = font(size)
        # shrink to the Web's 232 px max width
        while draw.textlength(text, font=f) > 232 and size > 20:
            size -= 2
            f = font(size)
        draw.text((x + 128, y + 68), text, font=f, fill=letters, anchor="mm")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    img.save(OUT, optimize=True)
    print(f"wrote {OUT} ({OUT.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
