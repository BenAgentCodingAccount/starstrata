"""Draws the fabricator (south, north, east; lit and dark) and iron ore,
into assets/sprites/. Run from the repository's root:

    python art/fabricator/make_fabricator.py
"""
from PIL import Image, ImageDraw

TILES = "assets/sprites/tiles/"
ITEMS = "assets/sprites/entities/items/"
OUT = (12, 12, 20, 255)
DARK = (34, 44, 62, 255)
BODY = (78, 104, 128, 255)
LIGHT = (120, 148, 172, 255)
EDGE = (176, 200, 216, 255)
SLOT = (24, 30, 46, 255)
ARM = (240, 150, 50, 255)
ARM_DARK = (176, 98, 34, 255)


def glow(on):
    return ((60, 190, 255, 255), (190, 240, 255, 255)) if on else (SLOT, DARK)


def casing(floor):
    img = floor.copy()
    d = ImageDraw.Draw(img)
    d.rectangle((2, 3, 29, 29), fill=OUT)
    d.rectangle((3, 4, 28, 28), fill=BODY)
    d.line((3, 4, 28, 4), fill=EDGE)
    d.line((3, 4, 3, 28), fill=LIGHT)
    d.rectangle((27, 5, 28, 28), fill=DARK)
    return img, d


def bed(d, box, on):
    """The printing bed, with a gear on it."""
    x0, y0, x1, y1 = box
    a, b = glow(on)
    d.rectangle((x0 - 1, y0 - 1, x1 + 1, y1 + 1), fill=OUT)
    d.rectangle(box, fill=SLOT)
    for x in range(x0 + 1, x1, 3):
        d.line((x, y0, x, y1), fill=DARK)
    cx, cy = (x0 + x1) // 2, (y0 + y1) // 2
    d.rectangle((cx - 3, cy - 1, cx + 4, cy + 2), fill=a)
    d.rectangle((cx - 1, cy - 3, cx + 2, cy + 4), fill=a)
    d.rectangle((cx - 2, cy - 2, cx + 3, cy + 3), fill=a)
    d.rectangle((cx, cy, cx + 1, cy + 1), fill=b)


def arm(d, points):
    d.line(points, fill=OUT, width=5)
    d.line(points, fill=ARM, width=3)
    for x, y in points:
        d.rectangle((x - 1, y - 1, x + 1, y + 1), fill=ARM_DARK)


def panel(d, x, y, on):
    a, b = glow(on)
    d.rectangle((x, y, x + 5, y + 3), fill=OUT)
    d.rectangle((x + 1, y + 1, x + 4, y + 2), fill=a)
    d.point((x + 1, y + 1), fill=b)


def south(floor, on):
    img, d = casing(floor)
    bed(d, (6, 8, 24, 19), on)
    arm(d, [(25, 7), (22, 12), (17, 11)])
    # The tray in front, and the panel by it.
    d.rectangle((6, 22, 18, 26), fill=OUT)
    d.rectangle((7, 23, 17, 25), fill=LIGHT)
    panel(d, 21, 22, on)
    return img


def north(floor, on):
    img, d = casing(floor)
    d.rectangle((6, 6, 18, 9), fill=OUT)
    d.rectangle((7, 7, 17, 8), fill=LIGHT)
    panel(d, 21, 6, on)
    bed(d, (6, 12, 24, 22), on)
    arm(d, [(6, 24), (9, 19), (14, 18)])
    d.line((7, 26, 23, 26), fill=DARK)
    return img


def east(floor, on):
    img, d = casing(floor)
    bed(d, (6, 8, 17, 24), on)
    arm(d, [(7, 6), (10, 11), (12, 14)])
    d.rectangle((20, 7, 25, 18), fill=OUT)
    d.rectangle((21, 8, 24, 17), fill=LIGHT)
    panel(d, 20, 22, on)
    return img


def iron_ore():
    """Titanium's lump, rusty."""
    img = Image.open(ITEMS + "titanium_ore.png").convert("RGBA")
    for y in range(img.height):
        for x in range(img.width):
            r, g, b, a = img.getpixel((x, y))
            grey = (r * 3 + g * 4 + b) // 8
            if a and grey > 24:
                rust = (grey * 118 // 100 + 14, grey * 70 // 100 + 4, grey * 48 // 100)
                img.putpixel((x, y), (*(min(c, 255) for c in rust), a))
    return img


def main():
    floor = Image.open(TILES + "floor.png").convert("RGBA")
    for name, draw in (("s", south), ("n", north), ("e", east)):
        draw(floor, True).save(f"{TILES}fabricator_{name}.png")
        draw(floor, False).save(f"{TILES}fabricator_off_{name}.png")
    iron_ore().save(ITEMS + "iron_ore.png")


main()
