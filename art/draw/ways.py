"""Ways up and down, pipes and cables, and marks laid over a tile."""
from math import cos, pi, sin
from random import Random

from kit import *

from .ground import floor
from .openings import _caution, panes


def _well(c, x0, y0, x1, y1):
    """A hole in the deck with a painted edge."""
    c.rect(x0 - .5, y0 - .5, x1 - x0 + 1, y1 - y0 + 1, INK)
    _caution(c, x0, y0, x1 - x0, y1 - y0)
    c.rect(x0 + 2, y0 + 2, x1 - x0 - 4, y1 - y0 - 4, INK)
    c.rect(x0 + 2.5, y0 + 2.5, x1 - x0 - 5, 3, GUN[2]).rect(x0 + 2.5, y0 + 2.5, x1 - x0 - 5, .5, GUN[4])
    c.rect(x0 + 2.5, y0 + 4, x1 - x0 - 5, .5, GUN[1])


def _rungs(c, y0, y1, dark=0):
    for x in (11, 20):
        c.rect(x - .5, y0, .5, y1 - y0, INK).rect(x + 2, y0, .5, y1 - y0, INK)
        c.rect(x, y0, 2, y1 - y0, STEEL[4 - dark]).rect(x, y0, .5, y1 - y0, STEEL[6 - dark])
        c.rect(x + 1.5, y0, .5, y1 - y0, STEEL[2 - min(dark, 1)])
    for y in range(y0 + 2, y1 - 1, 4):
        c.rect(13, y, 7, 1.5, STEEL[4 - dark]).rect(13, y, 7, .5, STEEL[6 - dark]).rect(13, y + 1.5, 7, .5, STEEL[1])
        for x in halves(6):
            if x % 1 == 0:
                c.pin(STEEL[2 - min(dark, 1)], (13.5 + x, y + 1))
        c.pin(STEEL[1], (11.5, y + .5), (21, y + .5))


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
        tone = 3 + light // 4 if plain else 2 + (light + 1) // 3
        face, lip, under = STEEL[tone], STEEL[min(6, tone + 1)], STEEL[tone - 2]
        # `put` lays a strip across the way up, from `a` along it.
        if h == "e":
            def put(a, w, colour, i=i, s=2, t=28):
                c.rect(i * 4 + a, s, w, t, colour)
        else:
            y = i * 4 if h == "s" else 28 - i * 4

            def put(a, w, colour, y=y, s=2, t=28):
                c.rect(s, y + a, t, w, colour)
        put(0, 4, face)
        if plain:
            put(1, .5, STEEL[tone - 1])
            put(1.5, .5, lip)
            put(3, .5, STEEL[tone - 1])
        else:
            put(0, .5, lip)
            put(3, 1, under)
            # Grip in the tread, a bright strip on its edge.
            for s in range(5, 26, 3):
                put(1.5, .5, STEEL[tone - 1], s=s, t=1.5)
            put(2.5, .5, YELLOW[3] if i in (0, n - 1) else lip)
    if h == "e":
        for y in (0, 29):
            c.rect(0, y, 32, 3, STEEL[3]).rect(0, y, 32, .5, STEEL[6]).rect(0, y + 1.5, 32, .5, STEEL[2]).rect(0, y + 2.5, 32, .5, INK)
            screws(c, STEEL, (3, y + .5), (15.5, y + .5), (27, y + .5))
        _caution(c, 29, 3, 2, 26)
    else:
        for x in (0, 29):
            c.rect(x, 0, 3, 32, STEEL[3]).rect(x, 0, .5, 32, STEEL[6]).rect(x + 1.5, 0, .5, 32, STEEL[2]).rect(x + 2.5, 0, .5, 32, INK)
            screws(c, STEEL, (x + .5, 3), (x + .5, 15.5), (x + .5, 27))
        _caution(c, 3, 1 if h == "n" else 0, 26, 2)


def ramp(c, h):
    stairs(c, h, True)


