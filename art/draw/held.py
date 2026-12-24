"""Things in a hand: the item's own drawing at half its size, laid over the
person of `people`. A gun points where they face, and has a picture with
both hands on it."""
from kit import *

from .people import ROWS

# A gun from on top or end on: its colour, its muzzle's, how thick it is and
# how long.
LOOKS = {
    "pistol": (GUN, STEEL, 3, 8), "taser": (YELLOW, GUN, 4, 8), "dart_gun": (ORANGE, BLUE, 4, 8),
    "rifle": (OLIVE, GUN, 3, 13), "laser_rifle": (WHITE, RED, 4, 13), "shotgun": (BROWN, GUN, 4, 12),
    "submachine_gun": (GUN, STEEL, 4, 10), "antique_laser": (YELLOW, RED, 4, 8),
    "plasma_cutter": (ORANGE, TEAL, 5, 8),
}
GUNS = tuple(LOOKS)

# Where each hand is, by heading: (left, right).
HANDS = {"s": ((24, 29), (8, 29)), "n": ((8, 29), (24, 29)), "e": ((20, 28), (18, 30))}


def _end_on(c, name, x, y, h):
    """A gun pointing down the picture (`s`) or up it, its hand end at (x, y)."""
    ramp, tip, w, long = LOOKS[name]
    left = round(x - w / 2)
    top = round(y) if h == "s" else round(y) - long
    c.bar(left, top, left + w, top + long, ramp, 4)
    muzzle = top + long - 2 if h == "s" else top
    c.rect(left, muzzle, w, 2, tip[4]).rect(left + w - 1, muzzle, 1, 2, tip[2])
    c.rect(left, top if h == "s" else top + long - 2, w, 2, GUN[2])
    if h == "s":
        c.rect(left + 1, top + long - 1, w - 2, 1, INK)


def _knuckles(c, x, y):
    c.add(circle(x, y, 1.5), SKIN, 4, round=1.2)


def in_hand(draw, name, hand, h):
    c = Canvas(32, ROWS)
    x, y = HANDS[h][hand]
    if name in GUNS and h != "e":
        _end_on(c, name, x, y if h == "s" else y + 1, h)
    else:
        if name in GUNS:
            x, y = x + 2, y - 1
        c.view(x - 16, y - 16, .5)
        draw(c)
        c.view()
    c.outline()
    if h == "e":
        _knuckles(c, 16 if hand else 17, 31 if hand else 29.6)
    elif h == "s":
        _knuckles(c, x, 30)
    return c


def wielded(draw, name, h):
    """A gun raised in both hands."""
    c = Canvas(32, ROWS)
    if h == "e":
        c.view(24 - 16, 23 - 16, .56)
        draw(c)
        c.view()
    else:
        _end_on(c, name, 16 if h == "s" else 22, 23 if h == "s" else 20, h)
    c.outline()
    for hx, hy in {"s": ((14, 24), (18, 24)), "n": ((22, 20),), "e": ((19.6, 25), (22, 25.4))}[h]:
        _knuckles(c, hx, hy)
    return c
