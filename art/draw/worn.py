"""Gear on a body, for each worn item: a layer over the pictures of
`people`, drawn in the order of `layers.ron`."""
from math import pi, sin

from kit import *

from .people import ROWS, _arm, _hands, _shoes, boots, raider_bare, suit


def _new():
    return Canvas(32, ROWS)


def grey_jumpsuit(h):
    return suit(_new(), h, STEEL).outline()


def engineering_jumpsuit(h):
    def tape(c, h):
        if h == "e":
            c.rect(11, 23, 9.5, 2, YELLOW[5]).rect(11, 24, 9.5, .5, WHITE[4])
            return
        c.rect(9.5, 23, 13, 2, YELLOW[5]).rect(9.5, 24, 13, .5, WHITE[4])
        for x in (12, 18):
            c.rect(x, 18.5, 2, 4.5, YELLOW[5]).rect(x + .5, 18.5, .5, 5, WHITE[4])
    c = suit(_new(), h, ORANGE, cuffs=YELLOW[5], extra=tape)
    for x, w in ((12.5, 5),) if h == "e" else ((10.5, 5.5), (16, 5.5)):
        c.rect(x, 38.5, w, 1.5, YELLOW[5]).rect(x, 39, w, .5, WHITE[4])
    return c.outline()


def cargo_jumpsuit(h):
    c = suit(_new(), h, OLIVE, belt=BROWN)
    if h == "s":
        c.add(box(11, 20, 15, 24, .4), OLIVE, 4, round=.8)
        c.add(box(17, 20, 21, 24, .4), OLIVE, 4, round=.8)
    for x in ((13,) if h == "e" else (10.6, 17.4)):
        c.add(box(x, 35, x + 4, 39, .4), OLIVE, 4, round=.8)
        c.rect(x + .5, 36, 3, .5, OLIVE[1]).pin(YELLOW[4], (x + 1.5, 36.5))
    if h == "s":
        for x in (11, 17):
            c.rect(x + .5, 21, 3, .5, OLIVE[1]).pin(YELLOW[4], (x + 2, 21.5))
        c.rect(17.5, 19, 3, .5, ORANGE[4])
    elif h == "n":
        c.rect(12, 21.5, 8, 3, OLIVE[2])
        text(c, 12.5, 22, SAND[4], 7, 5)
    return c.outline()


def medical_jumpsuit(h):
    c = suit(_new(), h, WHITE, belt=TEAL, cuffs=TEAL[4])
    x = {"s": 18, "n": 15, "e": 17}[h]
    c.rect(x, 21, 3, 1, TEAL[3]).rect(x + 1, 20, 1, 3, TEAL[3])
    if h == "s":
        c.rect(12.5, 20.5, .5, 2, BLUE[3]).rect(13.5, 20.5, .5, 2, RED[3])
    for x, w in ((12.5, 5),) if h == "e" else ((10.5, 5), (16.5, 5)):
        c.rect(x, 38.5, w, .5, TEAL[4])
    return c.outline()


def work_boots(h):
    c = _new()
    boots(c, h, BROWN, GUN)
    return c.outline()


def insulated_gloves(h):
    c = _new()
    if h == "e":
        c.add(box(13.4, 26.6, 18.4, 30, .8), RED, 3, round=1)
    else:
        c.add(box(5.6, 26.6, 10.4, 30, .8), RED, 3, round=1)
        c.add(box(21.6, 26.6, 26.4, 30, .8), RED, 3, round=1)
    _hands(c, h, YELLOW, 4, 2.2)
    for x in ((13.5,) if h == "e" else (6, 22)):
        c.rect(x, 27.5, 4.5, .5, RED[5]).rect(x, 28.5, 4.5, .5, RED[1])
        for d in (1, 2, 3):
            c.rect(x + d, 31.5, .5, 1.5, YELLOW[2])
    return c.outline()


