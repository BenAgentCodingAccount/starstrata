"""Furniture, beds and the medbay. A bed's head is the end its heading
turns away from: facing south, the pillow is at the north."""
from kit import *

from .machines import T, feet, screen, vents

TURN = {"s": 0, "n": 180, "e": -90}


def lamp(c, h):
    """A standing work light."""
    c.add(box(8, 21, 24, 28, 2), GUN, 3, round=1.6)
    c.add(box(6, 6, 26, 23, 3), YELLOW, 3, round=1.6)
    if h == "n":
        c.add(box(9, 9, 23, 20, 1.4), YELLOW, 2, round=1)
        vents(c, 11, 11, 10, 4, YELLOW)
        c.rect(8, 6, 16, 1, on(YELLOW[6]))
    else:
        x0, x1 = (8, 24) if h == "s" else (15, 25)
        c.flat(box(x0, 8, x1, 21, 2), on(YELLOW[5]))
        c.flat(box(x0 + 1.4, 9.4, x1 - 1.4, 19.6, 1.6), on(YELLOW[6]))
        for x in range(x0 + 4, x1 - 1, 4):
            c.rect(x, 8, 1, 13, YELLOW[2])
        if h == "e":
            vents(c, 8, 10, 5, 4, YELLOW)
    c.add(cut(box(11, 2.6, 21, 8, 2), box(13, 4.6, 19, 9, 1)), GUN, 4, round=1)


def locker(c, h):
    if h == "e":
        c.add(box(6, 2, 27, 10, 1.4), STEEL, 4, round=1.2)
        c.add(box(6, 8, 27, 30, 1), STEEL, 3, round=1.4)
        c.rect(23, 9, 1, 20, STEEL[1])
        c.rect(25, 17, 1, 4, YELLOW[4])
        c.rect(9, 12, 11, 14, STEEL[2]).rect(9, 12, 11, 1, STEEL[1]).rect(9, 25, 11, 1, STEEL[4])
        return
    c.add(box(4, 2, 28, 10, 1.4), STEEL, 4, round=1.2)
    c.add(box(4, 8, 28, 30, 1), STEEL, 3, round=1.4)
    if h == "s":
        c.rect(16, 9, 1, 20, STEEL[0])
        for x in (7, 19):
            vents(c, x, 12, 7, 3, STEEL)
            c.rect(x, 24, 7, 1, STEEL[2])
        c.rect(14, 18, 1, 4, YELLOW[4]).rect(18, 18, 1, 4, YELLOW[4])
        c.rect(6, 20, 5, 2, BLUE[4])
    else:
        c.rect(7, 12, 18, 14, STEEL[2]).rect(7, 12, 18, 1, STEEL[1]).rect(7, 25, 18, 1, STEEL[4])
        for x, y in ((6, 10), (25, 10), (6, 27), (25, 27)):
            c.dot(STEEL[5], (x, y))


def table(c, h):
    if h == "e":
        c.add(box(8, 24, 11, 30, .6), GUN, 3, round=1)
        c.add(box(21, 24, 24, 30, .6), GUN, 3, round=1)
        c.add(box(6, 1, 26, 26, 1.6), STEEL, 4, round=1.4)
        c.rect(7, 25, 18, 2, STEEL[2])
        c.rect(9, 4, 14, 1, STEEL[5]).rect(9, 4, 1, 17, STEEL[5])
        c.rect(22, 5, 1, 17, STEEL[3]).rect(10, 21, 13, 1, STEEL[3])
        return
    for x in (3, 26):
        c.add(box(x, 20, x + 3, 30, .6), GUN, 3, round=1)
    c.rect(7, 22, 18, 6, GUN[0])
    if h == "n":
        c.rect(7, 24, 18, 2, GUN[2])
    c.add(box(1, 5, 31, 22, 1.6), STEEL, 4, round=1.4)
    c.rect(2, 21, 28, 2, STEEL[2])
    c.rect(4, 8, 24, 1, STEEL[5]).rect(4, 8, 1, 10, STEEL[5])
    c.rect(5, 18, 23, 1, STEEL[3]).rect(27, 9, 1, 10, STEEL[3])


