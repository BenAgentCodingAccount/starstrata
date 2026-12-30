"""Furnishings that are only for looks (`assets/defs/decorations.ron`), and
the pictures a screen can show. What stands is seen from the front and a
little from above, like the machines; what lies is seen from above.
"""
from math import cos, pi, sin
from random import Random

from kit import *


def _leaf(c, x0, y0, x1, y1, w, ramp, base=3):
    """A leaf from its stalk to its tip, with a lit midrib."""
    mx, my = (x0 + x1) / 2, (y0 + y1) / 2
    dx, dy = x1 - x0, y1 - y0
    k = (dx * dx + dy * dy) ** .5 or 1
    nx, ny = -dy / k * w, dx / k * w
    c.add(poly((x0, y0), (mx + nx, my + ny), (x1, y1), (mx - nx, my - ny)), ramp, base, round=1.2)
    c.flat(line(x0, y0, x0 + dx * .85, y0 + dy * .85, .3), ramp[min(6, base + 2)], only=True)


def _pot(c, x, y, w, h, ramp):
    c.add(poly((x - w / 2, y), (x + w / 2, y), (x + w / 2 - 1.6, y + h), (x - w / 2 + 1.6, y + h)), ramp, 3, round=2.2)
    c.add(box(x - w / 2 - 1, y - 1.5, x + w / 2 + 1, y + 1.5, 1), ramp, 4, round=1)
    c.flat(ellipse(x, y - .4, w / 2 - .5, .9), BROWN[1])


def plant(c):
    _pot(c, 16, 21, 12, 9, WHITE)
    c.rect(11.5, 26, 9, .5, WHITE[1])
    r = Random(3)
    tips = [(4, 15), (28, 14), (7, 7), (25, 6), (16, 2), (11, 4), (21, 3), (3, 21), (29, 21), (12, 11), (20, 10)]
    for i, (x, y) in enumerate(tips):
        _leaf(c, 16 + (x - 16) * .15, 20, x, y, 2.6 + r.random(), GREEN, 2 + i % 3)


def fern(c):
    _pot(c, 16, 22, 13, 8, ORANGE)
    c.rect(11, 25, 10, .5, ORANGE[5])
    for i, a in enumerate((-160, -135, -112, -90, -68, -45, -20)):
        long = 15 if abs(a + 90) < 50 else 13
        x1, y1 = 16 + cos(a * pi / 180) * long, 20 + sin(a * pi / 180) * long * 1.1
        c.add(curve((16, 21), ((16 + x1) / 2, y1 - 1), (x1, y1 + (3 if abs(a + 90) > 30 else 0)), .7, .4), GREEN, 2, round=.8)
        for t in range(2, 9):
            u = t / 9
            x = (1 - u) ** 2 * 16 + 2 * u * (1 - u) * (16 + x1) / 2 + u * u * x1
            y = (1 - u) ** 2 * 21 + 2 * u * (1 - u) * (y1 - 1) + u * u * (y1 + (3 if abs(a + 90) > 30 else 0))
            for side in (-1, 1):
                b = a * pi / 180 + side * 1.0
                n = 4.2 * (1 - u * .6)
                c.flat(line(x, y, x + cos(b) * n, y + sin(b) * n, .75, .3), GREEN[3 + (side > 0) + i % 2])


def planter(c):
    c.add(box(2, 16, 62, 30, 1.6), STEEL, 3, round=1.6)
    c.add(box(1, 14.5, 63, 18.5, 1.2), STEEL, 5, round=1)
    c.rect(4, 15.5, 56, 2, BROWN[1])
    for x in (12, 32, 52):
        c.rect(x - 7, 21.5, 14, 6, STEEL[2]).rect(x - 7, 21.5, 14, .5, STEEL[1]).rect(x - 7, 27, 14, .5, STEEL[4])
    screws(c, STEEL, (3, 20), (60, 20), (3, 27.5), (60, 27.5))
    r = Random(8)
    for i in range(38):
        x = 5 + i * 54 / 37
        top = 3 + r.random() * 6
        _leaf(c, x, 16.5, x + r.uniform(-4, 4), top, 1.5 + r.random(), GREEN if i % 7 else TEAL, 2 + i % 3)
    for x, y in ((13, 7), (29, 5), (47, 8), (56, 6)):
        for a in range(5):
            c.flat(circle(x + 1.4 * cos(a * 1.257), y + 1.4 * sin(a * 1.257), .9), PURPLE[5])
        c.flat(circle(x, y, .7), YELLOW[4])