def armour_vest(h):
    c = _new()
    if h == "e":
        c.add(box(10.4, 17, 21, 30.4, 1.6), BLUE, 2, round=1.6)
        c.add(box(17, 19.4, 21, 25, .8), GUN, 4, round=1)
        c.rect(11, 26, 9, 1, STEEL[4])
        _arm(c, h, BLUE, 2)
        c.erase(box(14, 24, 18, 48))
    else:
        c.add(cut(box(9, 17, 23, 30.6, 1.6), box(13.4, 15, 18.6, 18.6, 1)), BLUE, 2, round=1.8)
        if h == "s":
            c.add(box(10.6, 20, 21.4, 25, .8), GUN, 4, round=1)
            c.add(poly((17.4, 20.6), (20.4, 20.6), (20.4, 22.6), (18.9, 24), (17.4, 22.6)), YELLOW, 4, round=.6)
            text(c, 11.5, 21.5, GUN[6], 5, 4, 5)
            for x in (10, 19.6):
                c.add(box(x, 17.4, x + 2.4, 19.6, .4), GUN, 4, round=.6)
            c.add(box(10.6, 26.4, 15.4, 29.6, .6), GUN, 3, round=1)
            c.add(box(16.6, 26.4, 21.4, 29.6, .6), GUN, 3, round=1)
        else:
            c.rect(11, 21, 10, 4, GUN[2])
            text(c, 12, 22, WHITE[4], 8, 6)
            stitches(c, BLUE[4], (10.4, 19), (10.4, 29), (21.6, 29), (21.6, 19))
        c.rect(10, 25, 12, 1, STEEL[4])
        if h == "s":
            for x in (10.6, 16.6):
                c.rect(x + .5, 27.5, 4, .5, GUN[1]).rect(x + 2, 27, 1, 1, STEEL[5])
    return c.outline()


def security_helmet(h):
    c = _new()
    if h == "e":
        c.add(cut(box(9.4, 2.6, 22, 16.4, 4), poly((17, 9), (24, 9), (24, 18), (14.6, 18), (14.6, 13))), BLUE, 2, round=2.4)
        c.add(poly((17, 8.4), (22.6, 8.4), (22.6, 13.4), (18, 13.4)), GLASS, 4, round=1)
        c.rect(11, 7, 11, 1, RED[4])
    else:
        c.add(box(9, 2.6, 23, 15.6, 4), BLUE, 2, round=2.6)
        if h == "s":
            c.add(box(10.6, 9, 21.4, 14, 1.4), GLASS, 4, round=1.2)
            c.dot(GLASS[6], (12, 10), (13, 10), (12, 11), (15, 10), (14, 11))
            c.erase(box(12, 14.4, 20, 18))
        c.rect(10, 7, 12, 1, RED[4])
    c.rect(11, 8, 10.5, .5, RED[1])
    c.flat(curve((10.4, 6.6), (12, 3.8), (15, 3.4), .35), BLUE[5], only=True)
    if h == "s":
        c.flat(line(13.6, 13.4, 16, 9.6, .5), GLASS[6]).rect(11, 13, 10, .5, GLASS[2])
        c.add(poly((14.6, 3.4), (17.4, 3.4), (17.4, 5.4), (16, 6.8), (14.6, 5.4)), YELLOW, 4, round=.6)
    elif h == "n":
        c.rect(13, 10, 6, .5, BLUE[0]).rect(13, 12, 6, .5, BLUE[0]).rect(13, 10.5, 6, .5, BLUE[4]).rect(13, 12.5, 6, .5, BLUE[4])
    else:
        c.flat(line(19, 12.6, 21, 9.4, .4), GLASS[6])
        screws(c, GUN, (16.5, 9))
    return c.outline()