def cable_riser(c):
    c.add(line(16, 2, 16, 16, 2.6), YELLOW, 3, round=2.4)
    for y in halves(5):
        c.rect(13.5, 2.5 + y * 2, 5, .5, YELLOW[1])
    c.add(box(6, 12, 26, 19, 1.6), STEEL, 5, round=1.2)
    c.add(ellipse(16, 14.6, 4.4, 1.8), GUN, 3, round=.8)
    c.add(line(16, 10, 16, 14, 2.6), YELLOW, 3, round=2.4, sep=False)
    c.rect(13.5, 11, 5, .5, YELLOW[1]).rect(13.5, 12.5, 5, .5, YELLOW[1])
    c.add(box(6, 17, 26, 29, 1), STEEL, 3, round=1.4)
    screws(c, STEEL, (7.5, 18.5), (23.5, 18.5), (8, 13.5), (23, 13.5))
    ribs(c, 20.5, 20.5, 3.5, 3, STEEL)
    text(c, 8, 21, STEEL[5], 3, 2.5, 3)
    _caution(c, 8, 26, 16, 2)
    c.flat(poly((17, 18), (12.6, 22), (15.4, 22), (14.4, 25.4), (19, 21), (16.4, 21), (18, 18)), INK)
    c.flat(poly((16.8, 18.8), (13.4, 21.6), (16, 21.6), (15.2, 24.2), (18.2, 21.4), (15.8, 21.4), (17.4, 18.8)), YELLOW[5])


def _run(mask, half, ramp, ring, floored):
    """A pipe: a round run to each side of `mask`."""
    c = floor() if floored else Canvas()
    o = Canvas()
    a, b = 16 - half, 16 + half
    shade = [4, 5, 6, 5, 4, 4] + [3] * (4 * half - 11) + [2, 2, 2, 1, 1]

    def ring_at(x, y, w, h):
        """A collar: lit on its near side, a line on its far one."""
        o.rect(x, y, w, h, ramp[ring + 1])
        if w < h:
            o.rect(x, y, .5, h, ramp[5]).rect(x + w - .5, y, .5, h, ramp[0]).rect(x, y, w, .5, ramp[4])
        else:
            o.rect(x, y, w, .5, ramp[5]).rect(x, y + h - .5, w, .5, ramp[0]).rect(x, y, .5, h, ramp[4])
    if mask & 5:
        y0, y1 = (0 if mask & 1 else a), (32 if mask & 4 else b)
        for i, s in enumerate(shade):
            o.rect(a + i / 2, y0, .5, y1 - y0, ramp[s])
    if mask & 10 or not mask:
        x0, x1 = (0 if mask & 8 else a), (32 if mask & 2 else b)
        for i, s in enumerate(shade):
            o.rect(x0, a + i / 2, x1 - x0, .5, ramp[s])
    # Rings, the same way in from every side so that runs meet.
    for bit, spots in ((1, (2, 7)), (4, (23.5, 28.5))):
        if mask & bit:
            for y in spots:
                ring_at(a, y, 2 * half, 1.5)
    for bit, spots in ((8, (2, 7)), (2, (23.5, 28.5))):
        if mask & bit:
            for x in spots:
                ring_at(x, a, 1.5, 2 * half)
    if mask in (5, 10):
        text(o, 14 if mask == 5 else 13, 16, ramp[1], 4 if mask == 5 else 6)
    else:
        o.rect(a, a, 2 * half, 2 * half, ramp[4]).rect(a, a, 2 * half, .5, ramp[6]).rect(a, a, .5, 2 * half, ramp[5])
        o.rect(a, b - .5, 2 * half, .5, ramp[1]).rect(b - .5, a, .5, 2 * half, ramp[1])
        o.add(circle(16, 16, half - 1.6), ramp, 3, round=1)
        screws(o, ramp, (a + .5, a + .5), (b - 1.5, a + .5), (a + .5, b - 1.5), (b - 1.5, b - 1.5))
    # Its line, but not where it runs off the tile.
    for x, y in list(o.px):
        for dx, dy in ((0, -1), (-1, 0), (1, 0), (0, 1)):
            p = (x + dx, y + dy)
            if p not in o.px and 0 <= p[0] < c.w and 0 <= p[1] < c.h:
                c.px[p] = ramp[0] if dx + dy < 0 else INK
    return c.over(o)


