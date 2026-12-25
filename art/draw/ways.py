"""Ways up and down, pipes and cables, and marks laid over a tile."""
from random import Random

from kit import *

from .ground import floor
from .openings import _caution, panes


def _well(c, x0, y0, x1, y1):
    """A hole in the deck with a painted edge."""
    c.rect(x0 - 1, y0 - 1, x1 - x0 + 2, y1 - y0 + 2, INK)
    _caution(c, x0, y0, x1 - x0, y1 - y0)
    c.rect(x0 + 2, y0 + 2, x1 - x0 - 4, y1 - y0 - 4, INK)
    c.rect(x0 + 2, y0 + 2, x1 - x0 - 4, 3, GUN[2])


def _rungs(c, y0, y1, dark=0):
    for x in (11, 20):
        c.rect(x - 1, y0, 1, y1 - y0, INK).rect(x + 2, y0, 1, y1 - y0, INK)
        c.rect(x, y0, 1, y1 - y0, STEEL[5 - dark]).rect(x + 1, y0, 1, y1 - y0, STEEL[3 - dark])
    for y in range(y0 + 2, y1 - 1, 4):
        c.rect(13, y, 7, 1, STEEL[5 - dark]).rect(13, y + 1, 7, 1, STEEL[2 - min(dark, 1)])


def ladder(which):
    c = floor()
    if which == "up":
        c.rect(8, 28, 17, 2, DECK[2])
        c.rect(8, 0, 16, 5, INK).rect(9, 0, 14, 4, GUN[2])
        _rungs(c, 0, 29)
    else:
        _well(c, 5, 5, 27, 29)
        if which == "down":
            _rungs(c, 7, 27, 1)
            _rungs(c, 3, 13)
        else:
            _rungs(c, 0, 27)
    return c


