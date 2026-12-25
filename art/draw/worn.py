"""Gear on a body, for each worn item: a layer over the pictures of
`people`, drawn in the order of `layers.ron`."""
from kit import *

from .people import ROWS, _arm, _hands, _legs, _shoes, _trunk, suit


def _new():
    return Canvas(32, ROWS)


def grey_jumpsuit(h):
    return suit(_new(), h, STEEL).outline()


def engineering_jumpsuit(h):
    c = suit(_new(), h, ORANGE, cuffs=YELLOW[5])
    x, w = (12, 8) if h == "e" else (10, 12)
    if h == "e":
        c.rect(18, 23, 2, 2, YELLOW[5]).rect(11, 23, 2, 2, YELLOW[5])
    else:
        c.rect(11, 23, 10, 2, YELLOW[5])
    c.rect(x + 1 if h != "e" else 13, 39, 4, 1, YELLOW[5])
    if h != "e":
        c.rect(17, 39, 4, 1, YELLOW[5])
    return c.outline()


def cargo_jumpsuit(h):
    c = suit(_new(), h, OLIVE, belt=BROWN)
    if h == "s":
        c.add(box(11, 20, 15, 24, .4), OLIVE, 4, round=.8)
        c.add(box(17, 20, 21, 24, .4), OLIVE, 4, round=.8)
    for x in ((13,) if h == "e" else (10.6, 17.4)):
        c.add(box(x, 35, x + 4, 39, .4), OLIVE, 4, round=.8)
    return c.outline()


def medical_jumpsuit(h):
    c = suit(_new(), h, WHITE, belt=TEAL, cuffs=TEAL[4])
    x = {"s": 18, "n": 15, "e": 17}[h]
    c.rect(x, 21, 3, 1, TEAL[3]).rect(x + 1, 20, 1, 3, TEAL[3])
    return c.outline()


def work_boots(h):
    c = _new()
    _shoes(c, h, BROWN, 3, 40)
    if h == "s":
        c.rect(12, 42, 2, 1, SAND[5]).rect(18, 42, 2, 1, SAND[5])
    c.rect(12 if h == "e" else 10, 46, 8 if h == "e" else 6, 1, GUN[1])
    if h != "e":
        c.rect(16, 46, 6, 1, GUN[1])
    return c.outline()


def insulated_gloves(h):
    c = _new()
    if h == "e":
        c.add(box(13.4, 26.6, 18.4, 30, .8), RED, 3, round=1)
    else:
        c.add(box(5.6, 26.6, 10.4, 30, .8), RED, 3, round=1)
        c.add(box(21.6, 26.6, 26.4, 30, .8), RED, 3, round=1)
    _hands(c, h, YELLOW, 4, 2.2)
    return c.outline()


def armour_vest(h):
    c = _new()
    if h == "e":
        c.add(box(10.4, 17, 21, 30.4, 1.6), BLUE, 2, round=1.6)
        c.add(box(17, 19.4, 21, 25, .8), GUN, 4, round=1)
        c.rect(11, 26, 9, 1, STEEL[4])
        _arm(c, h, BLUE, 2)
        c.px = {p: v for p, v in c.px.items() if p[1] < 24 or not 13 < p[0] < 18 or p[1] < 22}
    else:
        c.add(cut(box(9, 17, 23, 30.6, 1.6), box(13.4, 15, 18.6, 18.6, 1)), BLUE, 2, round=1.8)
        if h == "s":
            c.add(box(10.6, 20, 21.4, 25, .8), GUN, 4, round=1)
            c.rect(17, 21, 3, 2, YELLOW[4])
            c.add(box(10.6, 26.4, 15.4, 29.6, .6), GUN, 3, round=1)
            c.add(box(16.6, 26.4, 21.4, 29.6, .6), GUN, 3, round=1)
        else:
            c.rect(11, 21, 10, 4, GUN[2])
            c.rows(12, 22, ["aaa.aaa.", "a.a.a.a.", ], {"a": WHITE[4]})
        c.rect(10, 25, 12, 1, STEEL[4])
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
            c.rect(15, 4, 2, 2, YELLOW[4])
        c.rect(10, 7, 12, 1, RED[4])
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
        if h == "s":
            c.rect(15, 5, 2, 2, WHITE[5])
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
        c.rect(13, 23, 3, 1, TEAL[4]).dot(RED[4], (18, 23)).dot(YELLOW[4], (18, 25)).rect(13, 25, 3, 1, STEEL[4])
    elif h == "n":
        c.add(box(10.6, 19, 21.4, 30, 1.6), STEEL, 4, round=1.4)
        c.rect(12, 22, 8, 1, STEEL[2]).rect(12, 25, 8, 1, STEEL[2])
    if h == "e":
        _hands(c, h, GUN, 4, 2.3)
    _arm(c, h, WHITE, 5, 2.7)
    for x in ((13, 6),) if h == "e" else ((6, 5), (21, 5)):
        c.rect(x[0], 23, x[1], 1, ORANGE[3])
    return c.outline()


