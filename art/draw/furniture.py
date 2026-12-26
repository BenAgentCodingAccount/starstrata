"""Furniture, beds and the medbay. A bed's head is the end its heading
turns away from: facing south, the pillow is at the north."""
from random import Random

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
    if h != "n":
        c.flat(line(x0 + 2, 11.4, x0 + 3.4, 10, .35), on(WHITE[6])).rect(x0 + 1.5, 19, x1 - x0 - 3, .5, on(YELLOW[4]))
        for x in range(x0 + 4, x1 - 1, 4):
            c.rect(x, 8, .5, 13, YELLOW[1])
    screws(c, YELLOW, (7, 7.5), (24, 7.5), (7, 20.5), (24, 20.5))
    c.rect(10, 25, 12, .5, GUN[1]).rect(10, 25.5, 12, .5, GUN[5])
    threads(c, 13.4, 3.6, 18.6, 3.6, .9, 6, GUN[2])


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
    if h == "s":
        c.rect(15.5, 9, .5, 20, STEEL[1]).rect(17, 9, .5, 20, STEEL[5])
        for x in (7, 19):
            ribs(c, x, 12, 7, 3, STEEL, 3, 2)
            c.rect(x, 24.5, 7, .5, STEEL[5])
        c.rect(6, 20, 5, .5, BLUE[6]).rect(6.5, 21, 3, .5, WHITE[5]).rect(20.5, 20, 5, 2, WHITE[5]).rect(21, 20.5, 3, .5, GUN[2])
        for x in (14, 18):
            c.rect(x, 18, .5, 4, YELLOW[6]).pin(INK, (x + .5, 20.5))
        for y in (11, 25):
            c.rect(4, y, 1, 2, STEEL[5]).rect(27, y, 1, 2, STEEL[1])
    elif h == "n":
        ribs(c, 9, 14, 14, 4, STEEL, 2, 3)
    else:
        ribs(c, 10, 14, 9, 3, STEEL, 2, 3)
        c.rect(23.5, 9, .5, 20, STEEL[5]).rect(25, 17, .5, 4, YELLOW[6])
    c.rect(7, 4, 18, .5, STEEL[6])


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
    # A brushed top, and the bolts of its legs.
    for x, y, w in ((9, 11, 5), (17, 14, 6), (11, 16, 3)):
        c.rect(x, y, w, .5, STEEL[5])
    if h == "e":
        c.rect(7, 25, 18, .5, STEEL[1])
        screws(c, STEEL, (7.5, 2.5), (23.5, 2.5), (7.5, 23), (23.5, 23))
    else:
        c.rect(2, 21, 28, .5, STEEL[1]).rect(2, 22.5, 28, .5, STEEL[4])
        screws(c, STEEL, (2.5, 6.5), (28.5, 6.5), (2.5, 19), (28.5, 19))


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
    c.view(turn=TURN[h])
    c.flat(curve((11, 7.4), (16, 6.4), (21, 7.4), .35), WHITE[6]).flat(curve((12, 10.4), (16, 9.6), (19, 10.6), .3), WHITE[3])
    stitches(c, blanket[1], (8.4, 17.6), (23.6, 17.6), gap=1.2)
    stitches(c, blanket[5], (8.4, 27.4), (23.6, 27.4), gap=1.2)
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
    c.view(turn=TURN[h])
    stitches(c, GREEN[4], (10.4, 12.4), (10.4, 26), (21.6, 26), (21.6, 12.4))
    for y in (16.5, 22.5):
        c.flat(box(15, y - 1, 17, y + 1), STEEL[6]).flat(box(15.5, y - .5, 16.5, y + .5), INK)
    c.flat(curve((12, 5.4), (16, 4.6), (20, 5.4), .35), GREEN[5])
    c.view()
    for i, j in ((-1.2, -.6), (.8, -1.2), (.6, 1), (-1, 1.2)):
        c.flat(circle(x + i, y + j, .6), on(WHITE[6]))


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
    c.flat(line(15.6, 6, 15.6, 17, .28), STEEL[6])
    for i in range(4):
        c.rect(left + 5, 8.5 + i * 1.5, 1.5, .5, RED[1])
    c.flat(line(left + 1.4, 8.6, left + 1.4, 14, .35), WHITE[6]).pin(RED[6], (left + 3, 12))
    c.rect(14.5, 18.5, 3, 1.5, GUN[1]).rect(14.5, 19, 2, .5, GREEN[5])
    c.rect(14.5, 21, 1, .5, RED[4]).rect(16.5, 21, 1, .5, GUN[2])
    for x, y in ((9.6, 28.6), (22.4, 28.6), (16, 30)):
        c.flat(circle(x, y, .9), INK).pin(GUN[5], (x - .5, y - .5))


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
    c.view(turn=TURN[h])
    c.flat(curve((12, 9), (16, 8.2), (20, 9), .3), TEAL[6]).flat(line(12.4, 14.4, 12.4, 20, .3), TEAL[3])
    for x in (13.4, 15.4, 17.4):
        c.flat(box(x - 3, 26.6, x - 2, 27), on(TEAL[6]))
    for x, y in ((7, 3.6), (25, 3.6), (7, 27.8), (25, 27.8)):
        c.flat(circle(x, y, .55), WHITE[2])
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
    c.view(turn=TURN[h])
    stitches(c, TEAL[1], (12.4, 11), (12.4, 27.4), (19.6, 27.4), (19.6, 11))
    c.view()
    if h == "e":
        c.rect(10, 26.5, 6, 2, GUN[1]).rect(10.5, 27, 3, .5, on(GREEN[5])).rect(18, 27, 1, 1, on(RED[4]))
        c.flat(curve((10.4, 10), (11, 5), (14, 3.4), .35), WHITE[6])
    else:
        text(c, 12.5, y - 4.5, BLUE[3], 6)
        c.rect(26, y, 3, 4, GUN[1]).rect(26.5, y + .5, 2, .5, on(TEAL[5])).rect(26.5, y + 1.5, 1.5, .5, on(GREEN[5])).rect(26.5, y + 2.5, 2, .5, on(YELLOW[4]))
        c.rect(8, y - 3, 16, .5, on(BLUE[6]))


