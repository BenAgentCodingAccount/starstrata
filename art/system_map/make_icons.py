"""Draws the system map's icons (home, an asteroid field, a derelict, a
distress beacon, a hostile outpost, a ship) into assets/sprites/map/. Run
from the repository's root:

    python art/system_map/make_icons.py
"""
import os
import sys

from PIL import Image, ImageDraw

TO = sys.argv[1] if len(sys.argv) > 1 else "assets/sprites/map/"
OUT = (12, 12, 20, 255)
DARK = (52, 62, 84, 255)
BODY = (104, 118, 142, 255)
LIGHT = (176, 190, 210, 255)
ROCK = [(92, 70, 52, 255), (150, 112, 78, 255), (206, 156, 108, 255)]
BLUE = (112, 165, 245, 255)
AMBER = (240, 182, 72, 255)
MINT = (150, 236, 214, 255)
PINK = (240, 146, 198, 255)
PLUM = (112, 52, 88, 255)


def blank():
    img = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    return img, ImageDraw.Draw(img)


def home():
    """A ring with a hub and four arms."""
    img, d = blank()
    d.ellipse((2, 2, 29, 29), fill=OUT)
    d.ellipse((3, 3, 28, 28), fill=BODY)
    d.arc((3, 3, 28, 28), 180, 300, fill=LIGHT)
    d.ellipse((7, 7, 24, 24), fill=OUT)
    d.ellipse((8, 8, 23, 23), fill=(0, 0, 0, 0))
    for box in ((14, 5, 17, 26), (5, 14, 26, 17)):
        d.rectangle(box, fill=OUT)
    for box in ((15, 5, 16, 26), (5, 15, 26, 16)):
        d.rectangle(box, fill=LIGHT)
    d.ellipse((10, 10, 21, 21), fill=OUT)
    d.ellipse((11, 11, 20, 20), fill=BLUE)
    d.ellipse((13, 12, 16, 15), fill=(214, 230, 255, 255))
    return img


def rock(d, points, shine):
    d.polygon(points, fill=ROCK[1], outline=OUT)
    d.polygon(shine, fill=ROCK[2])


def field():
    img, d = blank()
    rock(d, [(4, 12), (9, 5), (17, 4), (21, 10), (19, 17), (11, 20), (5, 17)],
         [(7, 11), (10, 7), (15, 6), (13, 10), (9, 13)])
    d.rectangle((14, 13, 16, 15), fill=ROCK[0])
    rock(d, [(18, 21), (23, 18), (29, 21), (28, 27), (21, 28)],
         [(21, 21), (23, 20), (25, 21), (22, 23)])
    rock(d, [(5, 24), (9, 22), (13, 25), (10, 29), (6, 28)],
         [(7, 24), (9, 23), (10, 25)])
    rock(d, [(24, 7), (28, 6), (30, 10), (26, 12)], [(26, 7), (28, 8), (26, 9)])
    return img


def derelict():
    """A hull broken in two, adrift."""
    img, d = blank()
    d.polygon([(2, 12), (6, 7), (15, 7), (13, 11), (16, 14), (13, 18), (15, 20), (5, 20)],
              fill=BODY, outline=OUT)
    d.line((6, 8, 13, 8), fill=LIGHT)
    d.rectangle((6, 12, 8, 14), fill=OUT)
    d.rectangle((10, 13, 11, 14), fill=OUT)
    d.polygon([(19, 13), (22, 11), (28, 14), (30, 20), (28, 26), (20, 25), (22, 21), (18, 18)],
              fill=DARK, outline=OUT)
    d.line((23, 13, 27, 15), fill=BODY)
    d.rectangle((24, 19, 26, 21), fill=OUT)
    for at in ((17, 9), (16, 23), (12, 25), (19, 28)):
        d.rectangle((at[0], at[1], at[0] + 1, at[1] + 1), fill=BODY)
    return img


def beacon():
    """A mast calling out."""
    img, d = blank()
    for r in (13, 9):
        d.arc((16 - r, 9 - r, 16 + r, 9 + r), 150, 210, fill=MINT, width=2)
        d.arc((16 - r, 9 - r, 16 + r, 9 + r), 330, 390, fill=MINT, width=2)
    d.polygon([(16, 9), (24, 29), (8, 29)], fill=OUT)
    d.polygon([(16, 12), (22, 28), (10, 28)], fill=BODY)
    d.polygon([(16, 17), (19, 26), (13, 26)], fill=OUT)
    d.line((12, 22, 20, 22), fill=LIGHT)
    d.ellipse((12, 5, 20, 13), fill=OUT)
    d.ellipse((13, 6, 19, 12), fill=AMBER)
    d.point((15, 8), fill=(255, 244, 210, 255))
    return img


def outpost():
    """A dark fort with guns, in the colour of an enemy."""
    img, d = blank()
    d.polygon([(16, 2), (28, 9), (28, 23), (16, 30), (4, 23), (4, 9)], fill=OUT)
    d.polygon([(16, 4), (26, 10), (26, 22), (16, 28), (6, 22), (6, 10)], fill=PLUM)
    d.line([(6, 22), (6, 10), (16, 4), (26, 10)], fill=PINK)
    for a, b in (((16, 16), (16, 9)), ((16, 16), (10, 20)), ((16, 16), (22, 20))):
        d.line((a, b), fill=OUT, width=4)
        d.line((a, b), fill=PINK, width=2)
    d.ellipse((12, 12, 20, 20), fill=OUT)
    d.ellipse((13, 13, 19, 19), fill=PINK)
    return img


def ship():
    img, d = blank()
    d.polygon([(16, 1), (22, 12), (29, 24), (20, 23), (16, 30), (12, 23), (3, 24), (10, 12)],
              fill=OUT)
    d.polygon([(16, 4), (20, 13), (25, 22), (19, 21), (16, 26), (13, 21), (7, 22), (12, 13)],
              fill=LIGHT)
    d.polygon([(16, 4), (20, 13), (25, 22), (19, 21), (16, 26)], fill=BODY)
    d.rectangle((14, 10, 17, 14), fill=BLUE)
    return img


os.makedirs(TO, exist_ok=True)
for name, draw in (("home", home), ("asteroid_field", field), ("derelict", derelict),
                   ("distress_beacon", beacon), ("hostile_outpost", outpost), ("ship", ship)):
    draw().save(os.path.join(TO, name + ".png"))
