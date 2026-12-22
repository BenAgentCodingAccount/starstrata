"""Draw the flame pictures: one loop of FRAMES 32x32 pixel-art frames, in the
sprite set's colours (art/sprite_set_v2/PALETTE.txt). The flames stand on the
bottom edge of their tile, clear in the middle so what burns shows through.

Usage: python art/flames/make_flames.py <folder for flame_0.png and on>
"""

import math
import sys
from pathlib import Path

from PIL import Image

SIZE, FRAMES = 32, 6
# From the edge of the fire to its heart.
BANDS = [
    (0.02, (0x7A, 0x22, 0x19, 255)),
    (0.14, (0xE0, 0x4F, 0x3E, 255)),
    (0.34, (0xFF, 0xB4, 0x3C, 255)),
    (0.60, (0xFC, 0xE3, 0x73, 255)),
    (0.84, (0xFF, 0xF8, 0xD8, 255)),
]
# Tongues: middle, half width, height, phase, how many flickers a loop.
TONGUES = [
    (8.5, 5.2, 17, 0.0, 1),
    (15.5, 6.8, 28, 2.1, 1),
    (23.0, 5.4, 20, 4.0, 1),
    (12.0, 4.0, 22, 5.2, 2),
    (19.8, 3.8, 24, 1.1, 2),
]


def heat(x, h, turn):
    """How hot it is `h` pixels up at column `x`, 0 outside the fire."""
    best = 0.0
    for middle, half, tall, phase, beats in TONGUES:
        wave = turn * beats + phase
        top = tall * (0.86 + 0.14 * math.sin(wave))
        if h >= top:
            continue
        up = h / top
        sway = 2.4 * up * up * math.sin(wave - 3.2 * up)
        wide = half * (1 - up) ** 0.75 * (0.8 + 0.5 * math.sin(math.pi * min(1, up * 1.6)))
        off = abs(x - middle - sway)
        if wide > 0.3 and off < wide:
            best = max(best, (1 - off / wide) * (1 - 0.72 * up))
    return best


def frame(n):
    turn = 2 * math.pi * n / FRAMES
    image = Image.new("RGBA", (SIZE, SIZE))
    for y in range(SIZE):
        for x in range(SIZE):
            hot = heat(x + 0.5, SIZE - y - 0.5, turn)
            color = None
            for least, band in BANDS:
                if hot >= least:
                    color = band
            if color:
                image.putpixel((x, y), color)
    # Sparks breaking off above, rising over the loop.
    for i, (x, start) in enumerate([(10, 0), (17, 2), (22, 4)]):
        age = (n - start) % FRAMES
        y = 12 - 2 * age - i
        if 0 <= y < SIZE and age < 5:
            image.putpixel((x + (age + i) % 2, y), BANDS[2][1] if age < 3 else BANDS[1][1])
    return image


def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    for n in range(FRAMES):
        frame(n).save(out / f"flame_{n}.png")


if __name__ == "__main__":
    main()