def bench_across(c):
    for x in (7, 53):
        c.add(box(x, 18, x + 4, 29, .8), GUN, 3, round=1)
        c.rect(x - 1, 27.5, 6, 1.5, GUN[4])
    c.add(box(2, 6, 62, 12.5, 1.6), BLUE, 3, round=1.4)
    c.add(box(2, 13, 62, 22, 1.8), BLUE, 4, round=1.6)
    c.add(box(2, 21, 62, 24, .8), STEEL, 3, round=.8)
    for x in (22, 42):
        c.rect(x - .5, 6.5, .5, 15, BLUE[1]).rect(x, 6.5, .5, 15, BLUE[5])
    stitches(c, BLUE[6], (4, 14.5), (60, 14.5))
    stitches(c, BLUE[2], (4, 20), (60, 20))
    for x in (4, 58):
        c.rect(x, 8, 1.5, .5, BLUE[6])


def bench_down(c):
    for y in (6, 52):
        c.rect(6, y, 21, 5, GUN[2]).rect(6, y, 21, .5, GUN[4])
    c.add(box(4, 2, 10.5, 60, 1.6), BLUE, 3, round=1.4)
    c.add(box(11, 2, 26, 60, 1.8), BLUE, 4, round=1.6)
    c.rect(4.5, 60, 21, 2, STEEL[2]).rect(4.5, 60, 21, .5, STEEL[4])
    for y in (21, 41):
        c.rect(4.5, y - .5, 21, .5, BLUE[1]).rect(4.5, y, 21, .5, BLUE[5])
    stitches(c, BLUE[6], (12.5, 4), (12.5, 58))
    stitches(c, BLUE[2], (24, 4), (24, 58))


def _crate(c, x, y, w, h, ramp=BROWN, seed=1):
    """A crate `w` wide, its lid `h * .3` deep above its front."""
    lid = h * .32
    c.add(box(x, y, x + w, y + lid + 1, .6), ramp, 5, round=.8)
    c.add(box(x, y + lid, x + w, y + h, .6), ramp, 3, round=.9)
    for i in range(1, 4):
        c.rect(x + 1, y + i * lid / 4, w - 2, .5, ramp[3])
    f = y + lid
    for i in range(1, 5):
        yy = f + i * (h - lid) / 5
        c.rect(x + 1, yy, w - 2, .5, ramp[1]).rect(x + 1, yy + .5, w - 2, .5, ramp[4])
    c.add(line(x + 2.5, y + h - 2.5, x + w - 2.5, f + 2.5, 1.1), ramp, 4, round=.7)
    for xx in (x, x + w - 2.5):
        c.add(box(xx, f, xx + 2.5, y + h, .4), ramp, 4, round=.6)
        for yy in (f + 1.5, y + h - 2.5):
            c.pin(ramp[0], (xx + 1, yy)).pin(STEEL[5], (xx + .5, yy))
    specks(c, box(x, f, x + w, y + h), 14, ramp[2], ramp[4], seed=seed)


def crate(c):
    _crate(c, 4, 5, 24, 24)
    c.rect(12, 16, 8, 5, SAND[4])
    text(c, 13, 17, GUN[2], 6, 5, 6)


def crates(c):
    _crate(c, 1.5, 15, 14, 15, seed=2)
    _crate(c, 16, 14, 14.5, 16, OLIVE, seed=3)
    _crate(c, 7, 1.5, 16, 16, seed=4)
    c.rect(13, 10, 5, 3, SAND[4])
    text(c, 13.5, 10.5, GUN[2], 4, 3)


