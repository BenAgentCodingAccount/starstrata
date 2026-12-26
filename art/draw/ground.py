"""What is underfoot and overhead: decks, subfloor, rock, space, roofs, and
the walls and rock faces that join up with their neighbours.

A side mask is N = 1, E = 2, S = 4, W = 8: the sides a tile goes on to.
"""
from random import Random

from kit import *

N, E, S, W = 1, 2, 4, 8


def floor():
    """One deck plate, its edges let into the next. Calm: it is seen by the
    hundred."""
    c = Canvas()
    c.rect(0, 0, 32, 32, DECK[4])
    c.rect(0, 0, 32, .5, DECK[5]).rect(0, 0, .5, 32, DECK[5])
    c.rect(0, 31.5, 32, .5, DECK[1]).rect(31.5, 0, .5, 32, DECK[1])
    c.rect(.5, 31, 31, .5, DECK[3]).rect(31, .5, .5, 31, DECK[3])
    for x, y in ((3, 3), (28, 3), (3, 28), (28, 28)):
        c.rect(x, y, 1, 1, DECK[3]).pin(DECK[5], (x, y)).pin(DECK[2], (x + .5, y + .5))
    # Where the plate was brushed.
    for x, y, w in ((8, 9.5, 2.5), (20, 14, 2), (13, 22.5, 3)):
        c.rect(x, y, w, .5, DECK[5])
    return c


def subfloor():
    """Joists and grating, with the floor plate off."""
    c = Canvas()
    c.rect(0, 0, 32, 32, GUN[0])
    for y in range(1, 32, 4):
        c.rect(0, y, 32, 1.5, GUN[1]).rect(0, y, 32, .5, GUN[2])
        for x in range(2, 32, 4):
            c.pin(INK, (x, y + .5))
    for x in range(2, 32, 4):
        c.rect(x + 1, 0, .5, 32, GUN[1])
    for x in (0, 15, 31):
        w = 2 if x == 15 else 1
        c.rect(x, 0, w, 32, GUN[3])
    c.rect(15, 0, .5, 32, GUN[5]).rect(0, 0, .5, 32, GUN[4]).rect(16.5, 0, .5, 32, GUN[1])
    for y in (0, 15):
        c.rect(0, y, 32, 2, GUN[3]).rect(0, y, 32, .5, GUN[5]).rect(0, y + 1.5, 32, .5, GUN[1])
    c.rect(0, 31, 32, 1, GUN[2])
    for x in (4, 11, 20, 27):
        for y in (15.5, .5):
            c.pin(GUN[1], (x, y)).pin(GUN[5], (x + .5, y))
    screws(c, STEEL, (15.5, .5), (15.5, 15.5), (0, .5), (0, 15.5))
    return c


def _noise(seed, n, w=32):
    """Seamless blobs: `n` random points, each with its strength."""
    r = Random(seed)
    pts = [(r.uniform(0, w), r.uniform(0, w), r.uniform(.5, 1)) for _ in range(n)]

    def near(x, y):
        best = []
        for px, py, k in pts:
            dx, dy = abs(x - px), abs(y - py)
            dx, dy = min(dx, w - dx), min(dy, w - dy)
            best.append((dx * dx + dy * dy, px, py))
        best.sort()
        return best
    return near


def ground():
    """Bare soil."""
    c = Canvas()
    near = _noise(5, 9)
    r = Random(3)
    for y in halves(32):
        for x in halves(32):
            d = near(x + .25, y + .25)
            c.pin(SAND[1] if d[0][0] ** .5 + r.random() < 6.4 else BROWN[1], (x, y))
    for i in range(70):
        x, y = r.randrange(64) / 2, r.randrange(64) / 2
        c.pin(SAND[2 + (i % 5 == 0)], (x, y)).pin(BROWN[i % 2], ((x + .5) % 32, (y + .5) % 32))
    for x, y, k in ((6, 8, 2.6), (21, 5, 2), (25, 20, 2.6), (11, 24, 2.2), (16, 14, 1.1), (28, 11, .9), (4, 17, 1)):
        c.add(ellipse(x, y, k, k * .7), ROCK, 4, round=1.4)
        if k > 2:
            c.pin(ROCK[2], (x + .5, y), (x + 1, y + .5)).pin(ROCK[6], (x - 1, y - 1))
    return c