def hard_hat(h):
    c = _new()
    if h == "e":
        c.add(both(box(10, 2, 21.6, 16, 5), box(0, 0, 32, 8.6)), YELLOW, 3, round=2.4)
        c.add(box(9.4, 7.6, 25, 9.6, .9), YELLOW, 4, round=.9)
    else:
        c.add(both(box(9.6, 2, 22.4, 16, 5), box(0, 0, 32, 8.6)), YELLOW, 3, round=2.6)
        c.add(both(box(14.6, 1.4, 17.4, 10, 1), box(0, 0, 32, 8)), YELLOW, 4, round=1)
        c.add(box(8.6, 7.6, 23.4, 9.8, .9), YELLOW, 4, round=.9)
    if h != "e":
        ribs(c, 11, 4.5, 0, 2, YELLOW, 3, 1.5, 2.5)
        ribs(c, 19, 4.5, 0, 2, YELLOW, 3, 1.5, 2.5)
        c.rect(9.5, 9, 13, .5, YELLOW[1])
        if h == "s":
            c.add(box(14.2, 4.6, 17.8, 7.8, .7), GUN, 3, round=.6)
            c.flat(circle(16, 6.2, 1.1), WHITE[5]).pin(WHITE[6], (15.5, 5.5))
    else:
        c.rect(10.5, 9, 14, .5, YELLOW[1]).flat(curve((12, 6), (13, 3.6), (16, 3), .35), YELLOW[6], only=True)
        c.add(box(20, 5, 22.4, 7.8, .6), GUN, 3, round=.6).rect(22, 5.5, .5, 1.5, WHITE[6])
    return c.outline()


def eva_helmet(h):
    c = _new()
    c.add(box(8.6, 14.6, 23.4, 18.4, 1.4) if h != "e" else box(10, 14.6, 22, 18.4, 1.4), STEEL, 4, round=1.2)
    c.add(box(8, 2, 24, 17, 5.6) if h != "e" else box(8.6, 2, 23.4, 17, 5.6), WHITE, 5, round=3)
    if h == "s":
        c.add(box(10, 6, 22, 14.4, 3), GUN, 2, round=0)
        c.add(box(11, 7, 21, 13.4, 2.4), YELLOW, 3, round=2, sep=False)
        c.dot(YELLOW[6], (12, 8), (13, 8), (12, 9), (14, 8), (13, 9))
    elif h == "e":
        c.add(box(15, 6, 23.4, 14.4, 2.6), GUN, 2, round=0)
        c.add(box(16, 7, 23, 13.4, 2), YELLOW, 3, round=2, sep=False)
        c.dot(YELLOW[6], (17, 8), (18, 8), (17, 9))
        c.add(circle(12, 11, 1.6), ORANGE, 3, round=1)
    else:
        c.add(box(12, 6, 20, 13, 1.6), WHITE, 3, round=1)
        c.rect(14, 8, 4, 1, WHITE[1]).rect(14, 10, 4, 1, WHITE[1])
    if h == "s":
        c.flat(poly((12.4, 7.6), (14.6, 7.6), (12.6, 12.4), (11.8, 11.4)), YELLOW[5]).flat(line(16, 7.6, 14, 12.6, .3), YELLOW[5])
        c.flat(line(20, 12.4, 20.4, 9, .3), YELLOW[1])
        for x in (8, 22.4):
            c.add(box(x, 8, x + 1.8, 13, .7), ORANGE, 3, round=.6).rect(x + .5, 9.5, .5, 2, ORANGE[1])
        c.add(box(19, 3, 21.6, 5.4, .6), GUN, 3, round=.5).rect(19.5, 3.5, 1.5, 1, WHITE[6])
    elif h == "e":
        c.flat(line(17, 12, 19, 7.8, .5), YELLOW[5]).pin(ORANGE[6], (11.5, 10))
        c.add(box(18, 3, 21, 5.4, .6), GUN, 3, round=.5).rect(20, 3.5, 1, 1, WHITE[6])
    for x in ((11, 15, 20) if h == "e" else (10, 14, 17, 21)):
        c.pin(STEEL[1], (x, 16.5)).pin(STEEL[6], (x - .5, 16))
    c.rect(10, 17.5, 12, .5, STEEL[1])
    return c.outline()


