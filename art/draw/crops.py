"""What grows in a hydroponics tray, laid over the tray's own picture (its
soil is the box 6..26 by 6..26), and what is picked from it."""
from kit import *

# Where the plants stand: back row first, so the front one overlaps it.
BIG = ((10.5, 11), (21.5, 11), (10.5, 21), (21.5, 21))
SMALL = ((9, 10), (16, 9.6), (23, 10), (9, 16.4), (16, 16), (23, 16.4), (9, 22.8), (16, 22.4), (23, 22.8))


def _leaves(c, x, y, long, wide, angles, ramp=GREEN, base=3):
    """A ring of leaves about `(x, y)`, every other one lighter."""
    for i, a in enumerate(angles):
        leaf = turned(ellipse(x, y - long * .8, wide, long), x, y, a)
        c.add(leaf, ramp, base + i % 2, round=1.2)
        c.flat(turned(line(x, y - long * .3, x, y - long * 1.4, .22), x, y, a), ramp[base - 2 + i % 2], only=True)


def sprout(c):
    for x, y in SMALL:
        for a in (-55, 55):
            c.add(turned(ellipse(x, y - 1.7, 1, 1.9), x, y, a), GREEN, 5, round=1)


def dead(c):
    for i, (x, y) in enumerate(BIG):
        for a in (-100, -50, 20, 75, 125):
            c.add(turned(line(x, y, x, y - 5, .9, .5), x, y, a + i * 13), BROWN, 4, round=1)
        c.add(ellipse(x + 1, y + 1.6, 2, 1.1), OLIVE, 3, round=1)


def _potato(c, ripe):
    for x, y in BIG:
        _leaves(c, x, y, 3.4 if ripe else 2.6, 1.7, range(0, 360, 52))
        if ripe:
            c.add(circle(x, y - .5, 1.4), WHITE, 5, round=1).dot(YELLOW[5], (int(x), int(y - .5)))
    if ripe:
        for x, y in ((15.5, 16.4), (6.8, 24.4), (25.4, 24.4)):
            c.add(ellipse(x, y, 2.3, 1.7), SAND, 4, round=1.4)


def _wheat(c, ripe):
    ramp, base = (YELLOW, 4) if ripe else (GREEN, 4)
    for row, y in enumerate((14, 20, 26)):
        for i in range(7):
            x = 7.4 + i * 2.9 + (row % 2) * .8
            top = y - (8.6 if ripe else 6)
            c.add(line(x, y, x + (i % 3 - 1) * .6, top, .55), ramp, base - 1, round=.8)
            if ripe:
                c.add(ellipse(x + (i % 3 - 1) * .6, top, 1.15, 2.3), ramp, base + i % 2, round=1)


def _tomato(c, ripe):
    for x, y in BIG:
        _leaves(c, x, y, 3.4, 1.6, range(15, 375, 60))
    if ripe:
        for i, (x, y) in enumerate(BIG):
            for dx, dy in ((-2.6, 1.6), (2.4, 2.4), (.4, -2.4)):
                c.add(circle(x + dx, y + dy, 1.75), RED, 4, round=1.4)
                c.pin(GREEN[5], (int(x + dx), y + dy - 1.5), (int(x + dx) + .5, y + dy - 1)).pin(WHITE[6], (x + dx - 1, y + dy - .5))


def _carrot(c, ripe):
    for x, y in SMALL:
        for a in (-60, -25, 10, 45):
            c.add(turned(line(x, y, x, y - (4.6 if ripe else 3.4), .8, .4), x, y, a), GREEN, 4, round=1)
        if ripe:
            c.add(ellipse(x, y + 1, 1.8, 1.4), ORANGE, 4, round=1.3)


def _cabbage(c, ripe):
    for x, y in BIG:
        _leaves(c, x, y, 3.3 if ripe else 2.6, 2.4, range(0, 360, 60), base=2)
        if ripe:
            c.add(circle(x, y, 3.3), GREEN, 5, round=2.4)
            c.flat(line(x, y - 2.4, x, y + 2, .4), GREEN[4])


def _soybean(c, ripe):
    for i, (x, y) in enumerate(SMALL):
        _leaves(c, x, y, 2.4, 1.4, (0, 90, 180, 270) if i % 2 else (45, 135, 225, 315), ramp=OLIVE, base=4)
        if ripe:
            c.add(turned(box(x - .9, y - 2, x + .9, y + 2.4, .9), x, y, 35 - i % 3 * 30), YELLOW, 4, round=1)