def stairs(c, h, plain=False):
    """Up towards the heading's far side: facing south, down to us."""
    c.rect(0, 0, 32, 32, GUN[1])
    n = 8
    for i in range(n):
        light = i if h != "s" else n - 1 - i
        ramp, tone = STEEL, 2 + (light + 1) // 3
        if h == "e":
            x = i * 4
            c.rect(x, 2, 4, 28, ramp[tone]).rect(x, 2, 1, 28, ramp[min(6, tone + 1)]).rect(x + 3, 2, 1, 28, ramp[tone - 2])
            if plain:
                c.rect(x, 2, 4, 28, ramp[3 + i // 4]).rect(x + 1, 2, 1, 28, ramp[2 + i // 4])
        else:
            y = i * 4 if h == "s" else 28 - i * 4
            c.rect(2, y, 28, 4, ramp[tone]).rect(2, y, 28, 1, ramp[min(6, tone + 1)]).rect(2, y + 3, 28, 1, ramp[tone - 2])
            if plain:
                c.rect(2, y, 28, 4, ramp[3 + light // 4]).rect(2, y + 1, 28, 1, ramp[2 + light // 4])
    if h == "e":
        for y in (0, 29):
            c.rect(0, y, 32, 3, STEEL[3]).rect(0, y, 32, 1, STEEL[5]).rect(0, y + 2, 32, 1, INK)
        _caution(c, 29, 3, 2, 26)
    else:
        for x in (0, 29):
            c.rect(x, 0, 3, 32, STEEL[3]).rect(x, 0, 1, 32, STEEL[5]).rect(x + 2, 0, 1, 32, INK)
        _caution(c, 3, 1 if h == "n" else 0, 26, 2)


def ramp(c, h):
    stairs(c, h, True)


def cable_riser(c):
    c.add(line(16, 2, 16, 16, 2.6), YELLOW, 3, round=2.4)
    for y in (3, 7, 11):
        c.rect(13, y, 6, 1, YELLOW[1])
    c.add(box(6, 12, 26, 19, 1.6), STEEL, 5, round=1.2)
    c.add(ellipse(16, 14.6, 4.4, 1.8), GUN, 3, round=.8)
    c.add(line(16, 10, 16, 14, 2.6), YELLOW, 3, round=2.4, sep=False)
    c.add(box(6, 17, 26, 29, 1), STEEL, 3, round=1.4)
    _caution(c, 8, 26, 16, 2)
    c.flat(poly((17, 18), (12.6, 22), (15.4, 22), (14.4, 25.4), (19, 21), (16.4, 21), (18, 18)), YELLOW[4])


def _run(mask, half, ramp, ring, floored):
    """A pipe: a round run to each side of `mask`."""
    c = floor() if floored else Canvas()
    o = Canvas()
    a, b = 16 - half, 16 + half
    shade = [5, 4] + [3] * (2 * half - 4) + [2, 1]
    shade[-1] = 1
    if mask & 5:
        y0, y1 = (0 if mask & 1 else a), (32 if mask & 4 else b)
        for i, s in enumerate(shade):
            o.rect(a + i, y0, 1, y1 - y0, ramp[s])
    if mask & 10 or not mask:
        x0, x1 = (0 if mask & 8 else a), (32 if mask & 2 else b)
        for i, s in enumerate(shade):
            o.rect(x0, a + i, x1 - x0, 1, ramp[s])
    # Rings, the same way in from every side so that runs meet.
    for bit, spots in ((1, (2, 7)), (4, (24, 29))):
        if mask & bit:
            for y in spots:
                o.rect(a, y, 2 * half, 1, ramp[ring])
    for bit, spots in ((8, (2, 7)), (2, (24, 29))):
        if mask & bit:
            for x in spots:
                o.rect(x, a, 1, 2 * half, ramp[ring])
    o.rect(a, a, 2 * half, 2 * half, ramp[3])
    if mask in (5, 10):
        for i, s in enumerate(shade):
            o.rect(a + i, a, 1, 2 * half, ramp[s]) if mask == 5 else o.rect(a, a + i, 2 * half, 1, ramp[s])
    else:
        o.bar(a, a, b, b, ramp, 4, 1, 3)
        o.bar(a + 2, a + 2, b - 2, b - 2, ramp, 3, 2, 2)
    # Its line, but not where it runs off the tile.
    for (x, y) in list(o.px):
        for dx, dy in ((0, -1), (-1, 0), (1, 0), (0, 1)):
            p = (x + dx, y + dy)
            if p not in o.px and 0 <= p[0] < 32 and 0 <= p[1] < 32:
                c.dot(ramp[0] if dx + dy < 0 else INK, p)
    return c.over(o)


def _lane(mask, at, shades, node):
    """What lies in one lane of the subfloor, run to each side of `mask`:
    from pixel `at` across, `shades` from its lit edge on, with a `node`
    (its middle and its edge) where it ends, forks or lies alone.

    Lanes of a tile: pipes 3 wide from 2, 8, 14, 20 and 26, wires in the
    gaps, so that all of them can run side by side, none on the tile's
    edge."""
    c = Canvas()
    wide = len(shades)
    end = at + wide
    for i, s in enumerate(shades):
        if mask & 5:
            y0, y1 = (0 if mask & 1 else at), (32 if mask & 4 else end)
            c.rect(at + i, y0, 1, y1 - y0, s)
    for i, s in enumerate(shades):
        if mask & 10:
            x0, x1 = (0 if mask & 8 else at), (32 if mask & 2 else end)
            c.rect(x0, at + i, x1 - x0, 1, s)
    if mask in (3, 6, 9, 12):
        c.rect(at, at, wide, wide, shades[0])
    elif mask not in (5, 10):
        lo, hi = max(at - 1, 1), min(end + 1, 31)
        c.rect(lo, lo, hi - lo, hi - lo, node[1])
        c.rect(at, at, wide, wide, node[0])
    return c


# The cable layers: where each runs and its colour.
CABLES = {"cable": (18, YELLOW), "cable2": (6, RED), "cable3": (29, WHITE)}


def cable(name, mask):
    at, ramp = CABLES[name]
    return _lane(mask, at, (ramp[4], ramp[1]), (ramp[5], ramp[1]))


# The pipe layers, the same way, 3 wide.
PIPES = {"pipe_blue": (2, BLUE), "pipe_green": (8, GREEN), "pipe_grey": (14, STEEL),
         "pipe_orange": (20, ORANGE), "pipe_purple": (26, PURPLE)}


# The signal wires, the same way, 1 wide in the gaps.
WIRES = {"wire_pink": (1, FLESH, 4), "wire_teal": (12, TEAL, 4), "wire_lime": (24, GREEN, 5)}


def signal_wire(name, mask):
    at, ramp, shade = WIRES[name]
    return _lane(mask, at, (ramp[shade],), (WHITE[6], ramp[3]))


def layer_pipe(name, mask):
    at, ramp = PIPES[name]
    return _lane(mask, at, (ramp[5], ramp[4], ramp[2]), (ramp[4], ramp[1]))


def pipe(mask):
    return _run(mask, 4, STEEL, 1, True)


def site():
    """Tape round a building site."""
    c = Canvas()
    for i in range(32):
        k = YELLOW[4] if i // 4 % 2 else GUN[1]
        c.dot(k, (i, 0), (i, 1), (31 - i, 31), (31 - i, 30), (0, 31 - i), (1, 31 - i), (31, i), (30, i))
    for x, y in ((0, 0), (26, 0), (0, 26), (26, 26)):
        c.bar(x, y, x + 6, y + 6, ORANGE, 3)
        c.rect(x + 2, y + 2, 2, 2, ORANGE[5])
        c.rect(x, y + 5, 6, 1, INK) if y else None
    return c


def open_edge(mask):
    """The cut edge of the deck round a hole, by the sides that have deck."""
    c = Canvas()
    def strip(put):
        for i in range(32):
            put(i, 0, DECK[5]); put(i, 1, DECK[3])
            put(i, 2, YELLOW[3] if i // 4 % 2 else GUN[1])
            put(i, 3, INK)
    if mask & 1:
        strip(lambda i, d, k: c.dot(k, (i, d)))
        # The far side's thickness shows under it.
        c.rect(0, 4, 32, 3, GUN[2]).rect(0, 4, 32, 1, GUN[3]).rect(0, 7, 32, 1, INK)
    if mask & 8:
        strip(lambda i, d, k: c.dot(k, (d, i)))
    if mask & 2:
        strip(lambda i, d, k: c.dot(DECK[4] if d == 0 else k, (31 - d, i)))
    if mask & 4:
        strip(lambda i, d, k: c.dot(DECK[4] if d == 0 else k, (i, 31 - d)))
    return c


# -- damage ------------------------------------------------------------------

def _crack(c, r, x, y, steps, dark, light=None):
    dx, dy = r.choice(((1, 0), (0, 1), (-1, 0), (0, -1)))
    for _ in range(steps):
        if not (2 <= x < 30 and 2 <= y < 30):
            break
        c.dot(dark, (x, y))
        if light:
            c.px.setdefault((x + 1, y + 1), light)
        if r.random() < .45:
            dx, dy = (dy, dx) if r.random() < .5 else (-dy, -dx)
        x, y = x + dx + (r.random() < .3) * r.choice((-1, 1)), y + dy


def damage_glass(stage, up=False):
    c = Canvas()
    r = Random(4)
    hubs = ((9, 14), (23, 20), (22, 12), (8, 22))[:(1, 2, 4)[stage]]
    if up:
        hubs = [(y, x) for x, y in hubs]
    for hx, hy in hubs:
        for a in range(0, 360, 60 if stage else 90):
            from math import cos, sin, radians
            ln = (4, 6, 7)[stage] * r.uniform(.6, 1.2)
            t = radians(a + r.uniform(-20, 20))
            c.flat(line(hx, hy, hx + ln * cos(t), hy + ln * sin(t), .55), WHITE[6])
        c.dot(WHITE[2], (hx + 1, hy + 1)).dot(INK, (hx, hy)) if stage else c.dot(WHITE[2], (hx + 1, hy + 1))
    glass = [box(*b) for b in panes(up)]
    for p in [p for p in c.px if min(g(p[0] + .5, p[1] + .5) for g in glass) > 0]:
        del c.px[p]
    return c


def damage_structure(stage):
    c = Canvas()
    r = Random(9)
    for x, y, n in ((8, 9, 9), (21, 18, 9), (13, 22, 12), (24, 7, 12), (6, 18, 14), (17, 12, 16))[:(2, 4, 6)[stage]]:
        _crack(c, r, x, y, n, INK, HULL[5])
    if stage:
        for x, y, s in ((20, 10, 3), (10, 19, 3.4), (22, 22, 5))[:stage + 1]:
            c.flat(ellipse(x, y, s + 1, s), HULL[1])
            c.flat(ellipse(x, y, s, s - 1), INK)
            c.flat(line(x - s, y + s, x + s, y + s - .5, .6), HULL[6])
    if stage == 2:
        c.flat(poly((7, 7), (14, 5), (18, 10), (15, 16), (8, 14)), INK)
        c.flat(line(9, 6.6, 14, 14, .8), STEEL[4])
        c.flat(line(14, 6, 16.6, 13, .6), STEEL[2])
        c.dot(ORANGE[4], (11, 13), (15, 8), (22, 21)).dot(YELLOW[5], (12, 12))
    return c


def damage_machine(stage):
    c = Canvas()
    r = Random(21)
    for x, y, n in ((9, 15, 7), (22, 23, 7), (20, 13, 10), (8, 24, 9))[:stage + 2]:
        _crack(c, r, x, y, n, INK, STEEL[5])
    c.flat(ellipse(24, 8, 2.4, 1.8), GUN[1])
    if stage:
        c.flat(poly((11, 15), (17, 13), (20, 18), (15, 22), (10, 20)), INK)
        for p, k in ((((12, 15), (14, 18), (12, 23)), RED), (((16, 14), (17, 19), (19, 23)), YELLOW)):
            c.flat(curve(*p, .6), k[3])
        c.dot(YELLOW[6], (15, 17)).dot(ORANGE[4], (14, 16), (16, 18))
    if stage == 2:
        c.flat(poly((19, 20), (26, 18), (27, 26), (21, 27)), INK)
        c.flat(ellipse(9, 10, 4.6, 2.6), GUN[0])
        c.flat(curve((21, 21), (24, 23), (23, 27), .6), BLUE[4])
        c.flat(curve((24, 20), (26, 23), (25, 26), .6), GREEN[4])
        c.dot(ORANGE[4], (22, 24), (13, 20)).dot(YELLOW[5], (23, 22))
    return c