def hydroponics(c, h):
    """An empty tray of soil between two grow lights. What grows in it is
    laid over it (`crops.py`)."""
    c.add(box(2, 3, 30, 30, 2), STEEL, 4, round=1.6)
    c.flat(box(5, 5, 27, 27, 1), INK)
    c.flat(box(6, 6, 26, 26, 1), BROWN[2])
    for y in (9, 15, 21):
        c.rect(6, y, 20, 1, BROWN[1]).rect(6, y + 2, 20, 1, BROWN[3])
    for x in (3, 28):
        c.rect(x, 6, 1, 20, on(PURPLE[5]))
    # The controls, on the side it is turned to.
    c.view(turn=TURN[h])
    c.rect(13, 28, 6, 1, GUN[1]).dot(on(GREEN[5]), (14, 28)).dot(on(BLUE[5]), (17, 28))
    c.view()
    r = Random(8)
    for _ in range(60):
        x, y = 6 + r.randrange(39) / 2, 6 + r.randrange(39) / 2
        c.pin(BROWN[r.choice((1, 3, 4))], (x, y))
    # A drip line down the middle of each row, and the lights' tubes.
    for y in (12.5, 18.5):
        c.rect(6, y, 20, .5, GUN[2])
        for x in range(8, 26, 4):
            c.pin(BLUE[5], (x, y))
    for x in (3, 28):
        c.rect(x, 6, .5, 20, on(PURPLE[6])).rect(x, 5, 1, 1, STEEL[2]).rect(x, 26, 1, 1, STEEL[2])
    screws(c, STEEL, (3, 3.8), (28, 3.8), (3, 28), (28, 28))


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
    c.view(turn=90 if h == "e" else 0)
    for x in (12, 19.5):
        c.rect(x, 8, .5, 16, STEEL[3])
    c.view()
    screws(c, STEEL, (5, 5), (26, 5), (5, 26), (26, 26))
    c.pin(GREEN[6], (p[0], p[1]))