def space():
    """Stars, dim and few."""
    c = Canvas()
    c.rect(0, 0, 32, 32, (7, 9, 17))
    c.pin(GUN[3], (3, 6), (13.5, 27), (20, 12.5), (28, 21), (9.5, 17), (24, 2), (30, 8.5), (6.5, 12), (18, 20.5))
    c.pin(GUN[5], (17, 4), (29.5, 29), (11, 9.5)).dot(BLUE[3], (6, 25)).pin(BLUE[5], (6, 25))
    c.pin(WHITE[5], (24, 16)).pin(GUN[3], (23.5, 16), (24.5, 16), (24, 15.5), (24, 16.5))
    return c


def _stone(c, seed, base=3):
    """Rock seen from above: lumps with a lit side, seamless."""
    near = _noise(seed, 13)
    r = Random(seed)
    for y in halves(32):
        for x in halves(32):
            (d0, px, py), (d1, _, _) = near(x + .25, y + .25)[:2]
            gap = d1 ** .5 - d0 ** .5
            dx = (x + .25 - px + 16) % 32 - 16
            dy = (y + .25 - py + 16) % 32 - 16
            lean = dx + dy + r.uniform(-.8, .8)
            tone = base + (1 if lean < -4 else 0) - (1 if lean > 4 else 0)
            if gap < .8:
                c.pin(ROCK[max(0, base - 1 - (gap < .4))], (x, y))
            else:
                # The upper left of each lump catches the light.
                c.pin(ROCK[tone + (gap < 1.4 and dx + dy < -2)], (x, y))
    for _ in range(26):
        x, y = r.randrange(60) / 2, r.randrange(60) / 2
        c.pin(ROCK[base + 1], (x, y)).pin(ROCK[base - 1], (x + .5, y + .5))