def _bed(c, h, frame, sheet, blanket, extra=None):
    """A bed from above, its frame showing along the near side."""
    c.view(turn=TURN[h])
    along = box(6, 1.6, 26, 30.4, 1.6) if h != "e" else box(5, 1.6, 26, 30.4, 1.6)
    c.add(along, frame, 3, round=1.4)
    c.add(box(7.6, 4, 24.4, 28, 1.6), sheet, 4, round=1.6)
    c.add(box(9.4, 5.6, 22.6, 11.6, 2), WHITE, 5, round=1.8)
    c.add(box(7, 13.4, 25, 28.6, 1.4), blanket, 3, round=1.8)
    c.flat(box(7.6, 13.4, 24.4, 15.8), sheet[5])
    c.flat(box(7.6, 15.8, 24.4, 16.6), blanket[1])
    if extra:
        extra(c)
    c.view()


def bunk(c, h):
    def folds(c):
        c.flat(curve((12, 18), (11, 22), (13, 27), .5), BLUE[2])
        c.flat(curve((20, 19), (21, 23), (19, 27), .5), BLUE[2])
    _bed(c, h, BROWN, WHITE, BLUE, folds)


def medical_bed(c, h):
    def extra(c):
        c.flat(box(14.9, 19, 17.1, 25.4), WHITE[5])
        c.flat(box(12.9, 21, 19.1, 23.4), WHITE[5])
        for x in (5.6, 26.4):
            c.add(line(x, 9, x, 21, 1), STEEL, 5, round=.8)
    _bed(c, h, STEEL, WHITE, TEAL, extra)


def operating_table(c, h):
    """A padded slab under a lamp."""
    c.view(turn=TURN[h])
    c.add(box(9, 26, 23, 31, 1), GUN, 3, round=1.2)
    c.add(box(7, 2, 25, 29, 3), STEEL, 4, round=1.6)
    c.add(box(9, 11, 23, 27.4, 1.6), GREEN, 2, round=1.6)
    c.add(box(10.4, 3.6, 21.6, 9.6, 2), GREEN, 3, round=1.6)
    c.flat(box(9.6, 16, 22.4, 17), STEEL[4])
    c.flat(box(9.6, 22, 22.4, 23), STEEL[4])
    c.add(line(26.6, 4, 27, 13, 1), GUN, 4, round=.8)
    c.add(line(27, 13, 21.4, 14, 1), GUN, 4, round=.8)
    c.view()
    x, y = {"s": (20, 14), "n": (12, 18), "e": (14, 12)}[h]
    c.add(circle(x, y, 4), WHITE, 4, round=1.4)
    c.flat(circle(x, y, 2.4), YELLOW[6])
    c.dot(YELLOW[4], (x - 1, y - 1), (x, y))


def iv_stand(c, h):
    c.add(line(16, 27, 9.6, 28.6, 1.1), GUN, 4, round=1)
    c.add(line(16, 27, 22.4, 28.6, 1.1), GUN, 4, round=1)
    c.add(line(16, 27, 16, 30, 1.1), GUN, 4, round=1)
    c.add(line(16, 5, 16, 27, 1), STEEL, 5, round=1)
    c.add(line(10, 5, 22, 5, 1), STEEL, 5, round=1)
    c.add(circle(16, 27, 1.6), GUN, 4, round=1)
    left = 7 if h != "n" else 18
    c.add(box(left, 6.4, left + 7, 16.4, 2), GLASS, 5, round=1.2)
    c.flat(box(left + 1, 10, left + 6, 15.6, 1), RED[3])
    c.flat(box(left + 1, 10, left + 6, 11), RED[5])
    if h != "e":
        o = 18 if h != "n" else 7
        c.add(box(o, 6.4, o + 7, 15, 2), GLASS, 5, round=1.2)
        c.flat(box(o + 1, 9, o + 6, 14.2, 1), TEAL[4])
    t = left + 3.5
    c.add(curve((t, 16.4), (t, 22), (t + (-3 if left < 16 else 3), 25), .7), RED, 3, round=.6)
    c.add(box(13.6, 18, 18.4, 22.4, .8), WHITE, 5, round=1)
    c.dot(GREEN[4], (15, 19), (16, 20))


def sleeper(c, h):
    """A glass-lidded pod with somebody's warm outline of a mattress."""
    c.view(turn=TURN[h])
    c.add(box(5, 1.4, 27, 30.6, 6), WHITE, 4, round=2)
    c.add(box(7.4, 4, 24.6, 24, 6), STEEL, 2, round=1)
    c.add(box(8.6, 5.2, 23.4, 22.8, 5.4), TEAL, 3, round=3, sep=False)
    c.flat(box(11.4, 7.4, 20.6, 11.4, 2), TEAL[5])
    c.flat(box(10.6, 13, 21.4, 21.4, 2.4), TEAL[2])
    c.flat(line(10.4, 10, 10.4, 18, .55), TEAL[6])
    c.flat(line(12.4, 6.8, 15, 6.4, .55), TEAL[6])
    c.add(box(9, 25, 23, 29.4, 1), GUN, 3, round=1)
    c.flat(box(10.4, 26, 16, 28), on(TEAL[4]))
    c.flat(box(18, 26, 19.4, 27.4), on(GREEN[5]))
    c.flat(box(20.4, 26, 21.8, 27.4), on(YELLOW[4]))
    for a in ((7.9, 12, 7.9, 17), (24.1, 12, 24.1, 17)):
        c.flat(line(*a, .5), on(TEAL[5]))
    c.view()


