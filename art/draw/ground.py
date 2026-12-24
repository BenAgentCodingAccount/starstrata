"""What is underfoot and overhead: decks, subfloor, rock, space, roofs, and
the walls and rock faces that join up with their neighbours.

A side mask is N = 1, E = 2, S = 4, W = 8: the sides a tile goes on to.
"""
from random import Random

from kit import *

N, E, S, W = 1, 2, 4, 8


def floor():
    """One deck plate, its edges let into the next."""
    c = Canvas()
    c.rect(0, 0, 32, 32, DECK[4])
    c.rect(0, 0, 32, 1, DECK[5]).rect(0, 0, 1, 32, DECK[5])
    c.rect(0, 31, 32, 1, DECK[2]).rect(31, 0, 1, 32, DECK[2])
    c.rect(1, 30, 30, 1, DECK[3]).rect(30, 1, 1, 30, DECK[3])
    for x, y in ((3, 3), (28, 3), (3, 28), (28, 28)):
        c.dot(DECK[2], (x, y)).dot(DECK[5], (x + 1 if x < 9 else x - 1, y))
    return c


def subfloor():
    """Joists and grating, with the floor plate off."""
    c = Canvas()
    c.rect(0, 0, 32, 32, GUN[0])
    for y in range(1, 32, 4):
        c.rect(0, y, 32, 1, GUN[2]).rect(0, y + 1, 32, 1, GUN[1])
    for x in (0, 15, 31):
        w = 2 if x == 15 else 1
        c.rect(x, 0, w, 32, GUN[3])
    c.rect(15, 0, 1, 32, GUN[4]).rect(0, 0, 1, 32, GUN[4])
    for y in (0, 15):
        c.rect(0, y, 32, 1, GUN[4]).rect(0, y + 1, 32, 1, GUN[3])
    c.rect(0, 31, 32, 1, GUN[2])
    for x, y in ((15, 0), (0, 0), (0, 15), (15, 15)):
        c.dot(STEEL[4], (x, y))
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
    for y in range(32):
        for x in range(32):
            d = near(x + .5, y + .5)
            c.dot(SAND[1] if d[0][0] ** .5 + r.random() < 6.4 else BROWN[1], (x, y))
    for _ in range(26):
        x, y = r.randrange(32), r.randrange(32)
        c.dot(SAND[2], (x, y)).dot(BROWN[1], ((x + 1) % 32, (y + 1) % 32))
    for x, y in ((6, 8), (21, 5), (25, 20), (11, 24)):
        c.add(ellipse(x, y, 2.6, 1.8), ROCK, 4, round=1.6)
    return c


def space():
    """Stars, dim and few."""
    c = Canvas()
    c.rect(0, 0, 32, 32, (7, 9, 17))
    for x, y in ((3, 6), (13, 27), (20, 12), (28, 21), (9, 17), (24, 2)):
        c.dot(GUN[2], (x, y))
    c.dot(GUN[4], (17, 4), (29, 29)).dot(BLUE[4], (6, 25))
    c.dot(WHITE[4], (24, 16))
    return c


def _stone(c, seed, base=3):
    """Rock seen from above: lumps with a lit side, seamless."""
    near = _noise(seed, 11)
    for y in range(32):
        for x in range(32):
            (d0, px, py), (d1, _, _) = near(x + .5, y + .5)[:2]
            gap = d1 ** .5 - d0 ** .5
            dx = (x + .5 - px + 16) % 32 - 16
            dy = (y + .5 - py + 16) % 32 - 16
            tone = base + (1 if dx + dy < -4 else 0) - (1 if dx + dy > 4 else 0)
            c.dot(ROCK[max(0, tone - 1 - (gap < .5))] if gap < 1.1 else ROCK[tone], (x, y))