def container(c):
    c.add(box(2, 3, 62, 13, 1.4), ORANGE, 4, round=1.2)
    c.add(box(2, 11, 62, 30, 1), ORANGE, 3, round=1.2)
    for x in range(6, 50, 3):
        c.rect(x, 4.5, 1, 6, ORANGE[3]).rect(x + 1, 4.5, .5, 6, ORANGE[5])
        c.rect(x, 13, 1, 15.5, ORANGE[2]).rect(x + 1, 13, .5, 15.5, ORANGE[4])
    c.rect(51, 12.5, 10, 16.5, ORANGE[2]).rect(51, 12.5, .5, 16.5, ORANGE[0]).rect(56, 12.5, .5, 16.5, ORANGE[0])
    for x in (53, 58.5):
        c.rect(x, 13.5, 1, 14.5, STEEL[4]).rect(x, 13.5, .5, 14.5, STEEL[6]).rect(x - 1, 20, 3, 1.5, STEEL[2])
    c.rect(12, 16, 22, 7, WHITE[4]).rect(12, 22.5, 22, .5, WHITE[2])
    text(c, 13.5, 17.5, GUN[2], 18, 14, 17, step=1.5, seed=6)
    for x in (2, 59.5):
        for y in (3, 27.5):
            c.bar(x, y, x + 2.5, y + 2.5, STEEL, 3).rect(x + 1, y + 1, .5, .5, INK)
    specks(c, box(4, 13, 50, 29), 26, ORANGE[1], BROWN[2], seed=9)


def _barrel(c, x, y, w, h, ramp):
    c.add(box(x, y + 2, x + w, y + h, 2), ramp, 3, round=w * .4)
    c.add(ellipse(x + w / 2, y + 2.6, w / 2, 2.6), ramp, 5, round=.9)
    c.flat(ellipse(x + w / 2, y + 2.8, w / 2 - 1.4, 1.6), ramp[3])
    c.flat(circle(x + w / 2 + w * .2, y + 2.6, .7), INK)
    for t in (.36, .68):
        c.rect(x, y + h * t, w, .5, ramp[5]).rect(x, y + h * t + .5, w, 1, ramp[1])


def barrel(c):
    _barrel(c, 7, 3, 18, 27, BLUE)
    c.rect(11, 15, 8, 4.5, YELLOW[4])
    text(c, 12, 16, INK, 6, 5, 6)


def barrels(c):
    _barrel(c, 2, 2, 13, 17, STEEL)
    _barrel(c, 16.5, 1, 13, 17, BLUE)
    _barrel(c, 17, 12.5, 13.5, 18, YELLOW)
    _barrel(c, 2.5, 13, 13.5, 17.5, RED)
    c.flat(poly((23.5, 20), (26.5, 25), (20.5, 25)), INK)
    c.flat(line(23.5, 21.8, 23.5, 23.2, .4), YELLOW[5])


def tool_cart(c):
    for x in (7, 23):
        c.add(circle(x + 1, 29, 1.8), GUN, 2, round=1)
    c.add(box(4, 12, 28, 28, 1), RED, 3, round=1.2)
    c.add(box(3, 5, 29, 13, 1.2), RED, 4, round=1)
    c.rect(5, 6.5, 22, 5, GUN[2]).rect(5, 6.5, 22, .5, GUN[0])
    for y in (14.5, 19, 23.5):
        c.rect(6, y, 20, 3.5, RED[3]).rect(6, y, 20, .5, RED[5]).rect(6, y + 3.5, 20, .5, RED[1])
        c.rect(11, y + 1, 10, 1, STEEL[5]).rect(11, y + 2, 10, .5, STEEL[1])
    c.flat(line(7, 10, 14, 7.6, .7), STEEL[5]).flat(circle(14.4, 7.6, 1.2), STEEL[4])
    c.flat(line(16, 8, 21, 10.2, .6), YELLOW[4]).flat(line(21, 10.2, 24.5, 11, .4), STEEL[5])
    c.rect(23, 7, 3, 2, BLUE[4]).rect(23, 7, 3, .5, BLUE[6])


