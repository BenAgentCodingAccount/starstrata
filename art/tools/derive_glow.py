"""Derive glow masks for existing sprites that were drawn before glow masks.

A glow mask (`<sprite>_glow.png`, beside the sprite) keeps only the pixels
that give off light, in their own colours; the rest is transparent. New art
comes with masks drawn (see docs/art/gemini-prompt-batch3.md); this makes
them for the old art from each sprite's own pixels:

- a pixel glows when it is bright (its brightest channel at least
  MIN_VALUE) and saturated (at least MIN_SATURATION) in a hue near its
  kind's light colour (`light_color` in assets/defs; any hue for a kind
  with none or a white one);
- a nearly white pixel glows when it joins, through other nearly white
  pixels, one that glows (the bright middle of a screen), or anywhere in a
  kind whose light is white (the light tubes). Floor lines and labels,
  white but joined to nothing lit, stay dark.

Run from the repository root: python -I art/tools/derive_glow.py
It rewrites the masks of the sprites listed in SPRITES.
"""

import colorsys
import os
import sys

from PIL import Image

# sprite (under assets/sprites, without .png) -> light colour, or None
SPRITES = {
    "tiles/lamp": (255, 236, 205),
    "tiles/machine_s": (170, 205, 255),
    "tiles/machine_n": (170, 205, 255),
    "tiles/machine_e": (170, 205, 255),
    "tiles/helm_s": None,
    "tiles/helm_n": None,
    "tiles/helm_e": None,
    "entities/fixtures/wall_light_s": (238, 243, 255),
    "entities/fixtures/wall_light_n": (238, 243, 255),
    "entities/fixtures/wall_light_e": (238, 243, 255),
    "entities/reactor": (140, 225, 255),
}

MIN_VALUE = 0.82
MIN_SATURATION = 0.35
# The furthest a glowing pixel's hue may be from its light's, in turns.
HUE_REACH = 50 / 360
WHITE_VALUE = 0.9
WHITE_SATURATION = 0.32


def hsv(rgb):
    return colorsys.rgb_to_hsv(*(c / 255 for c in rgb))


def hue_gap(a, b):
    d = abs(a - b) % 1.0
    return min(d, 1.0 - d)


def mask(img, light):
    w, h = img.size
    px = img.load()
    # A white or grey light has no hue to keep to.
    light_hue = None
    if light is not None:
        lh, ls, _ = hsv(light)
        if ls > 0.12:
            light_hue = lh
    coloured = set()
    white = set()
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if a == 0:
                continue
            hh, s, v = hsv((r, g, b))
            if v >= MIN_VALUE and s >= MIN_SATURATION:
                if light_hue is None or hue_gap(hh, light_hue) <= HUE_REACH:
                    coloured.add((x, y))
            elif v >= WHITE_VALUE and s <= WHITE_SATURATION:
                white.add((x, y))
    white_light = light is not None and light_hue is None
    glowing = set(coloured) | (white if white_light else set())
    # Spread from the glowing pixels through white ones.
    frontier = list(glowing)
    while frontier:
        x, y = frontier.pop()
        for n in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
            if n in white and n not in glowing:
                glowing.add(n)
                frontier.append(n)
    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    op = out.load()
    for x, y in glowing:
        op[x, y] = px[x, y][:3] + (255,)
    return out


def main():
    root = os.path.join("assets", "sprites")
    for name, light in SPRITES.items():
        path = os.path.join(root, name + ".png")
        img = Image.open(path).convert("RGBA")
        out = mask(img, light)
        dest = os.path.join(root, name + "_glow.png")
        out.save(dest)
        count = sum(1 for p in out.get_flattened_data() if p[3])
        print(f"{dest}: {count} glowing pixels")
    return 0


if __name__ == "__main__":
    sys.exit(main())
