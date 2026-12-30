"""Emblems and letters painted over several floor plates, and the marks the
departments go by. White, for the game to multiply by a paint's colour
(`emblems` in `assets/defs/paint.ron`); the plates show through a little.
"""
from math import cos, pi, sin
from random import Random

from kit import *


# -- the departments' marks, each in a circle of radius `r` about (x, y) -----

def _at(x, y, r, *shapes):
    """`shapes`, drawn about 0 with a reach of 1, put there."""
    s = union(*shapes)
    return lambda px, py: s((px - x) / r, (py - y) / r) * r


def _gear():
    teeth = [turned(box(-.2, -1, .2, -.6), 0, 0, a * 45) for a in range(8)]
    return cut(union(circle(0, 0, .74), *teeth), circle(0, 0, .32))


def _cross():
    return union(box(-.3, -.92, .3, .92), box(-.92, -.3, .92, .3))


def _crate():
    frame = cut(box(-.86, -.8, .86, .8), box(-.62, -.56, .62, .56))
    return union(frame, line(-.7, .64, .7, -.64, .12))


def _star():
    points = [(sin(a * pi / 5) * r, -cos(a * pi / 5) * r) for a in range(10) for r in ((1, .42)[a % 2],)]
    return poly(*points)


def _leaf():
    blade = both(circle(-.52, -.1, 1.02), circle(.52, -.1, 1.02))
    return union(cut(blade, line(0, -.5, 0, .8, .06), line(0, .1, .34, -.2, .05), line(0, .1, -.34, -.2, .05)),
                 line(0, .7, 0, .98, .09))


def _pot():
    return union(box(-.7, -.2, .7, .74, .16), box(-.92, -.42, .92, -.27, .06), box(-.2, -.66, .2, -.42, .08),
                 box(-1, -.1, -.6, .1, .06), box(.6, -.1, 1, .1, .06))


def _bed():
    return union(box(-.95, -.6, -.76, .66), box(-.95, .16, .95, .42), box(.76, -.02, .95, .66),
                 circle(-.46, -.1, .2), box(-.18, -.22, .82, .12, .12))


def _shield():
    rim = poly((0, -.98), (.8, -.7), (.76, .16), (.42, .66), (0, .98), (-.42, .66), (-.76, .16), (-.8, -.7))
    return cut(rim, both(grow(rim, -.16), box(0, -1, 1, 1)))


def _anchor():
    return union(cut(circle(0, -.72, .25), circle(0, -.72, .11)), box(-.1, -.5, .1, .84), box(-.46, -.36, .46, -.18),
                 arc(0, .1, .74, .2, 14, 166), poly((-.98, .3), (-.52, .22), (-.8, -.14)), poly((.98, .3), (.52, .22), (.8, -.14)))


def _wrench():
    head = cut(circle(0, -.62, .4), box(-.15, -1.1, .15, -.6))
    tail = cut(circle(0, .66, .32), circle(0, .66, .13))
    return turned(union(head, box(-.17, -.4, .17, .5), tail), 0, 0, 40)


MARKS = {"engineering": _gear, "medical": _cross, "cargo": _crate, "command": _star, "hydroponics": _leaf,
         "galley": _pot, "quarters": _bed, "security": _shield, "docking": _anchor, "maintenance": _wrench}


def mark(name, x, y, r):
    """The mark of department `name`, reaching `r` from (x, y)."""
    return _at(x, y, r, MARKS[name]())


# -- on the floor ------------------------------------------------------------