def _rock(mask, face):
    c = Canvas()
    _stone(c, 11, 2)
    face(c)
    # Open sides: a broken edge, lit where it looks up and left.
    r = Random(mask * 7 + 1)
    jag = [r.choice((0, 0, .5, 1, 1, 1.5, 2)) for _ in range(256)]
    for n, i in enumerate(halves(32)):
        if not mask & S:
            h = 6 + jag[n // 3]
            c.rect(i, 32 - h, .5, h, ROCK[1]).rect(i, 32 - h, .5, 1, ROCK[4]).rect(i, 32 - h, .5, .5, ROCK[5])
            # Lines down the face.
            k = jag[200 + n // 5]
            c.rect(i, 34.5 - h + k, .5, 1 + k, ROCK[2 if n // 5 % 2 else 0])
            c.rect(i, 31, .5, 1, ROCK[0])
        if not mask & N:
            h = jag[64 + n // 3]
            c.rect(i, 0, .5, .5, ROCK[0]).rect(i, .5, .5, .5 + h, ROCK[4]).rect(i, 1 + h, .5, .5, ROCK[5 if n % 7 else 3])
    for n, i in enumerate(halves(32 if mask & S else 27)):
        if not mask & W:
            h = jag[128 + n // 3]
            c.rect(0, i, .5, .5, ROCK[0]).rect(.5, i, 1 + h, .5, ROCK[4]).rect(1.5 + h, i, .5, .5, ROCK[1])
        if not mask & E:
            h = jag[172 + n // 3]
            c.rect(30.5 - h, i, 1 + h, .5, ROCK[1]).rect(31.5, i, .5, .5, ROCK[0]).rect(30 - h, i, .5, .5, ROCK[3])
    return c


def rock(mask):
    def face(c):
        for x, y, ramp in ((9, 11, STEEL), (23, 6, STEEL), (20, 19, ORANGE)):
            c.pin(ramp[3], (x, y), (x + .5, y), (x + 1, y - .5), (x + .5, y + .5)).pin(ramp[5], (x + .5, y - .5))
    return _rock(mask, face)


def ore_vein(mask):
    def face(c):
        for a, b in (((4, 9), (12, 4)), ((13, 16), (20, 11)), ((20, 11), (27, 12)), ((6, 22), (13, 20)),
                     ((19, 23), (25, 19))):
            c.add(line(*a, *b, 1.7), PURPLE, 3, round=1.6)
        # Crystals standing out of it.
        for x, y in ((8, 6.5), (17, 13.5), (24, 11.5), (9.5, 21.5), (22, 21.5)):
            c.add(poly((x - 1.4, y + 1), (x - .8, y - 1.6), (x + .2, y - 2.6), (x + 1.2, y - 1), (x + 1.4, y + 1)), PURPLE, 4, round=.8)
            c.flat(line(x - .3, y - 1.8, x - .5, y + .4, .3), on(PURPLE[6])).flat(line(x + .5, y - 1, x + .6, y + .4, .3), on(PURPLE[5]))
    return _rock(mask, face)


FACE = 12  # How much of a wall's front is seen under its top.


def wall_top(mask, ramp=HULL, base=3):
    """The top of a wall: an even cap, with a rim along each open side."""
    c = Canvas()
    c.rect(0, 0, 32, 32, ramp[base])
    far = 32 if mask & S else 32 - FACE
    if not mask & W:
        c.rect(0, 0, .5, far, ramp[0]).rect(.5, 0, 2.5, far, ramp[base + 2]).rect(.5, 0, .5, far, ramp[base + 3])
        c.rect(3, 0, .5, far, ramp[base - 2])
    if not mask & E:
        c.rect(31.5, 0, .5, far, ramp[0]).rect(29, 0, 2.5, far, ramp[base + 1]).rect(31, 0, .5, far, ramp[base - 1])
        c.rect(28.5, 0, .5, far, ramp[base - 2])
    l, r = .5 if not mask & W else 0, 31.5 if not mask & E else 32
    if not mask & N:
        c.rect(l, 0, r - l, .5, ramp[0]).rect(l, .5, r - l, 2.5, ramp[base + 2]).rect(l, .5, r - l, .5, ramp[base + 3])
        c.rect(l and 3, 3, (29 if r == 31.5 else 32) - (l and 3), .5, ramp[base - 2])
    if not mask & S:
        c.rect(l, far - 2, r - l, 2, ramp[base + 1]).rect(l, far - 2, r - l, .5, ramp[base + 2])
        c.rect(l and 3, far - 2.5, (29 if r == 31.5 else 32) - (l and 3), .5, ramp[base - 1])
    return c


def _plate(c, x0, y0, x1, y1, ramp=HULL, base=3):
    """A plate let into a wall's top, a screw in each corner."""
    w, h = x1 - x0, y1 - y0
    c.rect(x0, y0, w, .5, ramp[base - 1]).rect(x0, y0, .5, h, ramp[base - 1])
    c.rect(x0, y1 - .5, w, .5, ramp[base + 1]).rect(x1 - .5, y0, .5, h, ramp[base + 1])
    screws(c, ramp, *((x, y) for x in (x0 + 1.5, x1 - 2.5) for y in (y0 + 1.5, y1 - 2.5)))


def wall(mask):
    c = wall_top(mask)
    top, end = 1.5 if mask & N else 5, 30.5 if mask & S else 16
    # Plates with a seam between them, running with the wall.
    if mask & (E | W) or not mask & (N | S):
        c.rect(15.5, 0 if mask & N else 3.5, .5, (32 if mask & S else 17.5) - (0 if mask & N else 3.5), HULL[1])
        c.rect(16, 0 if mask & N else 3.5, .5, (32 if mask & S else 17.5) - (0 if mask & N else 3.5), HULL[4])
        _plate(c, 1.5 if mask & W else 5, top, 14, end)
        _plate(c, 18, top, 30.5 if mask & E else 27, end)
    else:
        if mask & S:
            c.rect(3.5, 15.5, 25, .5, HULL[1]).rect(3.5, 16, 25, .5, HULL[4])
            _plate(c, 5, top, 27, 14)
            _plate(c, 5, 18, 27, 30.5)
        else:
            _plate(c, 5, top, 27, end)
    if not mask & S:
        front(c, mask)
    return c


def front(c, mask, ramp=HULL):
    """The front of a wall, below its cap."""
    y = 32 - FACE
    c.rect(0, y, 32, FACE, ramp[2])
    c.rect(0, y, 32, .5, ramp[0]).rect(0, y + .5, 32, 1, ramp[1])
    for x in (1, 17):
        c.rect(x, y + 2.5, 14, 7, ramp[3])
        c.rect(x, y + 2.5, 14, .5, ramp[5]).rect(x, y + 2.5, .5, 7, ramp[4])
        c.rect(x, y + 9, 14, .5, ramp[1]).rect(x + 13.5, y + 2.5, .5, 7, ramp[1])
        for a in (1, 12.5):
            for b in (y + 3.5, y + 8):
                c.pin(ramp[5], (x + a, b)).pin(ramp[1], (x + a + .5, b + .5))
    ribs(c, 4.5, y + 4, 7, 4, ramp, 2)
    c.rect(20, y + 5, 5, 2.5, ramp[2]).rect(20, y + 5, 5, .5, ramp[1]).rect(20.5, y + 6, 3, .5, YELLOW[3])
    c.rect(26.5, y + 5, 1.5, 2.5, ramp[4]).rect(26.5, y + 7, 1.5, .5, ramp[1])
    c.rect(0, 30, 32, 1.5, ramp[1]).rect(0, 30, 32, .5, ramp[3]).rect(0, 31.5, 32, .5, ramp[0])
    if not mask & W:
        c.rect(0, y, .5, FACE, ramp[0])
    if not mask & E:
        c.rect(31.5, y, .5, FACE, ramp[0])


def roof(mask):
    """A sealed ship or station from above: hull plates, with a raised rim
    where it ends."""
    c = Canvas()
    c.rect(0, 0, 32, 32, HULL[4])
    for x in (0, 16):
        c.rect(x, 0, .5, 32, HULL[5]).rect(x + 15.5, 0, .5, 32, HULL[2])
    c.rect(0, 0, 32, .5, HULL[5]).rect(0, 31.5, 32, .5, HULL[2])
    screws(c, HULL, *((x, y) for x in (2, 13, 18, 29) for y in (2, 29)))
    screws(c, HULL, (2, 15.5), (13, 15.5), (18, 15.5), (29, 15.5))
    c.rect(20.5, 11, 6, 9, HULL[3]).rect(20.5, 11, 6, .5, HULL[2]).rect(20.5, 19.5, 6, .5, HULL[5])
    ribs(c, 21.5, 13, 4, 3, HULL, 3, 2)
    text(c, 4.5, 24.5, HULL[3], 6, 4)
    rim(c, mask)
    return c


def rim(c, mask, ramp=HULL):
    if not mask & N:
        c.rect(0, 0, 32, .5, ramp[0]).rect(0, .5, 32, 3.5, ramp[5]).rect(0, .5, 32, 1, ramp[6]).rect(0, 4, 32, .5, ramp[1])
    if not mask & S:
        c.rect(0, 27, 32, .5, ramp[6]).rect(0, 27.5, 32, 4, ramp[3]).rect(0, 30.5, 32, 1, ramp[2]).rect(0, 31.5, 32, .5, ramp[0])
    t, b = 0 if mask & N else .5, 32 if mask & S else 31.5
    if not mask & W:
        y = t and 4
        c.rect(0, 0, .5, 32, ramp[0]).rect(.5, t, 3.5, b - t, ramp[5]).rect(.5, t, 1, b - t, ramp[6])
        c.rect(4, y, .5, (32 if mask & S else 28) - y, ramp[1])
    if not mask & E:
        y = t and 4
        c.rect(31.5, 0, .5, 32, ramp[0]).rect(28, t, 3.5, b - t, ramp[4]).rect(30.5, t, 1, b - t, ramp[3])
        c.rect(27.5, y, .5, (32 if mask & S else 28) - y, ramp[1])
    # Bolts along it.
    for i in (8, 24):
        for side, p in ((N, (i, 2)), (S, (i, 28.5)), (W, (2, i)), (E, (29, i))):
            if not mask & side:
                screws(c, ramp, p)