def eva_suit(h):
    c = _new()
    _hands(c, h, GUN, 4, 2.3) if h != "e" else None
    if h == "e":
        c.add(box(11.4, 30, 19.6, 45, 1.6), WHITE, 4, round=2)
        c.add(box(9.8, 17, 21.2, 33, 2.6), WHITE, 5, round=2.6)
    else:
        c.add(box(9.4, 30, 16.2, 45, 1.6), WHITE, 4, round=2)
        c.add(box(15.8, 30, 22.6, 45, 1.6), WHITE, 4, round=2)
        c.add(box(8.6, 17, 23.4, 33, 2.6), WHITE, 5, round=2.6)
    _shoes(c, h, GUN, 4, 41)
    if h == "s":
        c.add(box(11.6, 21, 20.4, 27, 1), GUN, 4, round=1)
        c.rect(12.5, 22, 4, 2, TEAL[2]).pin(TEAL[5], (13, 23), (13.5, 22.5), (14, 22.5), (14.5, 23), (15.5, 23))
        c.rect(12.5, 25, 4, .5, STEEL[4]).flat(circle(18.4, 22.8, .6), RED[4]).flat(circle(18.4, 24.6, .6), YELLOW[4])
        c.add(curve((20, 24), (22.6, 22), (20, 17.6), .6), GUN, 4, round=.5)
    elif h == "n":
        c.add(box(10.6, 19, 21.4, 30, 1.6), STEEL, 4, round=1.4)
        c.rect(12, 22, 8, 1, STEEL[2]).rect(12, 25, 8, 1, STEEL[2])
    if h == "e":
        _hands(c, h, GUN, 4, 2.3)
    _arm(c, h, WHITE, 5, 2.7)
    for x in ((13, 6),) if h == "e" else ((6, 5), (21, 5)):
        c.rect(x[0], 23, x[1], 1, ORANGE[3])
        c.rect(x[0], 24, x[1], .5, ORANGE[1])
    for x, w in ((12.5, 6.5),) if h == "e" else ((10, 5.5), (16.5, 5.5)):
        for y in (35.5, 37):
            c.rect(x, y, w, .5, WHITE[2]).rect(x, y + .5, w, .5, WHITE[6])
    if h == "s":
        stitches(c, WHITE[2], (10, 20), (10, 31), (22, 31), (22, 20))
    elif h == "n":
        ribs(c, 12.5, 26, 7, 3, STEEL, 4)
        c.rect(12.5, 20.5, 3, .5, TEAL[4])
    return c.outline()


def backpack(h):
    c = _new()
    if h == "s":
        # Only its straps, and its edges past the shoulders.
        for x in (11, 19):
            c.rect(x, 17, 2, 10, OLIVE[3]).rect(x, 17, 1, 10, OLIVE[4]).rect(x, 27, 2, 1, OLIVE[0])
            c.rect(x, 21.5, 2, 1.5, YELLOW[4]).rect(x + .5, 22, 1, .5, BROWN[1])
            stitches(c, OLIVE[5], (x + 1.5, 18), (x + 1.5, 26))
        return c
    if h == "n":
        c.add(box(9, 16.6, 23, 31.6, 3), OLIVE, 3, round=2.2)
        c.add(box(11, 24, 21, 30.4, 1.2), OLIVE, 4, round=1.2)
        c.rect(12, 26, 8, 1, OLIVE[1])
        c.add(box(12, 17.4, 14, 23, .4), BROWN, 4, round=.8)
        c.add(box(18, 17.4, 20, 23, .4), BROWN, 4, round=.8)
    else:
        c.add(box(5.4, 17, 12, 31, 2.4), OLIVE, 3, round=2)
        c.add(box(4.6, 24, 8, 30, 1), OLIVE, 4, round=1)
        c.rect(12, 18, 6, 1, OLIVE[2])
    if h == "n":
        c.rect(11.5, 26, 9, .5, OLIVE[0]).rect(11.5, 26.5, 9, .5, OLIVE[5]).rect(15.5, 26, 1, 2, STEEL[5])
        stitches(c, OLIVE[1], (11.8, 28), (11.8, 29.6), (20.2, 29.6), (20.2, 28))
        for x in (12, 18):
            c.rect(x, 21, 2, 2, YELLOW[4]).rect(x + .5, 21.5, 1, 1, BROWN[1])
        c.add(box(14.6, 18, 17.4, 20, .4), ORANGE, 3, round=.4)
    else:
        c.rect(5, 25.5, 3, .5, OLIVE[1]).rect(6, 25, 1, 1.5, YELLOW[4])
        stitches(c, OLIVE[1], (10.6, 19), (10.6, 29))
        c.rect(7, 21, 4, .5, OLIVE[2]).rect(12, 18.5, 6, .5, OLIVE[4])
    return c.outline()