def vending(c):
    c.add(box(4, 1, 28, 7, 1.4), RED, 4, round=1.2)
    c.add(box(4, 5, 28, 31, 1), RED, 3, round=1.2)
    c.rect(6, 7, 14, 17, INK).rect(6.5, 7.5, 13, 16, GUN[1])
    r = Random(2)
    ramps = (YELLOW, GREEN, BLUE, ORANGE, PURPLE, TEAL)
    for j in range(4):
        c.rect(6.5, 11 + j * 4, 13, .5, STEEL[2])
        for i in range(5):
            if r.random() < .45:
                ramp = r.choice(ramps)
                c.rect(7.2 + i * 2.5, 8.5 + j * 4, 1.5, 2.5, ramp[3]).rect(7.2 + i * 2.5, 8.5 + j * 4, .5, 2.5, ramp[5])
    c.flat(line(8, 19, 13, 8.5, .35), STEEL[4], only=True)
    c.rect(21.5, 8, 5, 3.5, GUN[1]).rect(22, 8.5, 4, .5, RED[3])
    for y in (13, 15, 17):
        for x in (21.5, 23.5, 25.5):
            c.rect(x, y, 1, 1, STEEL[4])
    c.rect(22.5, 20, 3, .5, INK).rect(7, 25.5, 12, 3.5, INK).rect(7, 25.5, 12, 1, GUN[3])
    c.rect(6, 3, 20, 2, WHITE[5])
    text(c, 8, 3.5, RED[2], 16, seed=5)
    c.rect(5, 29.5, 22, .5, RED[1])


def cooler(c):
    c.add(box(9, 14, 23, 30, 1.2), WHITE, 4, round=1.4)
    c.add(box(10, 1.5, 22, 13, 3), BLUE, 4, round=3)
    c.rect(10.5, 6, 11, 6, BLUE[5]).rect(10.5, 6, 11, .5, BLUE[6]).rect(12, 3.5, 1, 8, BLUE[6])
    c.add(box(12, 12, 20, 15, .8), STEEL, 4, round=.8)
    c.rect(11, 17, 10, 6, WHITE[1]).rect(11, 17, 10, .5, WHITE[0])
    c.rect(12.5, 17, 1.5, 2.5, BLUE[3]).rect(18, 17, 1.5, 2.5, RED[3])
    c.rect(11.5, 22, 9, .5, STEEL[5])
    for y in (25, 26.5, 28):
        c.rect(12, y, 8, .5, WHITE[1])
    c.rect(24, 17, 3, 9, STEEL[4]).rect(24, 17, .5, 9, STEEL[6])
    c.flat(circle(15.5, 9, .6), WHITE[6]).flat(circle(18, 10.6, .4), WHITE[6])


def rug(c):
    c.add(box(3, 3, 61, 61, 1), RED, 2, round=.8)
    for x in range(4, 61, 2):
        c.rect(x, 1, .5, 2, SAND[4]).rect(x, 61, .5, 2, SAND[3])
    for inset, colour in ((6, YELLOW[3]), (7, RED[1]), (11, SAND[3])):
        c.flat(cut(box(inset, inset, 64 - inset, 64 - inset), box(inset + 1, inset + 1, 63 - inset, 63 - inset)), colour)
    c.flat(poly((32, 14), (50, 32), (32, 50), (14, 32)), RED[1])
    c.flat(poly((32, 18), (46, 32), (32, 46), (18, 32)), BLUE[2])
    c.flat(poly((32, 24), (40, 32), (32, 40), (24, 32)), SAND[4]).flat(poly((32, 28), (36, 32), (32, 36), (28, 32)), RED[3])
    for x, y in ((16, 16), (48, 16), (16, 48), (48, 48)):
        c.flat(poly((x, y - 4), (x + 4, y), (x, y + 4), (x - 4, y)), YELLOW[3]).flat(circle(x, y, 1.5), BLUE[2])
    for i in range(5):
        c.flat(circle(19 + i * 6.5, 9.2, .8), SAND[5]).flat(circle(19 + i * 6.5, 54.8, .8), SAND[5])
        c.flat(circle(9.2, 19 + i * 6.5, .8), SAND[5]).flat(circle(54.8, 19 + i * 6.5, .8), SAND[5])
    # The weave.
    for y in range(4, 61):
        for x in range(4 + y % 2, 61, 2):
            if (x * 7 + y * 3) % 11 == 0:
                c.shift(box(x, y, x + .5, y + .5), -1)


