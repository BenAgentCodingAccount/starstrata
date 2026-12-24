"""Floor paint: patterns on a deck plate, light grey, for the game to
multiply by a paint's colour (`assets/defs/paint.ron`). The plate's
grooves and rivets show through.

Each is drawn for north and turned; `turn` counts quarter turns clockwise.
"""
from kit import *

from .ground import floor

# Paint on each shade of the plate, and in a hazard's dark stripes.
LIT = dict(zip(DECK, WHITE))
DARK = dict(zip(DECK, (GUN[0], GUN[1], GUN[2], GUN[2], GUN[3], GUN[4], GUN[5])))


def _paint(shape, turn=0, dark=None):
    """The plate's pixels in `shape`, painted; those in `dark` too."""
    c, plate = Canvas(), floor()
    for (x, y), shade in plate.px.items():
        u, v = x, y
        for _ in range(turn):
            u, v = v, 31 - u
        if shape(u, v):
            c.px[(x, y)] = (DARK if dark and dark(u, v) else LIT)[shade]
    return c


def plate():
    return _paint(lambda x, y: True)


def border(turn):
    return _paint(lambda x, y: 4 <= y < 9, turn)


def corner(turn):
    return _paint(lambda x, y: (4 <= y < 9 and x >= 4) or (4 <= x < 9 and y >= 4), turn)


def wide(turn):
    return _paint(lambda x, y: y < 9, turn)


def line(turn):
    return _paint(lambda x, y: 13 <= x < 19, turn)


def turn(turn):
    return _paint(lambda x, y: (13 <= y < 19 and x >= 13) or (13 <= x < 19 and y >= 13), turn)


def hazard(turn):
    return _paint(lambda x, y: y < 9, turn, dark=lambda x, y: (x + y) // 4 % 2)


def half(turn):
    return _paint(lambda x, y: y < 16, turn)


def quarter(turn):
    return _paint(lambda x, y: x < 16 and y < 16, turn)


def three_quarters(turn):
    return _paint(lambda x, y: x < 16 or y < 16, turn)


def arrow(turn):
    return _paint(lambda x, y: (6 <= y < 18 and abs(x - 15.5) <= y - 6) or (18 <= y < 27 and 12 <= x < 20), turn)


def checker():
    return _paint(lambda x, y: (x < 16) == (y < 16))


def box():
    return _paint(lambda x, y: 3 <= x < 29 and 3 <= y < 29 and not (6 <= x < 26 and 6 <= y < 26))


TURNED = (border, corner, wide, line, turn, hazard, half, quarter, three_quarters, arrow)
WHOLE = (plate, checker, box)