def oxygen_tank(h):
    c = _new()
    if h == "s":
        c.rect(11, 17, 2, 12, GUN[3]).rect(19, 17, 2, 12, GUN[3])
        c.rect(11, 17, 1, 12, GUN[4]).rect(19, 17, 1, 12, GUN[4])
        return c
    x0, x1 = (11.4, 20.6) if h == "n" else (5.4, 11.4)
    c.add(box((x0 + x1) / 2 - 1.6, 14, (x0 + x1) / 2 + 1.6, 18, .6), STEEL, 4, round=1)
    c.add(box(x0, 16.4, x1, 32, 2.8), BLUE, 3, round=3)
    c.rect(int(x0 + .6), 21, int(x1 - x0), 3, WHITE[4])
    c.rect(x0 + .5, 21, x1 - x0 - 1, .5, WHITE[6]).rect(x0 + .5, 23.5, x1 - x0 - 1, .5, WHITE[2])
    mid = (x0 + x1) / 2
    c.flat(cut(circle(mid - .8, 22.5, .9), circle(mid - .8, 22.5, .4)), BLUE[2]).rect(mid + .5, 22.5, 1, .5, BLUE[2])
    c.add(circle(mid, 15.6, 1.2), WHITE, 5, round=.5).pin(RED[3], (mid, 15))
    c.flat(line(x0 + 1.6, 18.6, x0 + 1.6, 20, .4), BLUE[6], only=True).rect(x0 + 1, 28, x1 - x0 - 2, .5, BLUE[1])
    return c.outline()


def toolbelt(h):
    c = _new()
    if h == "e":
        c.rect(11, 29, 9, 2, BROWN[3]).rect(11, 29, 9, 1, BROWN[4])
        c.add(box(12, 29, 15.6, 34.6, .8), BROWN, 3, round=1)
        c.rect(13, 27, 1, 3, STEEL[5])
    else:
        c.rect(10, 29, 12, 2, BROWN[3]).rect(10, 29, 12, 1, BROWN[4])
        c.add(box(9, 29.4, 13, 34.6, .8), BROWN, 3, round=1)
        c.add(box(19, 29.4, 23, 34.6, .8), BROWN, 3, round=1)
        c.rect(10, 31, 2, 1, BROWN[1]).rect(20, 31, 2, 1, BROWN[1])
        c.dot(YELLOW[4], (15, 29), (16, 29), (15, 30), (16, 30)) if h == "s" else None
        c.rect(20, 27, 1, 2, RED[3]).rect(11, 27, 1, 2, STEEL[5])
    if h == "e":
        c.rect(12.5, 31, 2.5, .5, BROWN[1]).pin(YELLOW[5], (13.5, 31.5))
        stitches(c, BROWN[5], (12.8, 32), (12.8, 34), (14.8, 34), (14.8, 32), gap=1)
    else:
        for x in (9, 19):
            c.rect(x + .5, 31, 3, .5, BROWN[1]).pin(YELLOW[5], (x + 2, 31.5))
            stitches(c, BROWN[5], (x + .8, 32), (x + .8, 34), (x + 3.2, 34), (x + 3.2, 32), gap=1)
        if h == "s":
            c.rect(14.5, 28.5, 3, 3, YELLOW[2]).rect(14.5, 28.5, 3, .5, YELLOW[5]).rect(15.5, 29.5, 1, 1, BROWN[1])
    return c.outline()


def flashlight(h):
    c = _new()
    x = {"s": 21, "n": 11, "e": 13}[h]
    c.add(line(x, 30, x, 35, 1.2), GUN, 4, round=1)
    c.add(box(x - 1.8, 28.4, x + 1.8, 31, .6), YELLOW, 4, round=1)
    threads(c, x, 32, x, 34.6, 1.1, 3, GUN[1])
    c.rect(x - 1.5, 30, 3, .5, YELLOW[2]).pin(YELLOW[6], (x - 1, 29))
    return c.outline()


