"""Guns, side on with the muzzle to the right, and what they fire."""
from kit import *


def pistol(c):
    c.add(poly((9, 14), (15, 14), (13, 27), (6.6, 26)), GUN, 2, round=1.6)
    c.add(cut(circle(16.5, 17, 3), circle(16.5, 17, 1.7)), GUN, 3, round=1)
    c.add(box(5, 8, 27, 15, 1), GUN, 4, round=1.5)
    c.rect(6, 12, 20, 1, GUN[2])
    for x in (7, 9, 11):
        c.rect(x, 9, 1, 3, GUN[1])
    c.rect(17, 10, 4, 1, GUN[1])
    c.dot(RED[4], (25, 7), (25, 8))
    for y in (18, 20, 22):
        c.rect(9, y, 3, 1, GUN[1])


def taser(c):
    c.add(poly((8, 14), (15, 14), (13.4, 27), (6, 26)), GUN, 3, round=1.6)
    c.add(cut(circle(16.8, 17, 3), circle(16.8, 17, 1.7)), GUN, 3, round=1)
    c.add(box(5, 7, 22, 15.4, 2), YELLOW, 3, round=1.8)
    c.add(box(21, 7.6, 27, 14.6, 1), GUN, 4, round=1.4)
    c.rect(7, 12, 13, 1, YELLOW[1])
    c.rect(26, 9, 2, 1, BLUE[5]).rect(26, 12, 2, 1, BLUE[5])
    c.flat(poly((14, 8), (10.4, 10.6), (12.6, 10.6), (11.6, 12.4), (15.6, 9.8), (13.4, 9.8)), GUN[0])
    c.rect(8, 19, 3, 1, GUN[1]).rect(8, 21, 3, 1, GUN[1])
    c.dot(GREEN[5], (18, 9))


def dart_gun(c):
    c.add(poly((8, 14), (15, 14), (13.4, 27), (6, 26)), BLUE, 3, round=1.6)
    c.add(cut(circle(16.8, 17, 3), circle(16.8, 17, 1.7)), BLUE, 3, round=1)
    c.add(box(5, 7, 23, 15.4, 2.4), ORANGE, 3, round=2)
    c.add(box(22, 8, 27.4, 14, 1), BLUE, 3, round=1.4)
    c.add(box(9, 4.6, 14, 8, 1), BLUE, 4, round=1)
    c.flat(circle(13, 11.4, 1.9), YELLOW[4])
    c.rect(17, 10, 4, 1, ORANGE[1]).rect(17, 12, 4, 1, ORANGE[1])


def pistol_magazine(c):
    c.add(line(14, 6, 19, 5.4, 1.5), YELLOW, 4, round=1.4)
    c.add(poly((11, 7), (21, 7), (22.4, 26), (11.4, 27)), GUN, 3, round=1.8)
    c.add(poly((10, 25), (23.4, 24), (23.8, 27), (10.4, 28)), GUN, 4, round=1)
    for y in (11, 14, 17, 20):
        c.flat(circle(16.5, y + .5, 1), YELLOW[3])


def weapon_cell(c):
    c.add(box(10, 5, 22, 28, 2), GUN, 3, round=2.6)
    c.add(box(12.6, 3.6, 19.4, 6.4, 1), YELLOW, 3, round=1)
    c.add(box(13, 9.6, 19, 22, 1), GUN, 0, round=0)
    for y, on in ((19, 1), (16, 1), (13, 1), (10, 1)):
        c.rect(14, y, 4, 2, TEAL[4 if y > 10 else 3])
    c.rect(10, 24, 12, 1, YELLOW[3])


def _round(c, x, y, h=11):
    c.add(line(x, y + 3, x, y + 2, 2.3), ORANGE, 2, round=2.2, sep=True)
    c.add(poly((x - 2.4, y + 4.4), (x - 1.4, y), (x + 1.4, y), (x + 2.4, y + 4.4)), ORANGE, 3, round=2)
    c.add(box(x - 2.8, y + 4, x + 2.8, y + h, .6), YELLOW, 3, round=2.4)
    c.rect(int(x - 2.5), y + h - 2, 5, 1, YELLOW[1])


def pistol_round(c):
    for x, y in ((9.5, 9), (22.5, 9), (16.5, 14)):
        _round(c, x, y)


def foam_dart(c):
    for d in (0, 7):
        c.add(line(8 + d, 19 + d * .9, 17.6 + d, 9.4 + d * .9, 2.1), BLUE, 3, round=2)
        c.add(line(18.4 + d, 8.6 + d * .9, 20.4 + d, 6.6 + d * .9, 2.4), ORANGE, 4, round=2)


def ammo_box(c):
    c.add(poly((8, 8), (24, 8), (27, 14), (5, 14)), OLIVE, 1, round=1)
    for x in (10, 13.4, 16.8, 20.2):
        c.add(line(x + 1, 9, x + .8, 13.4, 1.3), YELLOW, 4, round=1.2)
    c.add(box(5, 13.4, 27, 27, 1), OLIVE, 3, round=1.6)
    c.rect(7, 16, 18, 1, OLIVE[1])
    c.add(box(9.6, 18.6, 22.4, 24, .4), YELLOW, 3, round=0)
    for x in range(10, 22, 4):
        c.flat(poly((x + 2, 19), (x + 4, 19), (x + 2, 23.8), (x, 23.8)), GUN[1])


def casing(c):
    for a, b, x2, y2 in ((9, 20, 14.6, 15.4), (17, 24, 24, 21.6), (19, 14, 23, 9.4)):
        c.add(line(a, b, x2, y2, 2.1), YELLOW, 3, round=2)
        c.flat(circle(x2 + .3, y2 - .2, 1.2), BROWN[0])
