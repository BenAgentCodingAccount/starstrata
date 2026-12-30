"""What hangs on walls besides lights: signs, screens, strips, pipes and
vents. As a wall light, each is drawn on the tile in front of its wall: `s`
has the wall above it, `n` below, `e` to its left.
"""
from random import Random

from kit import *

from .emblems import MARKS, mark

# The colour of each department's sign (as in `displays.ron`).
RAMP = {"engineering": ORANGE, "medical": TEAL, "cargo": OLIVE, "command": BLUE, "hydroponics": GREEN, "galley": YELLOW,
        "quarters": PURPLE, "security": RED, "docking": STEEL, "maintenance": GUN}


def _shadow(c, x, y, w, h):
    """The dark a thing on the wall throws to its lower right."""
    return c.rect(x + 1, y + 1, w, h, INK)


def sign(name, h):
    """A plate in the department's colour: its mark, and what would be its
    name."""
    c, ramp = Canvas(), RAMP[name]
    if h == "e":
        _shadow(c, 0, 7, 11.5, 18)
        c.bar(0, 7, 12, 25, ramp, 3).rect(0, 7, 12, 2, ramp[2]).rect(0, 23, 12, 2, ramp[2])
        c.flat(mark(name, 6.2, 16, 5), WHITE[5])
        screws(c, ramp, (10, 7.5), (10, 23.5))
        return c
    y = 0 if h == "s" else 20
    _shadow(c, 2, y, 27.5, 11.5)
    c.bar(2, y, 30, y + 12, ramp, 3).rect(2, y, 28, 1.5, ramp[2]).rect(2, y + 10.5, 28, 1.5, ramp[2])
    c.flat(mark(name, 9, y + 6, 4.6), WHITE[5])
    c.rect(15.5, y + 2.5, .5, 7, ramp[1])
    text(c, 17.5, y + 3.5, WHITE[5], 10, 10, 8, step=2, seed=len(name))
    screws(c, ramp, (2.5, y + .5), (28.5, y + .5), (2.5, y + 10.5), (28.5, y + 10.5))
    return c


def screen(h, lit):
    """The strip that throws a holo screen: a dark rail with lenses."""
    c = Canvas()
    lens = on(BLUE[6]) if lit else GUN[4]
    ray = on(BLUE[4]) if lit else GUN[2]
    if h == "e":
        c.rect(0, 0, 3.5, 32, INK).bar(0, 0, 3, 32, GUN, 3)
        for y in range(3, 32, 5):
            c.rect(1, y, 1.5, 2, ray).rect(1.5, y + .5, .5, 1, lens)
        return c
    y = 0 if h == "s" else 28.5
    c.rect(0, y, 32, 3.5, INK).bar(0, y, 32, y + 3, GUN, 3)
    for x in range(3, 32, 5):
        c.rect(x, y + 1, 2, 1.5, ray).rect(x + .5, y + 1.5, 1, .5, lens)
    return c


def status(h, how):
    """A strip along the wall that says how the station is doing."""
    ramp = {"": GREEN, "_alert": ORANGE, "_alarm": RED}.get(how)
    c = Canvas()
    core, edge = (on(ramp[5]), on(ramp[4])) if ramp else (GUN[3], GUN[2])
    if h == "e":
        c.rect(0, 1, 5.5, 30, INK).bar(0, 1, 5, 31, STEEL, 3)
        c.rect(1.5, 3, 2, 26, edge).rect(2, 3.5, 1, 25, core)
        for y in (11, 20.5):
            c.rect(1, y, 3, .5, STEEL[1])
        return c
    y = 0 if h == "s" else 26.5
    c.rect(1, y, 30, 5.5, INK).bar(1, y, 31, y + 5, STEEL, 3)
    c.rect(3, y + 1.5, 26, 2, edge).rect(3.5, y + 2, 25, 1, core)
    for x in (11, 20.5):
        c.rect(x, y + 1, .5, 3, STEEL[1])
    return c


def _along(h, draw):
    """What `draw`s runs across the top of the tile, laid along the wall of
    `h`: `draw(c, across, put)`, where `put` makes a box from how far along
    it is and how far out."""
    c = Canvas()

    def put(a, out, long, deep):
        if h == "s":
            return a, out, long, deep
        if h == "n":
            return a, 32 - out - deep, long, deep
        return out, a, deep, long
    draw(c, put)
    return c