def _lane(mask, at, shades, node):
    """What lies in one lane of the subfloor, run to each side of `mask`:
    from `at` units across, `shades` from its lit edge on, half a unit each,
    with a `node` (its middle, its edge and its shine) where it ends, forks or
    lies alone.

    Lanes of a tile: pipes 3 wide from 2, 8, 14, 20 and 26, wires in the
    gaps, so that all of them can run side by side, none on the tile's
    edge."""
    c = Canvas()
    wide = len(shades) / 2
    end = at + wide
    for i, s in enumerate(shades):
        if mask & 5:
            y0, y1 = (0 if mask & 1 else at), (32 if mask & 4 else end)
            c.rect(at + i / 2, y0, .5, y1 - y0, s)
    for i, s in enumerate(shades):
        if mask & 10:
            x0, x1 = (0 if mask & 8 else at), (32 if mask & 2 else end)
            c.rect(x0, at + i / 2, x1 - x0, .5, s)
    if mask in (3, 6, 9, 12):
        # A bend: each shade goes on from one run into the other.
        n = len(shades)
        for i in range(n):
            for j in range(n):
                if mask == 6:
                    k = min(i, j)
                elif mask == 9:
                    k = max(i, j)
                elif mask == 3:
                    k = i if i < n - 1 - j else j
                else:
                    k = j if j < n - 1 - i else i
                c.rect(at + i / 2, at + j / 2, .5, .5, shades[k])
    elif mask not in (5, 10):
        lo, hi = max(at - 1, 1), min(end + 1, 31)
        c.rect(lo, lo, hi - lo, hi - lo, node[1])
        c.rect(lo + .5, lo + .5, hi - lo - 1, hi - lo - 1, node[0])
        c.rect(lo + .5, lo + .5, hi - lo - 1, .5, node[2]).rect(lo + .5, lo + .5, .5, hi - lo - 1, node[2])
    return c


# The cable layers: where each runs and its colour.
CABLES = {"cable": (18, YELLOW), "cable2": (6, RED), "cable3": (29, WHITE)}


def _along(mask, at, wide, near, thick):
    """Where a band goes round each arm of a lane, `near` its end: a box, the
    same way in from every side so that runs meet. None on an arm too short
    for it."""
    far, end = 32 - near - thick, at + wide
    whole = mask in (5, 10)
    for bit, spot, fits in ((1, (at, near, wide, thick), near + thick < at), (4, (at, far, wide, thick), far > end),
                            (8, (near, at, thick, wide), near + thick < at), (2, (far, at, thick, wide), far > end)):
        if mask & bit and (whole or fits):
            yield spot


def cable(name, mask):
    at, ramp = CABLES[name]
    c = _lane(mask, at, (ramp[5], ramp[4], ramp[3], ramp[1]), (ramp[4], ramp[1], ramp[6]))
    for spot in _along(mask, at, 2, 5, .5):
        c.rect(*spot, ramp[1])
    return c


# The pipe layers, the same way, 3 wide.
PIPES = {"pipe_blue": (2, BLUE), "pipe_green": (8, GREEN), "pipe_grey": (14, STEEL),
         "pipe_orange": (20, ORANGE), "pipe_purple": (26, PURPLE)}


# The signal wires, the same way, 1 wide in the gaps.
WIRES = {"wire_pink": (1, FLESH, 4), "wire_teal": (12, TEAL, 4), "wire_lime": (24, GREEN, 5)}


def signal_wire(name, mask):
    at, ramp, shade = WIRES[name]
    return _lane(mask, at, (ramp[shade + 1], ramp[shade - 1]), (WHITE[6], ramp[3], WHITE[6]))