def rubbish(c):
    c.view(turn=24, about=(10, 12))
    c.add(box(6, 8, 14, 15, 1), RED, 3, round=1.2).rect(7, 10, 6, 1, WHITE[5])
    c.view(turn=-35, about=(22, 21))
    c.add(box(17, 18.5, 27, 23.5, 1.6), STEEL, 4, round=2).rect(20, 18.5, 4, 5, GREEN[3]).rect(20, 18.5, 4, 1, GREEN[5])
    c.view()
    c.add(circle(12, 24, 3.2), WHITE, 3, round=2.6)
    c.flat(line(10.4, 23, 12.4, 25.4, .3), WHITE[1]).flat(line(12.4, 22, 14, 24, .3), WHITE[6])
    c.add(poly((20, 6), (26, 8), (24, 13), (19, 11)), YELLOW, 3, round=.8)
    c.flat(line(21, 8, 24, 11, .3), YELLOW[5])
    for x, y, ramp in ((5, 20, BROWN), (17, 16, SAND), (27, 28, BROWN), (18, 28, SAND), (28, 15, WHITE)):
        c.add(circle(x, y, 1), ramp, 3, round=.8)


def papers(c):
    r = Random(12)
    for x, y, a in ((10, 11, -18), (22, 13, 25), (14, 22, 8), (24, 24, -32)):
        c.view(turn=a, about=(x, y))
        c.add(box(x - 4.5, y - 6, x + 4.5, y + 6), WHITE, 4, round=.5)
        text(c, x - 3.5, y - 4.5, WHITE[1], 5, 7, 6, 7, 4, step=1.6, seed=r.randrange(99))
    c.view()
    c.flat(ring(23, 23, 2.2, .6), BROWN[4], only=True)


def _stain(c, seed, ramp, spots, r0):
    """Something soaked in: blots run together, darker in the middle. It has
    no line round it."""
    r = Random(seed)
    blots = [(16 + r.gauss(0, 4), 16 + r.gauss(0, 4), r.uniform(r0 * .5, r0)) for _ in range(spots)]
    shape = union(*[circle(*b) for b in blots])
    wobble = [r.uniform(0, 6.28) for _ in range(3)]
    f = lambda x, y: shape(x, y) + sin(x * 1.3 + wobble[0]) * .6 + sin(y * 1.7 + wobble[1]) * .6
    for y in range(c.h):
        for x in range(c.w):
            u, v = c._mid(x, y)
            d = f(u, v)
            # Thin at the edge: only some of the dots.
            if d < 0 and (d < -1.6 or r.random() < -d / 1.6):
                c.px[x, y] = ramp[0 if d < -4 and r.random() < .7 else 1]


def grime(c):
    _stain(c, 4, (DECK[0], DECK[1]), 9, 6)
    r = Random(6)
    for p in [p for p in sorted(c.px) if r.random() < .35]:
        del c.px[p]
    # Two prints of a boot across it.
    for x, y, a in ((11, 19, 25), (21, 11, 32)):
        for part in (box(x - 1.8, y - 4.5, x + 1.8, y + 1), box(x - 1.5, y + 2.2, x + 1.5, y + 4.4)):
            sole = turned(part, x, y, a)
            c.flat(sole, GUN[4])
        for t in range(-4, 5, 2):
            c.flat(both(turned(box(x - 2, y + t, x + 2, y + t + .6), x, y, a), turned(box(x - 2, y - 5, x + 2, y + 5), x, y, a)), DECK[1], only=True)


def oil(c):
    _stain(c, 21, (GUN[1], GUN[2]), 5, 6)
    c.flat(arc(14, 14, 3.4, .6, 190, 260), PURPLE[3], only=True).flat(arc(14, 14, 4.4, .6, 185, 250), BLUE[3], only=True)
    c.flat(line(18, 12, 20, 13, .5), GUN[5], only=True)


def boxes(c):
    def carton(x, y, w, h):
        c.add(box(x, y, x + w, y + h * .35 + 1), SAND, 4, round=.7)
        c.add(box(x, y + h * .35, x + w, y + h), SAND, 2, round=.8)
        c.rect(x + w / 2 - 1, y, 2, h * .7, SAND[5]).rect(x + 1, y + h - 3, 3, 1.5, BROWN[2])
    carton(2, 13, 15, 17)
    carton(18, 17, 12, 13)
    carton(6, 2, 14, 13)
    c.add(poly((18, 17), (15.5, 14.5), (26, 13.5), (30, 17)), SAND, 5, round=.6)
    c.rect(19.5, 17.5, 9, 2, BROWN[1]).rect(21, 16, 2, 2.5, BLUE[4]).rect(24, 15.5, 1.5, 3, RED[3])
    text(c, 7.5, 9.5, BROWN[1], 4, 3)