def body_scanner(c, h):
    """A slab that runs through a ring."""
    c.view(turn=TURN[h])
    c.add(box(9.6, 2, 22.4, 30.6, 2), WHITE, 4, round=1.6)
    c.add(box(11.4, 4, 20.6, 28.6, 1.6), TEAL, 3, round=1.4)
    c.flat(box(12.4, 5.4, 19.6, 9.6, 1.6), WHITE[5])
    c.view()
    if h == "e":
        c.add(cut(ellipse(15, 15.6, 6.4, 13.4), ellipse(15.6, 15.6, 2.4, 9)), WHITE, 5, round=2.4)
        c.flat(cut(ellipse(15.4, 15.6, 3.4, 10), ellipse(15.8, 15.6, 2.4, 9)), on(BLUE[5]))
        c.add(box(9, 25, 21, 30, 1.4), STEEL, 3, round=1.4)
    else:
        y = 13 if h == "s" else 17
        c.add(cut(box(2, y - 7, 30, y + 7, 5), box(7, y - 2.6, 25, y + 8, 2.6)), WHITE, 5, round=2.4)
        c.rect(8, y - 3, 16, 1, on(BLUE[5])).rect(7, y - 2, 1, 7, on(BLUE[5])).rect(24, y - 2, 1, 7, on(BLUE[5]))
        c.rect(12, y - 6, 8, 1, STEEL[3])
        if h == "s":
            c.dot(on(GREEN[5]), (5, y + 1)).dot(on(RED[4]), (5, y + 3))


def hydroponics(c, h):
    """A tray of greens under a grow light."""
    c.view(turn=TURN[h])
    c.add(box(2, 5, 30, 29, 2), STEEL, 4, round=1.6)
    c.flat(box(4.4, 9.4, 27.6, 26.6, 1), BROWN[1])
    c.add(box(2, 3, 30, 7, 1.4), WHITE, 4, round=1)
    c.flat(box(4, 5.6, 28, 7.2), on(PURPLE[5]))
    c.view()
    spots = {"s": ((8, 14), (16, 13), (24, 14), (8, 22), (16, 21.6), (24, 22)),
             "n": ((8, 10), (16, 10), (24, 10), (8, 18), (16, 18), (24, 18)),
             "e": ((13, 8), (13, 16), (13, 24), (22, 8), (22, 16), (22, 24))}[h]
    for i, (x, y) in enumerate(spots):
        for a in (-60, 0, 60, 180, 120, 240):
            c.add(turned(ellipse(x, y - 2.2, 1.4, 2.4), x, y, a), GREEN, 3 if a % 180 else 4, round=1.2)
        if i % 2 == 0:
            c.add(circle(x + 1, y + 1, 1.5), RED, 4, round=1.2)
        else:
            c.dot(GREEN[6], (int(x), int(y)), (int(x) - 1, int(y) - 1))


def vent(c, h):
    """A grille in the deck with a slow fan below."""
    c.add(box(4, 4, 28, 28, 2), STEEL, 4, round=1.4)
    c.flat(box(7, 7, 25, 25, 1), INK)
    c.flat(cut(circle(16, 16, 8), circle(16, 16, 2)), GUN[1])
    for a in (20, 140, 260):
        c.add(turned(ellipse(16, 11.6, 2, 4), 16, 16, a), GUN, 3, round=1.4, sep=False)
    c.view(turn=90 if h == "e" else 0)
    for y in (10, 14, 18, 22):
        c.flat(box(7, y - 1, 25, y), STEEL[5])
        c.flat(box(7, y, 25, y + 1), STEEL[2])
    c.view()
    p = {"s": (15, 26), "n": (15, 5), "e": (26, 15)}[h]
    c.rect(p[0], p[1], 2, 1, GREEN[4])
    for x, y in ((5, 5), (26, 5), (5, 26), (26, 26)):
        c.dot(STEEL[1], (x, y))