def id_card(h, band=TEAL):
    c = _new()
    if h == "s":
        c.rect(17.5, 19.5, 4.5, 5, INK).rect(18, 20, 3.5, 4, WHITE[5]).rect(18, 20, 3.5, 1, band[3])
        c.rect(18, 21.5, 1.5, 1.5, SKIN[4]).rect(18, 21.5, 1.5, .5, BROWN[2])
        c.rect(20, 21.5, 1, .5, WHITE[2]).rect(20, 22.5, 1.5, .5, WHITE[2]).rect(18, 23.5, 3, .5, WHITE[2])
        c.rect(19, 19, 1.5, .5, STEEL[5])
    elif h == "e":
        c.rect(18.5, 19.5, 2.5, 5, INK).rect(19, 20, 1.5, 4, WHITE[5]).rect(19, 20, 1.5, 1, band[3]).rect(19, 22, 1, .5, WHITE[2])
    else:
        c.pin(WHITE[5], (22, 20), (22, 20.5))
    return c


def id_card_engineer(h):
    return id_card(h, RED)


def id_card_cargo(h):
    return id_card(h, YELLOW)


def id_card_assistant(h):
    return id_card(h, BLUE)


def id_card_medic(h):
    return id_card(h, WHITE)


def headset(h):
    c = _new()
    if h == "e":
        c.add(line(14.6, 4, 14.6, 10, .9), GUN, 4, round=.8)
        c.add(circle(14.6, 11.4, 2), GUN, 4, round=1)
        c.add(line(15, 13, 19, 14.6, .55), STEEL, 4, round=.5)
        c.rect(14, 11, 1, 1, RED[4])
    else:
        c.add(both(cut(box(9.4, 3, 22.6, 20, 4), box(10.6, 4.4, 21.4, 20, 3)), box(0, 0, 32, 10)), GUN, 4, round=.8)
        c.add(box(8.6, 9.4, 11, 14, .8), GUN, 4, round=1)
        c.add(box(21, 9.4, 23.4, 14, .8), GUN, 4, round=1)
        if h == "s":
            c.flat(line(10, 14, 13.4, 15.4, .55), STEEL[4])
    if h == "e":
        c.flat(circle(14.6, 11.4, 1.1), GUN[1]).pin(RED[4], (14.5, 11)).pin(GUN[6], (14, 5), (14, 6.5))
        c.add(circle(19.4, 14.8, .8), GUN, 3, round=.5)
    else:
        for x in (9, 21.5):
            ribs(c, x, 10.5, 1.5, 3, GUN, 4)
        c.flat(curve((10.4, 6), (12, 3.8), (15, 3.6), .3), GUN[6], only=True)
        if h == "s":
            c.add(circle(13.8, 15.4, .8), GUN, 3, round=.5)
    return c.outline()


def meson_goggles(h):
    c = _new()
    if h == "n":
        c.rect(10, 11, 12, 1, GUN[2])
        return c
    if h == "e":
        c.rect(11, 11, 6, 1, GUN[2])
        c.add(box(16.4, 9.4, 21.6, 13, .8), GUN, 3, round=.8)
        c.rect(18, 10, 3, 2, on(GREEN[4])).dot(on(GREEN[6]), (18, 10))
    else:
        c.add(box(10.4, 9.4, 21.6, 13.2, 1), GUN, 3, round=.8)
        for x in (12, 17):
            c.rect(x, 10, 3, 2, on(GREEN[4])).dot(on(GREEN[6]), (x, 10))
    if h == "e":
        c.rect(17.5, 10, 3.5, 2.5, on(GREEN[3])).rect(17.5, 10, 2, .5, on(GREEN[6])).rect(17.5, 12, 3.5, .5, on(GREEN[2]))
    else:
        for x in (11.5, 17):
            c.flat(box(x, 10, x + 3.5, 12.6, .8), on(GREEN[3])).flat(line(x + .8, 11.4, x + 1.8, 10.4, .35), on(GREEN[6]))
            c.rect(x + .5, 12, 2.5, .5, on(GREEN[2]))
        c.rect(15.5, 10.5, 1, .5, GUN[5])
    return c.outline()


