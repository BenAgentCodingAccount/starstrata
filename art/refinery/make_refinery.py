"""Draws the refinery (south, north, east; lit and dark) and the items it
makes, into assets/sprites/. Run from the repository's root:

    python art/refinery/make_refinery.py
"""
from PIL import Image, ImageDraw

TILES = "assets/sprites/tiles/"
ITEMS = "assets/sprites/entities/items/"
OUT = (12, 12, 20, 255)
DARK = (40, 40, 60, 255)
STEEL = (92, 99, 120, 255)
LIGHT = (130, 138, 160, 255)
EDGE = (168, 176, 196, 255)
SLOT = (30, 30, 46, 255)
STRIPE = (241, 196, 15, 255)


def fire(on):
    if on:
        return [(181, 101, 29, 255), (255, 180, 60, 255), (252, 227, 115, 255)]
    return [SLOT, (30, 30, 46, 255), (40, 40, 60, 255)]


def casing(floor):
    img = floor.copy()
    d = ImageDraw.Draw(img)
    d.rectangle((3, 2, 28, 29), fill=OUT)
    d.rectangle((4, 3, 27, 28), fill=STEEL)
    d.line((4, 3, 27, 3), fill=EDGE)
    d.line((4, 3, 4, 28), fill=LIGHT)
    d.rectangle((26, 4, 27, 28), fill=DARK)
    return img, d


def stack(d, x, y):
    """A chimney's mouth, from above."""
    d.rectangle((x, y, x + 6, y + 6), fill=OUT)
    d.rectangle((x + 1, y + 1, x + 5, y + 5), fill=LIGHT)
    d.rectangle((x + 2, y + 2, x + 4, y + 4), fill=SLOT)


def hearth(d, box, on):
    a, b, c = fire(on)
    x0, y0, x1, y1 = box
    d.rectangle((x0 - 1, y0 - 1, x1 + 1, y1 + 1), fill=OUT)
    d.rectangle(box, fill=a)
    d.rectangle((x0 + 1, y0 + 1, x1 - 1, y1 - 1), fill=b)
    d.rectangle((x0 + 2, y0 + 2, x1 - 2, y1 - 2), fill=c)


def stripes(d, x0, x1, y):
    for x in range(x0, x1 + 1):
        d.point((x, y), fill=STRIPE if x // 2 % 2 else SLOT)


def lamp(d, x, y, on):
    d.rectangle((x, y, x + 1, y + 1), fill=(62, 236, 214, 255) if on else DARK)


def south(floor, on):
    img, d = casing(floor)
    stack(d, 6, 5)
    stack(d, 18, 5)
    d.line((13, 8, 17, 8), fill=OUT)
    stripes(d, 5, 25, 14)
    hearth(d, (8, 18, 21, 25), on)
    lamp(d, 24, 18, on)
    return img


def north(floor, on):
    img, d = casing(floor)
    hearth(d, (8, 4, 21, 8), on)
    lamp(d, 24, 5, on)
    stripes(d, 5, 25, 11)
    stack(d, 6, 15)
    stack(d, 18, 15)
    for y in (24, 26):
        d.line((7, y, 23, y), fill=DARK)
    return img


def east(floor, on):
    img, d = casing(floor)
    stack(d, 6, 5)
    stack(d, 6, 18)
    d.line((9, 12, 9, 17), fill=OUT)
    for y in range(5, 28):
        d.point((16, y), fill=STRIPE if y // 2 % 2 else SLOT)
    hearth(d, (20, 8, 25, 21), on)
    lamp(d, 22, 25, on)
    return img


def ingots(dark, mid, light):
    img = Image.new("RGBA", (32, 32))
    d = ImageDraw.Draw(img)
    for x, y in ((4, 17), (16, 17), (10, 9)):
        d.polygon([(x + 2, y), (x + 9, y), (x + 11, y + 8), (x, y + 8)], fill=mid, outline=OUT)
        d.rectangle((x + 3, y + 1, x + 8, y + 3), fill=light)
        d.line((x + 2, y + 7, x + 9, y + 7), fill=dark)
    return img


def crystal():
    img = Image.new("RGBA", (32, 32))
    d = ImageDraw.Draw(img)
    d.polygon([(10, 6), (21, 6), (26, 12), (16, 26), (15, 26), (5, 12)], fill=(70, 170, 200, 255), outline=OUT)
    d.polygon([(11, 7), (20, 7), (18, 12), (13, 12)], fill=(200, 255, 246, 255))
    d.polygon([(7, 13), (12, 13), (15, 24)], fill=(120, 210, 232, 255))
    d.polygon([(13, 13), (18, 13), (16, 24)], fill=(150, 236, 244, 255))
    return img


def main():
    floor = Image.open(TILES + "floor.png").convert("RGBA")
    for name, draw in (("s", south), ("n", north), ("e", east)):
        draw(floor, True).save(f"{TILES}refinery_{name}.png")
        draw(floor, False).save(f"{TILES}refinery_off_{name}.png")
    ingots((96, 102, 118, 255), (150, 160, 180, 255), (206, 216, 232, 255)).save(ITEMS + "refined_titanium.png")
    ingots((124, 84, 48, 255), (206, 152, 84, 255), (248, 214, 150, 255)).save(ITEMS + "refined_alloy.png")
    crystal().save(ITEMS + "cut_flux_crystal.png")


main()