def _painted(w, h, shape, seed=1):
    """`shape` in white over `w` by `h` plates, worn at the edges and off the
    joints between the plates."""
    c = Canvas(w * 32, h * 32)
    r = Random(seed)
    c.flat(shape, WHITE[5])
    edge = [p for p in sorted(c.px) if any((p[0] + i, p[1] + j) not in c.px for i, j in ((1, 0), (-1, 0), (0, 1), (0, -1)))]
    for p in edge:
        c.px[p] = WHITE[4]
        if r.random() < .06:
            del c.px[p]
    for p in list(c.px):
        if p[0] % 64 in (0, 63) or p[1] % 64 in (0, 63):
            del c.px[p]
    for p in r.sample(sorted(c.px), len(c.px) // 90):
        c.px[p] = WHITE[3]
    return c


def department(name):
    return _painted(2, 2, union(ring(32, 32, 27.5, 3), mark(name, 32, 32, 18)), seed=len(name))


def crest():
    """The station's own: a planet with a ring, stars over it, in a wreath."""
    planet = cut(circle(64, 68, 20), turned(ring_flat(64, 68, 34, 9, 5), 64, 68, -20))
    band = cut(turned(ring_flat(64, 68, 33, 8, 2.6), 64, 68, -20), both(circle(64, 68, 21), turned(box(20, 40, 108, 67), 64, 68, -20)))
    stars = [_at(x, y, r, _star()) for x, y, r in ((64, 32, 6.5), (45, 38, 4), (83, 38, 4))]
    leaves = []
    for side in (1, -1):
        for i in range(9):
            a = (100 + i * 17) * pi / 180
            x, y = 64 + side * 47 * sin(a), 64 - 47 * cos(a)
            leaves.append(turned(ellipse(x, y, 3, 7), x, y, side * (118 + i * 17)))
    return _painted(4, 4, union(ring(64, 64, 59, 3.4), ring(64, 64, 54.6, 1.2), planet, band, *stars, *leaves), 5)


def ring_flat(x, y, rx, ry, w):
    return cut(ellipse(x, y, rx, ry), ellipse(x, y, rx - w, ry - w * .7))


def landing():
    marks = [turned(box(61, 4, 67, 20), 64, 64, a * 45) for a in range(8)]
    h = union(box(44, 40, 52, 88), box(76, 40, 84, 88), box(50, 60, 78, 68))
    return _painted(4, 4, union(cut(ring(64, 64, 52, 6), *[turned(box(56, 0, 72, 24), 64, 64, a * 90 + 45) for a in range(4)]), h, *marks), 6)


def warning():
    sign = cut(poly((48, 14), (80, 70), (16, 70)), poly((48, 26), (69.5, 64), (26.5, 64)))
    return _painted(3, 3, union(ring(48, 48, 43, 4), sign, line(48, 38, 48, 50, 2.8, 2), circle(48, 58, 2.9)), 7)


def big_arrow():
    return _painted(2, 3, union(poly((32, 6), (58, 40), (42, 40), (42, 40), (22, 40), (6, 40)), box(22, 38, 42, 72), box(22, 78, 42, 86)), 8)


def compass():
    long = [turned(poly((48, 6), (54, 42), (48, 48), (42, 42)), 48, 48, a * 90) for a in range(4)]
    short = [turned(poly((48, 22), (52, 44), (48, 48), (44, 44)), 48, 48, a * 90 + 45) for a in range(4)]
    return _painted(3, 3, union(ring(48, 48, 34, 2.4), ring(48, 48, 29, 1), *long, *short), 9)


def no_entry():
    return _painted(2, 2, union(ring(32, 32, 26, 6), box(15, 28, 49, 36)), 10)


FLOOR = {"crest": crest, "ring": landing, "warning": warning, "arrow": big_arrow, "compass": compass, "no_entry": no_entry}


# -- letters -----------------------------------------------------------------

# As `LETTERS` of `src/game/world/floor_art.rs`: every letter's strokes on a
# grid 4 wide and 6 high, from the top left; two letters a point.
LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-.,:&/+!'#"
STROKES = {
    "A": "06 01 10 30 41 46,03 43", "B": "00 06 36 45 44 33 03,33 42 41 30 00", "C": "41 30 10 01 05 16 36 45",
    "D": "00 06 26 44 42 20 00", "E": "40 00 06 46,03 33", "F": "40 00 06,03 33", "G": "41 30 10 01 05 16 36 45 43 23",
    "H": "00 06,40 46,03 43", "I": "10 30,20 26,16 36", "J": "20 40 45 36 16 05", "K": "00 06,40 03 46", "L": "00 06 46",
    "M": "06 00 23 40 46", "N": "06 00 46 40", "O": "10 30 41 45 36 16 05 01 10", "P": "06 00 30 41 42 33 03",
    "Q": "10 30 41 45 36 16 05 01 10,24 46", "R": "06 00 30 41 42 33 03,23 46", "S": "41 30 10 01 02 13 33 44 45 36 16 05",
    "T": "00 40,20 26", "U": "00 05 16 36 45 40", "V": "00 26 40", "W": "00 16 23 36 40", "X": "00 46,40 06",
    "Y": "00 23 40,23 26", "Z": "00 40 06 46", "0": "10 30 41 45 36 16 05 01 10,41 05", "1": "11 20 26,16 36",
    "2": "01 10 30 41 42 06 46", "3": "01 10 30 41 42 33 23,33 44 45 36 16 05", "4": "36 30 04 44",
    "5": "40 00 02 32 43 45 36 16 05", "6": "41 30 10 01 05 16 36 45 44 33 03", "7": "00 40 16",
    "8": "10 30 41 42 33 13 02 01 10,13 04 05 16 36 45 44 33", "9": "43 13 02 01 10 30 41 45 36 16 05",
    "-": "13 33", ".": "26 26", ",": "25 16", ":": "22 22,25 25", "&": "46 01 10 21 03 05 16 26 44", "/": "06 40",
    "+": "21 25,03 43", "!": "20 24,26 26", "'": "20 22", "#": "11 15,31 35,02 42,04 44",
}


# As many as src/render/sprite_registry/paint.rs counts.
ROW = 23


def letters():
    """In rows of ROW, each 1 plate wide and 2 high, with round ends."""
    assert set(STROKES) == set(LETTERS)
    c = Canvas(32 * ROW, 64 * -(-len(LETTERS) // ROW))
    for i, letter in enumerate(LETTERS):
        at = lambda p: (32 * i + 6.5 + int(p[0]) * 4.75, 10.5 + int(p[1]) * 7.2)
        strokes = [path([at(p) for p in part.split()], 3.3) for part in STROKES[letter].split(",")]
        one = Canvas(32, 64)
        one.flat(lambda x, y, s=union(*strokes), i=i: s(x + 32 * i, y), WHITE[5])
        for p in sorted(one.px):
            if any((p[0] + a, p[1] + b) not in one.px for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                one.px[p] = WHITE[4]
        c.over(one, 32 * (i % ROW), 64 * (i // ROW))
    return c