def backpack(h):
    c = _new()
    if h == "s":
        # Only its straps, and its edges past the shoulders.
        for x in (11, 19):
            c.rect(x, 17, 2, 10, OLIVE[3]).rect(x, 17, 1, 10, OLIVE[4]).rect(x, 27, 2, 1, OLIVE[0])
            c.rect(x, 22, 2, 1, YELLOW[4])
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
    return c.outline()


def flashlight(h):
    c = _new()
    x = {"s": 21, "n": 11, "e": 13}[h]
    c.add(line(x, 30, x, 35, 1.2), GUN, 4, round=1)
    c.add(box(x - 1.8, 28.4, x + 1.8, 31, .6), YELLOW, 4, round=1)
    return c.outline()


def id_card(h, band=TEAL):
    c = _new()
    if h == "s":
        c.rect(18, 20, 4, 4, INK).rect(18, 20, 3, 3, WHITE[5]).rect(18, 20, 3, 1, band[3])
    elif h == "e":
        c.rect(19, 20, 2, 4, INK).rect(19, 20, 1, 3, WHITE[5]).dot(band[3], (19, 20))
    else:
        c.dot(WHITE[5], (22, 20))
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
    return c.outline()


def tie(h):
    c = _new()
    if h == "s":
        c.rect(15, 17, 2, 1, RED[4]).rect(15, 18, 2, 8, RED[3]).rect(14, 23, 4, 3, RED[3]).rect(15, 26, 2, 1, RED[2])
        c.dot(YELLOW[4], (15, 20), (16, 19), (14, 24), (15, 23), (16, 25), (17, 24))
        for y in range(17, 27):
            w = 1 if 23 <= y < 26 else 0
            c.dot(RED[0], (14 - w, y), (17 + w, y))
    elif h == "n":
        c.rect(12, 17, 8, 1, RED[3])
    else:
        c.rect(20, 18, 1, 8, RED[3]).rect(18, 17, 2, 1, RED[4])
    return c


def handcuffs(h):
    c = _new()
    if h == "e":
        c.rect(14, 28, 4, 2, STEEL[5]).rect(14, 29, 4, 1, STEEL[3])
    else:
        for x in (6, 22):
            c.rect(x, 28, 4, 1, STEEL[5]).rect(x, 29, 4, 1, STEEL[3])
        if h == "s":
            for x in range(10, 22, 2):
                c.rect(x, 29 + (12 < x < 19), 1, 1, STEEL[5]).rect(x + 1, 29 + (12 < x < 19), 1, 1, STEEL[2])
    return c.outline()


def leg_cuffs(h):
    c = _new()
    if h == "e":
        c.rect(12, 41, 6, 1, STEEL[5]).rect(12, 42, 6, 1, STEEL[3])
    else:
        for x in (10, 17):
            c.rect(x, 41, 5, 1, STEEL[5]).rect(x, 42, 5, 1, STEEL[3])
        c.rect(15, 43, 2, 1, STEEL[4])
    return c.outline()


ALL = [grey_jumpsuit, engineering_jumpsuit, cargo_jumpsuit, medical_jumpsuit, work_boots, insulated_gloves, armour_vest,
       security_helmet, hard_hat, eva_helmet, eva_suit, backpack, oxygen_tank, toolbelt, flashlight,
       id_card, id_card_engineer, id_card_cargo, id_card_assistant, id_card_medic, headset, meson_goggles, gas_mask,
       tie, handcuffs, leg_cuffs]