def gas_mask(h):
    c = _new()
    if h == "n":
        c.rect(10, 11, 12, 1, GUN[2]).rect(10, 14, 12, 1, GUN[2])
        return c
    if h == "e":
        c.add(poly((14, 8), (21.6, 8), (22, 16.4), (17, 17), (13.6, 14)), GUN, 3, round=1.4)
        c.rect(18, 10, 3, 2, ORANGE[4]).dot(ORANGE[6], (18, 10))
        c.add(circle(21.6, 15.4, 2), STEEL, 4, round=1)
    else:
        c.add(poly((10.6, 8.4), (21.4, 8.4), (21.4, 14), (18, 18), (14, 18), (10.6, 14)), GUN, 3, round=1.4)
        for x in (12, 17):
            c.rect(x, 10, 3, 3, ORANGE[4]).dot(ORANGE[6], (x, 10)).dot(ORANGE[2], (x + 2, 12))
        c.add(circle(16, 16, 2.2), STEEL, 4, round=1)
        c.dot(GUN[1], (15, 15), (16, 16))
    if h == "e":
        c.rect(17.5, 9.5, 3.5, 3, ORANGE[3]).rect(17.5, 9.5, 2, .5, ORANGE[6]).rect(17.5, 12, 3.5, .5, ORANGE[1])
        c.rect(21, 14.5, .5, 2, STEEL[1]).rect(22, 14.5, .5, 2, STEEL[1]).rect(11, 10, 4, .5, GUN[1])
    else:
        for x in (11.5, 17):
            c.flat(box(x, 9.6, x + 3.5, 12.8, 1), ORANGE[3]).flat(line(x + .8, 11.4, x + 1.9, 10.2, .4), ORANGE[6]).rect(x + .5, 12, 2.5, .5, ORANGE[1])
        c.flat(circle(16, 16, 1.5), GUN[1])
        for y in (15, 16, 17):
            c.rect(15, y, 2, .5, STEEL[4])
        c.flat(line(16, 8.8, 16, 13, .28), GUN[1])
    return c.outline()


def tie(h):
    c = _new()
    if h == "s":
        c.add(poly((15.2, 18.6), (16.8, 18.6), (18, 25.6), (16, 28), (14, 25.6)), RED, 3, round=.8)
        c.add(poly((14.4, 17), (17.6, 17), (16.9, 19), (15.1, 19)), RED, 4, round=.6)
        for y in (20.6, 23, 25.4):
            c.flat(line(14, y + .8, 18, y - .8, .4), YELLOW[4], only=True)
        return c.outline()
    if h == "n":
        c.rect(12, 17, 8, 1, RED[3]).rect(12, 17, 8, .5, RED[5])
    else:
        c.add(poly((19.6, 18), (20.8, 18), (21.2, 25), (20, 26.6)), RED, 3, round=.5).rect(17.5, 17, 3, 1, RED[4])
        c.rect(20, 20.5, 1, .5, YELLOW[4]).rect(20, 23, 1, .5, YELLOW[4])
    return c


def handcuffs(h):
    c = _new()
    if h == "s":
        for i in range(8):
            x = 9.6 + i * 1.8
            c.add(ellipse(x, 29.4 + sin(i / 7 * pi) * 2, 1.1, .6), STEEL, 3 + i % 2, round=.5)
    for x in ((13.6,) if h == "e" else (5.6, 21.8)):
        c.add(box(x, 27.6, x + 4.6, 30, .7), STEEL, 4, round=.8)
        c.rect(x + .5, 28, 3, .5, STEEL[6]).rect(x + 2, 28.5, .5, 1, INK)
    return c.outline()