def _chilli(c, ripe):
    for x, y in BIG:
        _leaves(c, x, y, 3.2, 1.3, range(0, 360, 45))
        if ripe:
            for a in (-70, 10, 90, 170):
                c.add(turned(line(x, y - 1.6, x + .6, y - 5, 1, .4), x, y, a), RED, 4, round=1)


def _strawberry(c, ripe):
    for x, y in BIG:
        for a in (0, 120, 240):
            c.add(turned(circle(x, y - 2.4, 2.1), x, y, a), GREEN, 3, round=1.4)
        if ripe:
            for dx, dy in ((-3.4, 2.4), (3.2, 2.8), (0, 3.8)):
                c.add(poly((x + dx - 1.7, y + dy - 1.4), (x + dx + 1.7, y + dy - 1.4), (x + dx, y + dy + 1.9)),
                      RED, 4, round=1.2)
                c.pin(YELLOW[5], (x + dx - .5, y + dy - .5), (x + dx + .5, y + dy)).rect(int(x + dx) - .5, y + dy - 1.5, 1.5, .5, GREEN[5])
        else:
            c.add(circle(x, y, .9), WHITE, 5, round=.8)


KINDS = {"potato": _potato, "wheat": _wheat, "tomato": _tomato, "carrot": _carrot, "cabbage": _cabbage,
         "soybean": _soybean, "chilli": _chilli, "strawberry": _strawberry}


def potato(c):
    c.add(ellipse(20, 14, 7, 5.4), SAND, 3, round=3)
    c.add(ellipse(12.6, 19.4, 8, 6), SAND, 4, round=3.4)
    for x, y in ((9, 18), (14, 21.4), (16, 17), (21.6, 12), (24.4, 15), (11, 22), (18.6, 20)):
        c.flat(curve((x - .8, y), (x, y + .7), (x + .8, y), .3), SAND[1], only=True)
    specks(c, box(4, 8, 28, 26), 24, SAND[2], SAND[5])
    c.flat(line(8, 16, 11, 14.8, .4), SAND[6], only=True)


def wheat(c):
    for a in (-24, -8, 8, 24):
        c.add(turned(line(16, 27, 16, 14, .7), 16, 24, a), YELLOW, 3, round=.8)
        for i in range(4):
            c.add(turned(ellipse(16, 13 - i * 2.4, 1.9, 1.7), 16, 24, a), YELLOW, 4 + i % 2, round=1)
    c.add(box(12.6, 21.4, 19.4, 23.6, .8), RED, 3, round=1)
    for a in (-24, -8, 8, 24):
        for i in range(4):
            c.flat(turned(line(16, 14 - i * 2.4, 16, 12.4 - i * 2.4, .25), 16, 24, a), YELLOW[1], only=True)
        for d in (-1, 1):
            c.flat(turned(line(16 + d, 4.6, 16 + d * 1.8, 2, .25), 16, 24, a), YELLOW[5])
    c.rect(12.5, 22, 7, .5, RED[5]).rect(16, 21.5, .5, 2, RED[1])


def tomato(c):
    c.add(ellipse(16, 18, 8.6, 7.8), RED, 4, round=4)
    for a in range(0, 360, 72):
        c.add(turned(ellipse(16, 8.8, 1.1, 3), 16, 11.4, a), GREEN, 4, round=1)
    c.add(line(16, 11, 17, 7, .9), GREEN, 3, round=1)
    c.flat(curve((10, 17), (10.4, 13.6), (13, 12.4), .7), RED[6], only=True).flat(circle(10.6, 19, .5), RED[6])
    c.flat(curve((16, 25), (21, 24), (23.6, 19), .4), RED[2], only=True)
    for a in range(0, 360, 72):
        c.flat(turned(line(16, 10.6, 16, 7, .25), 16, 11.4, a), GREEN[6], only=True)


def carrot(c):
    for dx, a in ((-4, 12), (4, -8)):
        c.view(x=dx, turn=a)
        for t in (-25, 0, 25):
            c.add(turned(line(16, 12, 16, 5, 1, .6), 16, 12, t), GREEN, 4, round=1)
        c.add(poly((12.8, 12), (19.2, 12), (16.6, 27), (15.4, 27)), ORANGE, 4, round=2)
        for y, a, b in ((14, 14, 16), (16.4, 16.4, 18), (18.4, 14.4, 15.8), (20.6, 16, 17.4), (23, 15.4, 16.4)):
            c.flat(line(a, y, b, y, .28), ORANGE[2])
        c.flat(line(14.2, 13, 15.6, 24, .3), ORANGE[5], only=True)
        for t in (-25, 0, 25):
            c.flat(turned(path([(14.6, 7.4), (16, 8.4), (17.4, 7)], .3), 16, 12, t), GREEN[5])
    c.view()


