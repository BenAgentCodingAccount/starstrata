"""Ore in rock, laid over it: four grains, drawn in greys and coloured as each
ore is by the game. A vein runs on over the sides in its mask (N = 1, E = 2,
S = 4, W = 8) and ends raggedly inside its tile on the others."""
from math import pi, sin
from random import Random

from kit import *

from .ground import E, N, S, W, _noise

GREY = [(v, v, v) for v in (52, 84, 118, 150, 186, 222, 252)]


def _ragged(seed):
    """How far in a vein ends along one side, the same at both its ends."""
    r = Random(seed)
    waves = [(k, r.uniform(0, 2 * pi), r.uniform(1.1, 2) / k ** .6) for k in (1, 2, 3, 5)]
    return lambda t: sum(a * sin(2 * pi * k * t / 32 + p) for k, p, a in waves)


ENDS = {side: _ragged(side + 40) for side in (N, E, S, W)}


def _inside(mask, x, y):
    """How far (x, y) is inside the vein; below 0 outside it."""
    far = 9.0
    for side, d, t in ((N, y, x), (E, 32 - x, y), (S, 32 - y, x), (W, x, y)):
        if not mask & side:
            # The front of a rock is seen under its south side.
            least = 10 if side == S else 4.5
            far = min(far, d - least - ENDS[side](t))
    return far


def _wrapped(a, b):
    return (a - b + 16) % 32 - 16


def _nuggets():
    lumps = ((5, 7, 2.9), (15, 4, 2), (25, 9, 2.6), (10, 15, 2.1), (20, 17, 3.1), (29, 22, 1.9), (6, 25, 2.6), (15, 27, 2.2),
             (24, 29, 1.8))

    def tone(x, y):
        for cx, cy, r in lumps:
            dx, dy = _wrapped(x, cx), _wrapped(y, cy)
            d = (dx * dx + dy * dy * 1.3) ** .5
            if d < r:
                return 5 + (dx + dy < -r * .7) - (dx + dy > r * .6)
            if d < r + .7:
                return 1
        return None
    return tone


def _streaks():
    def tone(x, y):
        v = (x + 2 * y + 3 * sin(2 * pi * x / 32) + 1.6 * sin(4 * pi * y / 32 + 1)) % 16
        if v < 4.6:
            return 6 if v < 1 else 4 if v < 3.4 else 1
        return 4 if 9 < v < 10.2 else None
    return tone


def _crystals():
    shards = ((6, 6, 2.2, 4), (17, 9, 1.8, 3.2), (27, 5, 1.6, 2.8), (11, 18, 1.8, 3.4), (23, 20, 2.4, 4.2), (4, 28, 1.6, 2.8),
              (15, 28, 1.7, 3))

    def tone(x, y):
        for cx, cy, w, h in shards:
            dx, dy = _wrapped(x, cx), _wrapped(y, cy)
            dx += dy * .35
            d = abs(dx) / w + abs(dy) / h
            if d < 1:
                return 6 if dx < -.3 else 5 if dx < .4 else 3
            if d < 1.35:
                return 1
        return None
    return tone


def _flakes():
    r = Random(8)
    plates = [(8 * i + 4 * (j % 2) + r.uniform(-1, 1), 4 * j + r.uniform(0, 1.4), r.uniform(1.6, 3)) for j in range(8)
              for i in range(4)]

    def tone(x, y):
        for cx, cy, w in plates:
            dx, dy = _wrapped(x, cx), _wrapped(y, cy)
            dy += dx * .25
            if abs(dx) < w and abs(dy) < .8:
                return 5 if dy < 0 else 4
            if abs(dx) < w and .8 <= dy < 1.4:
                return 1
        return None
    return tone


GRAINS = {"nuggets": _nuggets(), "streaks": _streaks(), "crystals": _crystals(), "flakes": _flakes()}


def vein(grain, mask):
    """One tile of a vein: stone of its colour with the grain in it."""
    c = Canvas()
    near = _noise(11, 13)
    tone = GRAINS[grain]
    for y in halves(32):
        for x in halves(32):
            far = _inside(mask, x + .25, y + .25)
            if far < 0:
                continue
            (d0, px, py), (d1, _, _) = near(x + .25, y + .25)[:2]
            lean = _wrapped(x + .25, px) + _wrapped(y + .25, py)
            step = 2 + (lean < -4) - (lean > 4 or d1 ** .5 - d0 ** .5 < .7)
            step = tone(x + .25, y + .25) or step
            c.pin(GREY[1 if far < .6 else step], (x, y))
    return c


def glint():
    """Light caught by a rich vein."""
    c = Canvas()
    for x, y, long in ((9, 8, 1.5), (22, 13, 1), (12, 21, .5)):
        for i in halves(long):
            tone = GREY[6 if i < long / 2 else 5]
            c.pin(tone, (x + i, y), (x - i, y), (x, y + i), (x, y - i))
        c.pin((255, 255, 255), (x, y))
    return c
