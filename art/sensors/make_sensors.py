"""Draws the hull sensors (telescope, passive radar, active radar; south,
north, east) on nothing, for space to show behind them, and the sensor
console (lit and dark) on the floor, into assets/sprites/tiles/. Run from the
repository's root:

    python art/sensors/make_sensors.py
"""
import sys

from PIL import Image, ImageDraw

TILES = "assets/sprites/tiles/"
TO = sys.argv[1] if len(sys.argv) > 1 else TILES
OUT = (12, 12, 20, 255)
DARK = (40, 48, 66, 255)
BODY = (92, 104, 124, 255)
LIGHT = (140, 154, 174, 255)
EDGE = (196, 208, 222, 255)
GLASS = (70, 130, 220, 255)
SHINE = (190, 225, 255, 255)
AMBER = (240, 170, 60, 255)
RED = (235, 80, 70, 255)
GREEN = (90, 230, 150, 255)


def blank():
    img = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    return img, ImageDraw.Draw(img)


def foot(d):
    """The bracket that holds it to the hull, at the top (it faces south)."""
    d.rectangle((8, 0, 23, 6), fill=OUT)
    d.rectangle((9, 0, 22, 5), fill=BODY)
    d.line((9, 0, 22, 0), fill=LIGHT)
    for x in (11, 20):
        d.rectangle((x - 1, 2, x, 3), fill=DARK)
    d.rectangle((13, 6, 18, 10), fill=OUT)
    d.rectangle((14, 5, 17, 10), fill=LIGHT)


def telescope():
    img, d = blank()
    foot(d)
    # The tube, wider to its lens.
    d.polygon([(10, 9), (21, 9), (24, 26), (7, 26)], fill=OUT)
    d.polygon([(11, 10), (20, 10), (23, 25), (8, 25)], fill=BODY)
    d.polygon([(11, 10), (13, 10), (11, 25), (8, 25)], fill=EDGE)
    d.polygon([(18, 10), (20, 10), (23, 25), (20, 25)], fill=DARK)
    d.line((10, 15, 21, 15), fill=OUT)
    d.line((9, 20, 22, 20), fill=OUT)
    d.rectangle((6, 25, 25, 29), fill=OUT)
    d.rectangle((7, 26, 24, 28), fill=GLASS)
    d.line((8, 26, 14, 26), fill=SHINE)
    return img


def passive():
    """A comb of aerials that listens."""
    img, d = blank()
    foot(d)
    d.rectangle((4, 10, 27, 15), fill=OUT)
    d.rectangle((5, 11, 26, 14), fill=BODY)
    d.line((5, 11, 26, 11), fill=EDGE)
    for i, x in enumerate((6, 11, 16, 21, 25)):
        end = (24, 28, 30, 28, 24)[i]
        d.rectangle((x - 1, 15, x + 1, end), fill=OUT)
        d.line((x, 14, x, end - 1), fill=LIGHT)
        d.point((x, end - 1), fill=GREEN)
    d.rectangle((14, 12, 17, 13), fill=GREEN)
    return img


def active():
    """A dish that shouts."""
    img, d = blank()
    foot(d)
    d.pieslice((2, 2, 29, 25), 0, 180, fill=OUT)
    d.pieslice((3, 3, 28, 24), 0, 180, fill=BODY)
    d.rectangle((2, 12, 29, 15), fill=OUT)
    d.rectangle((3, 13, 28, 14), fill=EDGE)
    d.pieslice((7, 6, 24, 21), 0, 180, fill=DARK)
    d.line((8, 15, 15, 27), fill=OUT, width=3)
    d.line((23, 15, 16, 27), fill=OUT, width=3)
    d.line((8, 15, 15, 27), fill=LIGHT)
    d.line((23, 15, 16, 27), fill=LIGHT)
    d.rectangle((13, 24, 18, 30), fill=OUT)
    d.rectangle((14, 25, 17, 29), fill=RED)
    d.line((14, 25, 17, 25), fill=AMBER)
    return img


def screen(d, box, on):
    """A round scope with a sweep, on a dark screen."""
    x0, y0, x1, y1 = box
    d.rectangle((x0 - 1, y0 - 1, x1 + 1, y1 + 1), fill=OUT)
    d.rectangle(box, fill=(14, 40, 40, 255) if on else (20, 24, 34, 255))
    if on:
        cx, cy = (x0 + x1) // 2, (y0 + y1) // 2
        r = min(x1 - x0, y1 - y0) // 2
        d.ellipse((cx - r, cy - r, cx + r, cy + r), outline=(40, 130, 100, 255))
        d.line((cx, cy, cx + r - 1, cy - r + 1), fill=GREEN)
        d.point((cx - 2, cy - 1), fill=SHINE)
        d.point((cx + 2, cy + 2), fill=AMBER)


def desk(floor):
    img = floor.copy()
    d = ImageDraw.Draw(img)
    d.rectangle((2, 4, 29, 29), fill=OUT)
    d.rectangle((3, 5, 28, 28), fill=BODY)
    d.line((3, 5, 28, 5), fill=EDGE)
    d.line((3, 5, 3, 28), fill=LIGHT)
    return img, d


def keys(d, box, on):
    x0, y0, x1, y1 = box
    d.rectangle(box, fill=DARK)
    for i, x in enumerate(range(x0 + 1, x1, 3)):
        for y in range(y0 + 1, y1, 2):
            lit = on and (i + y) % 3 == 0
            d.line((x, y, x + 1, y), fill=AMBER if lit else LIGHT)


def console(floor, way, on):
    img, d = desk(floor)
    if way == "s":
        screen(d, (6, 8, 25, 18), on)
        keys(d, (6, 22, 25, 26), on)
    elif way == "n":
        keys(d, (6, 7, 25, 10), on)
        d.rectangle((5, 14, 26, 26), fill=OUT)
        d.rectangle((6, 15, 25, 25), fill=DARK)
        for y in (17, 20, 23):
            d.line((9, y, 22, y), fill=OUT)
    else:
        screen(d, (6, 8, 17, 25), on)
        keys(d, (21, 8, 26, 25), on)
    return img


def main():
    for name, draw in (("telescope", telescope), ("passive_radar", passive), ("active_radar", active)):
        south = draw()
        south.save(f"{TO}{name}_s.png")
        south.transpose(Image.Transpose.FLIP_TOP_BOTTOM).save(f"{TO}{name}_n.png")
        south.transpose(Image.Transpose.ROTATE_90).save(f"{TO}{name}_e.png")
    floor = Image.open(TILES + "floor.png").convert("RGBA")
    for way in "sne":
        console(floor, way, True).save(f"{TO}sensor_console_{way}.png")
        console(floor, way, False).save(f"{TO}sensor_console_off_{way}.png")


main()