def statue(c):
    c.add(box(10, 46, 54, 62, 1.2), HULL, 4, round=1.6)
    c.add(box(14, 41, 50, 48, 1), HULL, 5, round=1.4)
    c.bar(22, 51, 42, 58, YELLOW, 3)
    text(c, 24, 52.5, YELLOW[0], 16, 12, 15, step=1.5)
    b = BROWN
    for x in (26, 38):
        c.add(line(32 + (x - 32) * .5, 30, x, 41, 3.4, 2.8), b, 4, round=2.6)
        c.add(ellipse(x + (1 if x > 32 else -1), 42, 3.6, 2), b, 3, round=1.4)
    c.add(poly((22, 16), (42, 16), (43, 33), (21, 33)), b, 4, round=3.4)
    c.flat(poly((32, 17), (35, 33), (29, 33)), b[2]).flat(line(32, 17, 32, 33, .3), b[1])
    c.add(line(23, 18, 17, 26, 2.8, 2.4), b, 4, round=2).add(line(17, 26, 23, 31, 2.3, 2), b, 4, round=1.8)
    c.add(line(41, 18, 49, 12, 2.8, 2.2), b, 4, round=2).add(line(49, 12, 54, 4, 2.1, 1.7), b, 5, round=1.6)
    c.add(circle(32, 10, 5.6), b, 5, round=4)
    c.flat(line(29.6, 9.4, 30.6, 9.4, .4), b[1]).flat(line(33.4, 9.4, 34.4, 9.4, .4), b[1]).flat(line(30.6, 12.6, 33.4, 12.6, .35), b[1])
    c.flat(curve((26.8, 8.4), (32, 2.6), (37.2, 8.4), 1.6), b[2])
    c.add(circle(55.5, 3, 2.2), YELLOW, 5, round=1.6)
    specks(c, box(18, 14, 46, 44), 24, TEAL[3], b[2], seed=4)


# -- pictures ----------------------------------------------------------------

def _sky(c, colours):
    """Bands from the top, each run into the next by dots."""
    n = len(colours)
    for y in range(c.h):
        t = y / c.h * (n - 1)
        i = int(t)
        for x in range(c.w):
            level = ((x % 4) * 4 + (y % 4) * 7) % 16 / 16
            c.px[x, y] = colours[min(n - 1, i + (t - i > level))]


def _ridge(c, seed, top, rough, colour, light=None):
    """Land up to a broken line about `top` units down."""
    r = Random(seed)
    waves = [(r.uniform(.02, .12) * k, r.uniform(0, 6.28), rough / k) for k in (1, 2, 4, 7)]
    for x in range(c.w):
        h = top + sum(sin(x * f + p) * a for f, p, a in waves)
        rise = sum(cos(x * f + p) * a * f for f, p, a in waves)
        for y in range(max(0, int(h * 2)), c.h):
            shade = light if light and rise < 0 and y < h * 2 + 14 and (x + y) % 3 else colour
            c.px[x, y] = shade


def _picture(draw):
    def made():
        c = Canvas(64, 32)
        draw(c)
        return c
    return made


def giant(c):
    _sky(c, [INK, HULL[0], INK])
    r = Random(1)
    for _ in range(90):
        c.pin(r.choice((WHITE[5], BLUE[5], STEEL[3], STEEL[2])), (r.randrange(128) / 2, r.randrange(64) / 2))
    around = turned(ring_of(38, 17, 25, 6, 5), 38, 17, -14)
    c.flat(around, SAND[2])
    c.flat(turned(ring_of(38, 17, 23, 5.2, 1.4), 38, 17, -14), SAND[4])
    c.add(circle(38, 17, 12.5), ORANGE, 4, round=9)
    for dy, w, i in ((-7, 1, 3), (-4, 1.6, 5), (-1, 1, 2), (2.5, 2, 5), (6, 1, 3)):
        c.flat(both(turned(box(20, 17 + dy, 56, 17 + dy + w), 38, 17, -14), circle(38, 17, 11.6)), ORANGE[i])
    front = both(around, turned(box(0, 17, 80, 40), 38, 17, -14))
    c.flat(front, SAND[3]).flat(both(turned(ring_of(38, 17, 23, 5.2, 1.4), 38, 17, -14), turned(box(0, 17, 80, 40), 38, 17, -14)), SAND[5])
    c.add(circle(11, 9, 2.6), STEEL, 4, round=2)