def _pipe(c, put, out, r, ramp):
    """A pipe the length of the wall, lit along its upper or left side."""
    x, y, w, d = put(0, out, 32, 2 * r)
    c.rect(x, y, w, d, INK)
    for i, step in enumerate((2, 4, 5, 4, 3, 3, 2, 1)):
        if i * .5 < 2 * r - .5:
            if w > d:
                c.rect(x, y + i * .5, w, .5, ramp[step])
            else:
                c.rect(x + i * .5, y, .5, d, ramp[step])


def _clamp(c, put, a, ramp=GUN):
    x, y, w, d = put(a, 0, 2.5, 11)
    c.rect(x + .5, y + .5, w, d, INK).bar(x, y, x + w, y + d, ramp, 4)


def pipes(h):
    def draw(c, put):
        _pipe(c, put, .5, 2.2, STEEL)
        _pipe(c, put, 5.5, 2, ORANGE)
        for a in (4, 25):
            _clamp(c, put, a)
    return _along(h, draw)


def pipes_valve(h):
    c = pipes(h)
    x, y = {"s": (16, 7), "n": (16, 25), "e": (7, 16)}[h]
    c.add(circle(x, y, 5.4), GUN, 3, round=1.4)
    c.add(ring(x, y, 4, 1.7), RED, 3, round=.9)
    for a in (0, 60, 120):
        c.flat(turned(box(x - 4, y - .5, x + 4, y + .5), x, y, a), RED[3], only=True)
    c.add(circle(x, y, 1.3), STEEL, 4, round=1)
    return c


def vent(h):
    c = Canvas()
    if h == "e":
        _shadow(c, 0, 5, 9, 22).bar(0, 5, 9.5, 27, STEEL, 4)
        c.rect(1.5, 7, 6, 18, GUN[1])
        ribs(c, 1.5, 7.5, 6, 9, STEEL, 2, 2)
        return screws(c, STEEL, (8, 5.5), (8, 25.5))
    y = 0 if h == "s" else 22
    _shadow(c, 5, y, 22, 9).bar(5, y, 27, y + 10, STEEL, 4)
    c.rect(7, y + 1.5, 18, 7, GUN[1])
    ribs(c, 7.5, y + 1.5, 0, 9, STEEL, 2, 2, 7)
    return screws(c, STEEL, (5.5, y + .5), (25.5, y + .5), (5.5, y + 8.5), (25.5, y + 8.5))


def conduit(h):
    def draw(c, put):
        for i, ramp in enumerate((GUN, YELLOW, BLUE, RED)):
            x, y, w, d = put(0, 1 + i * 1.7, 32, 1.5)
            c.rect(x, y, w, d, ramp[1])
            c.rect(x, y, *((w, .5) if w > d else (.5, d)), ramp[4])
        for a in (2, 13, 24):
            x, y, w, d = put(a, 0, 3, 9)
            c.rect(x + .5, y + .5, w, d, INK).bar(x, y, x + w, y + d, STEEL, 3)
        x, y, w, d = put(17, 0, 6, 11)
        c.rect(x + .5, y + .5, w, d, INK).bar(x, y, x + w, y + d, GUN, 4)
        lamp(c, x + w / 2, y + d / 2, GREEN)
    return _along(h, draw)


def notices(h):
    c, r = Canvas(), Random(4)
    if h == "e":
        x0, y0, x1, y1 = 0, 5, 11, 27
    else:
        x0, x1, y0 = 3, 29, 0 if h == "s" else 19
        y1 = y0 + 13
    _shadow(c, x0, y0, x1 - x0 - .5, y1 - y0 - .5)
    c.bar(x0, y0, x1, y1, BROWN, 2).rect(x0 + 1, y0 + 1, x1 - x0 - 2, y1 - y0 - 2, SAND[2])
    specks(c, box(x0 + 1, y0 + 1, x1 - 1, y1 - 1), 40, SAND[1], SAND[3], seed=3)
    spots = [(1.5, 1.5), (1.5, 9), (5.5, 14)] if h == "e" else [(2, 2), (8, 1.5), (13, 4), (19, 2)]
    for (dx, dy), ramp in zip(spots, (WHITE, YELLOW, WHITE, TEAL)):
        x, y = x0 + dx, y0 + dy
        c.rect(x + .5, y + .5, 4.5, 6, SAND[0]).rect(x, y, 4.5, 6, ramp[5])
        text(c, x + .5, y + 1.5, GUN[3], 3.5, 3, 3.5, seed=r.randrange(99))
        c.pin(RED[3], (x + 2, y + .5))
    return c


PLAIN = (pipes, pipes_valve, vent, conduit, notices)
SIGNS = tuple(MARKS)