def cabbage(c):
    for a in (-120, -70, 70, 120, 180):
        c.add(turned(ellipse(16, 10.6, 5, 5.6), 16, 17, a), GREEN, 3, round=2)
    c.add(circle(16, 16, 8.4), GREEN, 5, round=4)
    c.flat(line(16, 8.6, 16, 23, .6), GREEN[6])
    for x, y in ((10.4, 12.6), (21.6, 12.6), (11, 18.4), (21, 18.4)):
        c.flat(line(16, y + 2.4, x, y, .45), GREEN[4])
    for x, y in ((10.4, 12.6), (21.6, 12.6), (11, 18.4), (21, 18.4)):
        m = 1 if x < 16 else -1
        c.flat(line(x + 2.4 * m, y + 1, x + 1.4 * m, y - 1.4, .28), GREEN[4], only=True)
        c.flat(line(x + 3.4 * m, y + 1.6, x + 2 * m, y + 3, .28), GREEN[4], only=True)
    for a in (-120, -70, 70, 120, 180):
        c.flat(turned(line(16, 10, 16, 5.6, .3), 16, 17, a), GREEN[5], only=True)
    c.flat(arc(16, 16, 6.6, .5, 200, 260), GREEN[6], only=True)


def soybean(c):
    for (x, y), a in (((12, 13), 62), ((20, 16), 48), ((14, 22), 72)):
        c.add(turned(ellipse(x, y, 3, 7.4), x, y, a), GREEN, 4, round=2)
        for d in (-4, 0, 4):
            c.add(turned(circle(x, y + d, 1.9), x, y, a), YELLOW, 5, round=1.4)
    for (x, y), a in (((12, 13), 62), ((20, 16), 48), ((14, 22), 72)):
        for d in (-4, 0, 4):
            c.flat(turned(circle(x - .5, y + d - .5, .45), x, y, a), WHITE[6])
        c.flat(turned(arc(x, y, 2.4, .4, 180, 250), x, y, a), GREEN[6], only=True)


def chilli(c):
    c.add(curve((9, 9), (12, 19), (24, 25), 3, .7), RED, 4, round=2)
    c.add(curve((19, 7), (19, 16), (27, 20), 2.7, .7), RED, 3, round=2)
    for x, y in ((9, 9), (19, 7)):
        c.add(ellipse(x, y - 1, 2.7, 1.7), GREEN, 4, round=1)
        c.add(line(x, y - 1.6, x - 1.4, y - 4.6, .8), GREEN, 3, round=1)
    c.flat(curve((8, 11), (10.4, 18), (18, 23.4), .35), RED[6], only=True).flat(curve((18, 9), (18, 14.6), (23, 18), .35), RED[5], only=True)
    c.flat(curve((11, 12), (13, 18), (21, 24), .3), RED[2], only=True)
    for x, y in ((9, 9), (19, 7)):
        c.flat(line(x - 1.4, y - 1.4, x + .6, y - 1.8, .3), GREEN[6], only=True)


def strawberry(c):
    for x, y, s in ((21, 13, .8), (12.4, 19, 1)):
        c.add(union(ellipse(x, y, 6 * s, 4.4 * s), poly((x - 5.6 * s, y + 1), (x + 5.6 * s, y + 1), (x, y + 8.4 * s))),
              RED, 4, round=2.6)
        for a in (-70, -35, 0, 35, 70):
            c.add(turned(ellipse(x, y - 5.6 * s, 1.1, 2.4), x, y - 3.4 * s, a), GREEN, 4, round=1)
        for dx, dy in ((-3.4, 0), (-1.2, .4), (1.4, 0), (3.6, .6), (-2.4, 2.4), (0, 2.6), (2.4, 2.6), (-1, 4.8), (1, 5)):
            c.flat(ellipse(x + dx * s, y + dy * s, .4, .55), YELLOW[5])
        c.flat(line(x - 3.8 * s, y - 1.6 * s, x - 2.6 * s, y - 2.6 * s, .4), RED[6], only=True)
