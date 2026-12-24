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


def rifle(c):
    c.add(poly((2, 13), (10, 13), (11, 17), (3, 20.4)), OLIVE, 2, round=1.6)
    c.add(poly((11.4, 16), (15, 16), (13.8, 23), (10, 22.6)), OLIVE, 2, round=1.4)
    c.add(poly((16.6, 16), (20.6, 16), (22.4, 24), (18.6, 25)), GUN, 3, round=1.4)
    c.add(box(9, 11, 22, 17, 1), GUN, 4, round=1.6)
    c.add(box(20.4, 11.6, 27, 16, .8), OLIVE, 3, round=1.4)
    c.add(box(26.4, 12.6, 31, 14.6, .4), GUN, 3, round=1)
    c.add(box(11, 7.6, 18, 10.4, 1), GUN, 3, round=1.2)
    c.rect(13, 10, 3, 1, GUN[1]).dot(BLUE[5], (17, 8), (17, 9))
    c.rect(12, 13, 6, 1, GUN[2]).rect(22, 14, 4, 1, OLIVE[1])


def laser_rifle(c):
    c.add(poly((2, 12.6), (10, 12), (10, 17), (3, 20)), WHITE, 2, round=1.6)
    c.add(poly((11, 16), (15, 16), (13.6, 23.4), (9.6, 23)), GUN, 3, round=1.4)
    c.add(box(9, 9.6, 22, 17, 2), WHITE, 3, round=1.8)
    c.add(box(16, 16, 21, 21.6, 1), GUN, 3, round=1.4)
    c.add(box(21, 10.6, 27.6, 15.4, 1), GUN, 3, round=1.4)
    c.add(box(27, 11.6, 31, 14.4, .8), STEEL, 4, round=1)
    for x in (22, 24, 26):
        c.rect(x, 11, 1, 4, RED[4])
    c.rect(11, 12, 8, 2, GUN[1]).rect(12, 12, 6, 1, RED[4])
    c.rect(17, 18, 3, 1, YELLOW[4]).dot(RED[5], (30, 12), (30, 13))


def shotgun(c):
    c.add(poly((2, 14.6), (9, 12.6), (12, 13), (12, 17), (9.6, 18), (3, 21.6)), BROWN, 3, round=1.8)
    c.add(cut(circle(13.4, 18, 2.8), circle(13.4, 18, 1.6)), GUN, 3, round=1)
    c.add(box(10, 11, 18, 17, 1), GUN, 3, round=1.6)
    c.add(box(17, 11, 31, 13.6, .6), GUN, 4, round=1.2)
    c.add(box(17, 14, 28, 16.2, .6), GUN, 3, round=1)
    c.add(box(19, 13.4, 26, 17.8, 1), BROWN, 3, round=1.6)
    for x in (20, 22, 24):
        c.rect(x, 15, 1, 2, BROWN[1])
    c.rect(12, 13, 4, 2, GUN[1]).dot(YELLOW[4], (30, 10))


def submachine_gun(c):
    c.add(path(((8, 11), (3, 11), (3, 17)), 1), GUN, 3, round=1)
    c.add(poly((9, 15), (13.4, 15), (12, 23), (8, 22.6)), GUN, 2, round=1.4)
    c.add(poly((15.4, 15), (19.4, 15), (19.4, 28), (15.4, 28)), GUN, 3, round=1.4)
    c.add(box(7, 8.6, 23, 16, 1.2), GUN, 4, round=1.8)
    c.add(box(22.4, 10.4, 28, 13.6, .6), GUN, 3, round=1.2)
    c.add(poly((20, 15), (22.6, 15), (22, 20.6), (19.8, 20)), GUN, 2, round=1)
    c.rect(9, 11, 8, 1, GUN[1]).rect(9, 13, 5, 1, GUN[2])
    c.dot(RED[4], (19, 11)).dot(GUN[6], (26, 9), (26, 8))
    c.rect(16, 20, 3, 1, GUN[1]).rect(16, 23, 3, 1, GUN[1])