def leg_cuffs(h):
    c = _new()
    if h != "e":
        for i in range(4):
            c.add(ellipse(14 + i * 1.3, 42.4 + (i in (1, 2)) * .8, .9, .6), STEEL, 3 + i % 2, round=.5)
    for x, w in ((11.8, 6.4),) if h == "e" else ((9.6, 5.4), (17, 5.4)):
        c.add(box(x, 40.8, x + w, 43.4, .7), STEEL, 4, round=.8)
        c.rect(x + .5, 41, w - 1.5, .5, STEEL[6]).rect(x + w / 2, 41.5, .5, 1, INK)
    return c.outline()


def raider_fatigues(h):
    c = suit(_new(), h, GUN, legs=OLIVE, cuffs=RED[3], belt=BROWN)
    for x in ((13,) if h == "e" else (10.6, 17)):
        c.add(box(x, 35.6, x + 4.4, 39.4, .8), GUN, 3, round=1).rect(x + 1, 37, 2.5, .5, GUN[1])
    return c.outline()


def combat_boots(h):
    c = _new()
    boots(c, h, GUN, STEEL)
    return c.outline()


def red_bandana(h):
    """Tied over the nose and mouth."""
    c = _new()
    if h == "s":
        c.add(poly((10.6, 12.6), (21.4, 12.6), (20, 17), (16, 19.4), (12, 17)), RED, 3, round=1)
        c.flat(curve((12, 14), (16, 15.4), (20, 14), .28), RED[1]).flat(curve((13, 16), (16, 17), (19, 16), .28), RED[1])
        c.pin(RED[6], (13, 14.5), (16, 16), (19, 14.5))
    elif h == "e":
        c.add(poly((11, 13), (8, 15.4), (9, 17.4), (11.8, 14.6)), RED, 3, round=.8)
        c.add(box(11, 12.4, 21.6, 16.8, 1.4), RED, 3, round=1)
        c.flat(curve((12, 14), (16, 15.6), (21, 14), .28), RED[1])
    else:
        c.add(box(10.6, 12, 21.4, 14.6, .8), RED, 3, round=.8)
        c.add(poly((14.6, 13.4), (17.4, 13.4), (18.4, 17.6), (16.4, 16.4), (13.8, 18)), RED, 4, round=.8)
    return c.outline()


def spiked_harness(h):
    """A strap of shells across the chest, a spiked plate on each shoulder."""
    c = _new()
    if h == "s":
        c.flat(line(12, 18.6, 20, 28, 1), BROWN[4]).flat(line(12.6, 18.2, 20.6, 27.6, .28), BROWN[6])
        for x, y in ((13.4, 20.4), (15.4, 22.8), (17.4, 25.2)):
            c.add(line(x - .7, y + .8, x + .9, y - .8, .7), YELLOW, 4, round=.6)
    elif h == "n":
        c.flat(line(20, 18.6, 12, 28, 1), BROWN[4]).flat(line(19.4, 18.2, 11.4, 27.6, .28), BROWN[6])
    else:
        c.flat(line(18.6, 19, 19.4, 28, .8), BROWN[4])
    for x in ((15.8,) if h == "e" else (8.4, 23.6)):
        c.add(ellipse(x, 19.4, 3, 2.4), STEEL, 3, round=1.6)
        c.add(poly((x - .8, 18.2), (x, 15.6), (x + .8, 18.2)), STEEL, 5, round=.6)
        c.pin(STEEL[1], (x - 2, 19.5), (x + 1.5, 19.5))
    return c.outline()


def raider_dressed(h):
    """A raider with it all on. Only for games saved before raiders wore
    things: their own definitions name this picture."""
    c = raider_bare(h)
    for f in (raider_fatigues, combat_boots, spiked_harness, red_bandana):
        c.over(f(h))
    return c


ALL = [grey_jumpsuit, engineering_jumpsuit, cargo_jumpsuit, medical_jumpsuit, work_boots, insulated_gloves, armour_vest,
       security_helmet, hard_hat, eva_helmet, eva_suit, backpack, oxygen_tank, toolbelt, flashlight,
       id_card, id_card_engineer, id_card_cargo, id_card_assistant, id_card_medic, headset, meson_goggles, gas_mask,
       tie, handcuffs, leg_cuffs, raider_fatigues, combat_boots, red_bandana, spiked_harness]