def ring_of(x, y, rx, ry, w):
    return cut(ellipse(x, y, rx, ry), ellipse(x, y, rx - w, ry - w * .3))


def lake(c):
    _sky(c, [BLUE[4], BLUE[5], BLUE[5], SAND[6]])
    c.flat(circle(48, 7, 3), YELLOW[6])
    _ridge(c, 3, 11, 7, HULL[4], WHITE[4])
    _ridge(c, 8, 16, 3, TEAL[2], TEAL[3])
    r = Random(5)
    for y in range(42, 64):
        for x in range(128):
            up = c.px[x, 84 - y] if 84 - y < 42 else TEAL[2]
            c.px[x, y] = up if (x // 3 + y * 5) % 7 else BLUE[4]
    for _ in range(40):
        x, y = r.randrange(120), r.randrange(44, 63)
        c.rect(x / 2, y / 2, r.uniform(1, 3), .5, BLUE[5 if y < 54 else 4])
    for x in (3, 7, 10, 57, 61):
        _fir(c, x, 31, 13 + x % 5)


def _fir(c, x, y, h, ramp=GREEN):
    c.rect(x - .5, y - 2, 1, 3, BROWN[1])
    for i in range(5):
        w = 1.4 + i * h * .06
        t = y - h + i * h * .19
        c.flat(poly((x, t), (x + w, t + h * .26), (x - w, t + h * .26)), ramp[1 + i % 2])
        c.flat(line(x - w * .7, t + h * .22, x, t + 1, .3), ramp[3])


def forest(c):
    _sky(c, [SAND[5], GREEN[6], GREEN[5]])
    r = Random(7)
    for depth, n, ramp in ((0, 16, OLIVE), (1, 11, GREEN)):
        for i in range(n):
            x = (i + r.random() * .7) * 64 / n
            _fir(c, x, 23 + depth * 5, r.uniform(15, 21) + depth * 3, ramp)
    _ridge(c, 4, 26, 1.4, GREEN[2], GREEN[3])
    c.flat(poly((29, 26), (33, 26), (42, 32), (22, 32)), BROWN[4])
    for _ in range(26):
        c.pin(r.choice((YELLOW[4], WHITE[5], RED[4])), (r.uniform(0, 64) // .5 / 2, r.uniform(28, 31.5) // .5 / 2))


def city(c):
    _sky(c, [HULL[0], PURPLE[1], PURPLE[2], ORANGE[2]])
    r = Random(11)
    for depth, colour in ((0, PURPLE[1]), (1, HULL[1]), (2, INK)):
        x = -2
        while x < 64:
            w = r.choice((4, 5, 6, 8))
            top = 4 + depth * 5 + r.uniform(0, 10)
            c.rect(x, top, w - .5, 32 - top, colour)
            if r.random() < .3:
                c.rect(x + w / 2, top - 3, .5, 3, colour).pin(RED[4], (x + w / 2, top - 3.5))
            if depth:
                for yy in range(int(top) + 1, 32, 2):
                    for xx in range(int(x) + 1, int(x + w) - 1):
                        if r.random() < .33:
                            c.pin(r.choice((YELLOW[5], ORANGE[5], BLUE[5])), (xx, yy))
            x += w
    c.flat(circle(12, 6, 2.6), WHITE[5]).flat(circle(13.2, 5.4, 2.4), HULL[0])


def _stands(draw, w=1, h=1, line=True):
    def made():
        c = Canvas(w * 32, h * 32)
        draw(c)
        return c.outline() if line else c
    return made


SIZES = {"planter": (2, 1), "bench_across": (2, 1), "bench_down": (1, 2), "container": (2, 1), "rug": (2, 2), "statue": (2, 2)}
ALL = {f.__name__: _stands(f, *SIZES.get(f.__name__, (1, 1)), line=f not in (grime, oil))
       for f in (plant, fern, planter, bench_across, bench_down, crate, crates, container, barrel, barrels, tool_cart, vending,
                 cooler, rug, rubbish, papers, grime, oil, boxes, statue)}
PICTURES = {f.__name__: _picture(f) for f in (giant, lake, forest, city)}