def _rock(mask, face):
    c = Canvas()
    _stone(c, 11, 2)
    face(c)
    # Open sides: a broken edge, lit where it looks up and left.
    r = Random(mask * 7 + 1)
    jag = [r.choice((0, 0, 1, 1, 2)) for _ in range(128)]
    for i in range(32):
        if not mask & S:
            h = 6 + jag[i // 2]
            c.rect(i, 32 - h, 1, 1, ROCK[4])
            c.rect(i, 33 - h, 1, h - 1, ROCK[1])
            c.rect(i, 31, 1, 1, ROCK[0])
        if not mask & N:
            h = jag[32 + i // 2]
            c.rect(i, 0, 1, 1 + h, ROCK[4] if h < 2 else ROCK[3])
            c.rect(i, 1 + h, 1, 1, ROCK[5] if i % 5 else ROCK[4])
            c.rect(i, 0, 1, 1, ROCK[0])
    for i in range(32 if mask & S else 27):
        if not mask & W:
            h = jag[64 + i // 2]
            c.rect(0, i, 1, 1, ROCK[0]).rect(1, i, 1 + h, 1, ROCK[4])
        if not mask & E:
            h = jag[96 + i // 2]
            c.rect(30 - h, i, 1 + h, 1, ROCK[1]).rect(31, i, 1, 1, ROCK[0])
    return c


def rock(mask):
    def face(c):
        c.dot(STEEL[4], (9, 11), (10, 11), (23, 6)).dot(ORANGE[3], (20, 19), (21, 18))
    return _rock(mask, face)


def ore_vein(mask):
    def face(c):
        for a, b in (((4, 9), (12, 4)), ((13, 16), (20, 11)), ((20, 11), (27, 12)), ((6, 22), (13, 20)),
                     ((19, 23), (25, 19))):
            c.add(line(*a, *b, 1.7), PURPLE, 3, round=1.6)
        for x, y in ((8, 6), (17, 13), (24, 11), (9, 21), (22, 21)):
            c.dot(on(PURPLE[5]), (x, y), (x + 1, y)).dot(on(PURPLE[6]), (x, y - 1))
    return _rock(mask, face)


FACE = 12  # How much of a wall's front is seen under its top.


def wall_top(mask, ramp=HULL, base=3):
    """The top of a wall: an even cap, with a rim along each open side."""
    c = Canvas()
    c.rect(0, 0, 32, 32, ramp[base])
    far = 32 if mask & S else 32 - FACE
    if not mask & W:
        c.rect(0, 0, 1, far, ramp[0]).rect(1, 0, 2, far, ramp[base + 2]).rect(3, 0, 1, far, ramp[base - 1])
    if not mask & E:
        c.rect(31, 0, 1, far, ramp[0]).rect(29, 0, 2, far, ramp[base + 1]).rect(28, 0, 1, far, ramp[base - 1])
    l, r = 1 if not mask & W else 0, 31 if not mask & E else 32
    if not mask & N:
        c.rect(l, 0, r - l, 1, ramp[0]).rect(l, 1, r - l, 2, ramp[base + 2])
        c.rect(l and 3, 3, (29 if r == 31 else 32) - (l and 3), 1, ramp[base - 1])
    if not mask & S:
        c.rect(l, far - 2, r - l, 2, ramp[base + 1])
        c.rect(l and 3, far - 3, (29 if r == 31 else 32) - (l and 3), 1, ramp[base - 1])
    return c


def wall(mask):
    c = wall_top(mask)
    mid = 16 if mask & S else 10
    # A seam with a bolt either side, running with the wall.
    if mask & (E | W) or not mask & (N | S):
        c.rect(15, 4 if not mask & N else 0, 1, (32 if mask & S else 17) - (4 if not mask & N else 0), HULL[2])
        c.dot(HULL[5], (12, mid), (19, mid)).dot(HULL[1], (13, mid + 1), (20, mid + 1))
    if mask & (N | S) and not mask & (E | W):
        c.rect(4, 15, 24, 1, HULL[2])
        c.dot(HULL[5], (15, 11)).dot(HULL[1], (16, 12))
        if mask & S:
            c.dot(HULL[5], (15, 20)).dot(HULL[1], (16, 21))
    if not mask & S:
        front(c, mask)
    return c


def front(c, mask, ramp=HULL):
    """The front of a wall, below its cap."""
    y = 32 - FACE
    c.rect(0, y, 32, FACE, ramp[2])
    c.rect(0, y, 32, 1, ramp[0]).rect(0, y + 1, 32, 1, ramp[1])
    for x in (1, 17):
        c.rect(x, y + 3, 14, 6, ramp[3])
        c.rect(x, y + 3, 14, 1, ramp[4]).rect(x, y + 3, 1, 6, ramp[4])
        c.rect(x, y + 8, 14, 1, ramp[1]).rect(x + 13, y + 3, 1, 6, ramp[1])
    c.rect(0, 30, 32, 1, ramp[1]).rect(0, 31, 32, 1, ramp[0])
    if not mask & W:
        c.rect(0, y, 1, FACE, ramp[0])
    if not mask & E:
        c.rect(31, y, 1, FACE, ramp[0])


def roof(mask):
    """A sealed ship or station from above: hull plates, with a raised rim
    where it ends."""
    c = Canvas()
    c.rect(0, 0, 32, 32, HULL[4])
    c.rect(0, 0, 32, 1, HULL[5]).rect(0, 0, 1, 32, HULL[5])
    c.rect(0, 31, 32, 1, HULL[2]).rect(31, 0, 1, 32, HULL[2])
    c.rect(15, 1, 1, 30, HULL[3]).rect(16, 1, 1, 30, HULL[5])
    for x, y in ((3, 3), (12, 3), (19, 3), (28, 3), (3, 28), (12, 28), (19, 28), (28, 28)):
        c.dot(HULL[2], (x, y))
    rim(c, mask)
    return c


def rim(c, mask, ramp=HULL):
    if not mask & N:
        c.rect(0, 0, 32, 1, ramp[0]).rect(0, 1, 32, 3, ramp[6]).rect(0, 4, 32, 1, ramp[2])
    if not mask & S:
        c.rect(0, 27, 32, 1, ramp[5]).rect(0, 28, 32, 3, ramp[3]).rect(0, 31, 32, 1, ramp[0])
    t, b = 0 if mask & N else 1, 32 if mask & S else 31
    if not mask & W:
        c.rect(0, 0, 1, 32, ramp[0]).rect(1, t, 3, b - t, ramp[6]).rect(4, t and 4, 1, b - (t and 4) - (0 if mask & S else 3), ramp[2])
    if not mask & E:
        c.rect(31, 0, 1, 32, ramp[0]).rect(28, t, 3, b - t, ramp[4]).rect(27, t and 4, 1, b - (t and 4) - (0 if mask & S else 3), ramp[2])