def layer_pipe(name, mask):
    at, ramp = PIPES[name]
    c = _lane(mask, at, (ramp[4], ramp[6], ramp[5], ramp[4], ramp[3], ramp[1]), (ramp[4], ramp[1], ramp[6]))
    for x, y, w, h in _along(mask, at, 3, 3, 1):
        flat = w > h
        c.rect(x, y, w if flat else .5, .5 if flat else h, ramp[5])
        c.rect(x if flat else x + .5, y + .5 if flat else y, w if flat else .5, .5 if flat else h, ramp[1])
    return c


def pipe(mask):
    return _run(mask, 4, STEEL, 1, True)


def site():
    """Tape round a building site."""
    c = Canvas()
    for i in halves(32):
        for d in halves(2):
            c.pin(YELLOW[4] if (i + d) // 4 % 2 else GUN[1], (i, d), (31.5 - i, 31.5 - d), (d, 31.5 - i), (31.5 - d, i))
    for x, y in ((0, 0), (26, 0), (0, 26), (26, 26)):
        c.rect(x, y, 6, 6, INK)
        c.add(box(x + .3, y + .3, x + 5.7, y + 5.7, .6), ORANGE, 3, round=1, sep=False)
        c.add(circle(x + 3, y + 3, 1.7), ORANGE, 4, round=.8)
        c.pin(ORANGE[6], (x + 2, y + 2)).rect(x + 2.5, y + 2.5, 1, 1, ORANGE[1])
    return c


def open_edge(mask):
    """The cut edge of the deck round a hole, by the sides that have deck."""
    c = Canvas()

    def strip(put, top):
        for i in halves(32):
            for d, k in ((0, top), (.5, DECK[4]), (1, DECK[3]), (1.5, DECK[1]), (3, INK), (3.5, INK)):
                put(i, d, k)
            for d in (2, 2.5):
                put(i, d, YELLOW[3] if (i + d) // 4 % 2 else GUN[1])
    if mask & 1:
        strip(lambda i, d, k: c.pin(k, (i, d)), DECK[5])
        # The far side's thickness shows under it.
        c.rect(0, 4, 32, 3, GUN[2]).rect(0, 4, 32, .5, GUN[4]).rect(0, 7, 32, 1, INK)
        for x in range(2, 32, 4):
            c.rect(x, 5, 2, 1, GUN[1]).rect(x, 6, 2, .5, GUN[3])
    if mask & 8:
        strip(lambda i, d, k: c.pin(k, (d, i)), DECK[5])
    if mask & 2:
        strip(lambda i, d, k: c.pin(k, (31.5 - d, i)), DECK[4])
    if mask & 4:
        strip(lambda i, d, k: c.pin(k, (i, 31.5 - d)), DECK[4])
    return c


# -- damage ------------------------------------------------------------------

def _crack(c, r, x, y, steps, dark, light=None):
    """A thin line that wanders off, thickest where it starts."""
    way = r.uniform(0, 2 * pi)
    for i in range(steps * 2):
        if not (2 <= x < 30 and 2 <= y < 30):
            break
        c.pin(dark, (x, y))
        if i < steps:
            c.pin(dark, (x + .5, y))
        if light:
            c.px.setdefault((int(x * c.fine) + 1, int(y * c.fine) + 1), light)
        if r.random() < .3:
            way += r.uniform(-1.1, 1.1)
        x, y = x + cos(way) * .5, y + sin(way) * .5
        if i == steps:
            fork = way + r.choice((-1, 1)) * .9
            for j in range(steps // 2):
                c.pin(dark, (x + cos(fork) * j / 2, y + sin(fork) * j / 2))


def _hole(c, x, y, s, torn, ramp):
    """Torn metal: a ragged black hole, its lip bent out and lit."""
    r = Random(int(x * 31 + y))
    def ragged(k):
        return poly(*((x + cos(a * pi / 5) * k * r.uniform(.75, 1.15), y + sin(a * pi / 5) * k * r.uniform(.6, .9)) for a in range(10)))
    c.add(ragged(s + 1.2), ramp, torn, round=1).flat(ragged(s), INK)


def damage_glass(stage, up=False):
    c = Canvas()
    r = Random(4)
    hubs = ((9, 14), (23, 20), (22, 12), (8, 22))[:(1, 2, 4)[stage]]
    if up:
        hubs = [(y, x) for x, y in hubs]
    for hx, hy in hubs:
        ends = []
        for a in range(0, 360, 45 if stage else 72):
            ln = (4, 6, 7)[stage] * r.uniform(.6, 1.2)
            t = a * pi / 180 + r.uniform(-.3, .3)
            mid = (hx + ln * .5 * cos(t + .2), hy + ln * .5 * sin(t + .2))
            c.flat(line(hx, hy, *mid, .4), WHITE[6]).flat(line(*mid, hx + ln * cos(t), hy + ln * sin(t), .28), WHITE[5])
            ends.append(mid)
        # Rings between the rays, as in a spider's web.
        if stage:
            for p, q in zip(ends, ends[1:] + ends[:1]):
                c.flat(line(*p, *q, .25), WHITE[4])
            c.flat(circle(hx, hy, .7), INK)
        c.pin(WHITE[2], (hx + 1, hy + .5), (hx + .5, hy + 1))
    glass = [box(*b) for b in panes(up)]
    for p in [p for p in c.px if min(g(*c._mid(*p)) for g in glass) > 0]:
        del c.px[p]
    return c


def damage_structure(stage):
    c = Canvas()
    r = Random(9)
    for x, y, n in ((8, 9, 9), (21, 18, 9), (13, 22, 12), (24, 7, 12), (6, 18, 14), (17, 12, 16))[:(2, 4, 6)[stage]]:
        _crack(c, r, x, y, n, INK, HULL[5])
    if stage:
        for x, y, s in ((22, 9, 2.6), (8, 21, 3), (22, 22, 4.6))[:stage + 1]:
            _hole(c, x, y, s, 4, HULL)
    if stage == 2:
        _hole(c, 11, 10, 5, 4, HULL)
        c.add(line(8, 8, 14, 13.6, .8), STEEL, 4, round=.6)
        c.add(curve((13, 6.4), (11, 10), (13, 14), .5), RED, 3, round=.4)
        c.flat(line(20, 20, 24, 24, .5), STEEL[3])
        c.pin(ORANGE[4], (9, 12), (15, 8), (22, 21.5), (20.5, 23)).pin(YELLOW[6], (9.5, 11.5), (22.5, 22))
    return c


def damage_machine(stage):
    c = Canvas()
    r = Random(21)
    for x, y, n in ((9, 15, 6), (22, 23, 6), (20, 13, 8), (8, 24, 8))[:stage + 2]:
        _crack(c, r, x, y, n, INK, STEEL[5])
    c.flat(ellipse(24, 7.6, 2.4, 1.5), GUN[1]).flat(ellipse(24, 7.8, 1.3, .8), INK)
    if stage:
        _hole(c, 15, 18, 4, 3, GUN)
        for p, k in ((((12.4, 15.4), (14, 18), (12, 23)), RED), (((16, 14.6), (17.6, 19), (19, 23)), YELLOW)):
            c.add(curve(*p, .5), k, 3, round=.5)
        c.pin(YELLOW[6], (15, 17), (15.5, 17.5), (14.5, 16.5)).pin(ORANGE[4], (14, 16), (16, 18.5))
    if stage == 2:
        _hole(c, 23, 22.4, 3.6, 3, GUN)
        c.flat(ellipse(9, 9.6, 4.6, 2.4), GUN[0]).flat(ellipse(9, 9.8, 2.8, 1.3), INK)
        c.add(curve((21.4, 20.6), (24, 23), (22.6, 27), .5), BLUE, 4, round=.5)
        c.add(curve((24.2, 20), (26, 23), (25, 26), .5), GREEN, 4, round=.5)
        c.pin(ORANGE[4], (22, 24), (13, 20)).pin(YELLOW[6], (23, 22), (22.5, 23))
    return c