def antique_laser(c):
    c.add(poly((6, 14), (13, 14), (11.6, 20), (12.4, 27), (5, 26.4)), BROWN, 3, round=1.8)
    c.add(cut(circle(15.4, 17.4, 3), circle(15.4, 17.4, 1.8)), YELLOW, 3, round=1)
    c.add(box(5, 8, 18, 15, 2), YELLOW, 3, round=1.8)
    c.add(poly((17, 9), (26, 10.4), (26, 13.4), (17, 14.4)), STEEL, 4, round=1.6)
    c.add(ring(20, 11.8, 2.6, 1.4), YELLOW, 4, round=.8)
    c.add(circle(27.4, 11.8, 1.9), YELLOW, 4, round=1.4)
    c.add(ellipse(11, 11.4, 3.6, 2), GUN, 1, round=0)
    c.rect(9, 11, 4, 1, RED[4]).dot(RED[6], (9, 10)).dot(RED[5], (28, 11), (28, 12))
    c.rect(8, 21, 3, 1, YELLOW[4]).rect(8, 23, 3, 1, BROWN[1])


def plasma_cutter(c):
    c.add(poly((5, 14), (11.4, 14), (10, 25), (3.6, 24)), GUN, 3, round=1.6)
    c.add(box(4, 7, 19, 16, 1.6), ORANGE, 3, round=1.8)
    c.add(poly((18, 8), (25, 6), (25, 17), (18, 15)), GUN, 4, round=1.4)
    c.add(box(24, 5, 27, 8, .5), STEEL, 4, round=1)
    c.add(box(24, 15, 27, 18, .5), STEEL, 4, round=1)
    c.add(box(6, 4.4, 14, 8, 1), GUN, 3, round=1.2)
    c.rect(24, 8, 2, 7, TEAL[4]).rect(25, 9, 2, 5, TEAL[5])
    c.rect(6, 12, 11, 2, GUN[1])
    for x in (7, 11, 15):
        c.rect(x, 12, 2, 2, YELLOW[4])
    c.rect(8, 6, 4, 1, TEAL[4])


def rifle_magazine(c):
    c.add(line(14, 6, 21, 5, 1.5), YELLOW, 4, round=1.4)
    c.add(poly((10, 7), (22, 6.4), (23, 15), (26, 25), (14, 28), (11, 17)), GUN, 3, round=1.8)
    c.add(poly((13, 26), (26, 23), (27, 26), (14, 29)), OLIVE, 3, round=1)
    for y, x in ((11, 16.6), (15, 17.4), (19, 18.6)):
        c.flat(circle(x, y, 1.1), YELLOW[3])


def smg_magazine(c):
    c.add(line(14, 5, 18, 4.4, 1.4), YELLOW, 4, round=1.4)
    c.add(box(12, 5.6, 20, 27, 1), GUN, 4, round=1.8)
    c.add(box(11, 25.6, 21, 28.4, .6), GUN, 3, round=1)
    for y in (9, 12, 15, 18, 21):
        c.flat(circle(16, y + .5, 1), YELLOW[3])


def rifle_round(c):
    for x, y in ((9.5, 6), (22.5, 6), (16, 10)):
        c.add(poly((x - 1.6, y + 6), (x, y), (x, y), (x + 1.6, y + 6)), ORANGE, 3, round=1.6)
        c.add(box(x - 2.4, y + 7, x + 2.4, y + 17, .6), YELLOW, 3, round=2.2)
        c.add(poly((x - 1.7, y + 5), (x + 1.7, y + 5), (x + 2.4, y + 8), (x - 2.4, y + 8)), YELLOW, 4, round=1.4)
        c.rect(int(x - 2), y + 15, 5, 1, YELLOW[1])


def shotgun_shell(c):
    for x, y in ((9.5, 7), (22.5, 7), (16, 12)):
        c.add(box(x - 3, y, x + 3, y + 10, 1), RED, 3, round=2.4)
        c.add(box(x - 3.2, y + 9, x + 3.2, y + 13, .5), YELLOW, 3, round=2)
        c.rect(int(x - 1.6), y + 1, 4, 1, RED[1])
