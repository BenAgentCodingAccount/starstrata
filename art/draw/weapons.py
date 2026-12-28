"""Guns, side on with the muzzle to the right, and what they fire."""
from kit import *


def pistol(c):
    c.add(poly((9, 14), (15, 14), (13, 27), (6.6, 26)), GUN, 2, round=1.6)
    c.add(cut(circle(16.5, 17, 3), circle(16.5, 17, 1.7)), GUN, 3, round=1)
    c.add(box(5, 8, 27, 15, 1), GUN, 4, round=1.5)
    c.rect(6, 12, 20, 1, GUN[2])
    ribs(c, 6.5, 9, 0, 6, GUN, 4, 1, 3)
    c.rect(17, 10, 4, 1, GUN[1])
    c.rect(24.5, 7, 1, 1.5, RED[4]).rect(6, 7.5, 1.5, .5, GUN[2])
    threads(c, 11.4, 17, 9.6, 25, 2.2, 7, GUN[4])
    c.rect(17, 10, 4, .5, GUN[0]).rect(22, 9.5, 3.5, .5, GUN[6]).rect(26, 9.5, .5, 2, INK)
    text(c, 14, 13, GUN[5], 6)
    screws(c, GUN, (11.5, 15.5), (8.5, 24))
    c.flat(line(16.4, 15.4, 16.8, 18, .35), GUN[5])


def taser(c):
    c.add(poly((8, 14), (15, 14), (13.4, 27), (6, 26)), GUN, 3, round=1.6)
    c.add(cut(circle(16.8, 17, 3), circle(16.8, 17, 1.7)), GUN, 3, round=1)
    c.add(box(5, 7, 22, 15.4, 2), YELLOW, 3, round=1.8)
    c.add(box(21, 7.6, 27, 14.6, 1), GUN, 4, round=1.4)
    c.rect(6.5, 12.5, 14, .5, YELLOW[1]).rect(6.5, 13, 14, .5, YELLOW[5])
    c.rect(26.5, 9, 1.5, 1, BLUE[5]).rect(26.5, 12, 1.5, 1, BLUE[5])
    c.flat(poly((14, 8), (10.4, 10.6), (12.6, 10.6), (11.6, 12.4), (15.6, 9.8), (13.4, 9.8)), GUN[0])
    threads(c, 11.2, 18, 9.8, 25, 2.2, 6, GUN[1])
    lamp(c, 18.4, 9.6, GREEN, .8)
    ribs(c, 22.5, 8.5, 0, 3, GUN, 4, 1, 5)
    c.flat(line(16.6, 15.6, 17, 18, .35), GUN[5])


def dart_gun(c):
    c.add(poly((8, 14), (15, 14), (13.4, 27), (6, 26)), BLUE, 3, round=1.6)
    c.add(cut(circle(16.8, 17, 3), circle(16.8, 17, 1.7)), BLUE, 3, round=1)
    c.add(box(5, 7, 23, 15.4, 2.4), ORANGE, 3, round=2)
    c.add(box(22, 8, 27.4, 14, 1), BLUE, 3, round=1.4)
    c.add(box(9, 4.6, 14, 8, 1), BLUE, 4, round=1)
    c.flat(circle(13, 11.4, 1.9), YELLOW[4])
    ribs(c, 16.5, 9.5, 5, 4, ORANGE, 3, 1)
    threads(c, 11.2, 18, 9.8, 25, 2.2, 6, BLUE[1])
    c.flat(poly((13, 9.8), (13.5, 11), (14.7, 11), (13.8, 11.9), (14.1, 13), (13, 12.3), (11.9, 13), (12.2, 11.9), (11.3, 11), (12.5, 11)), ORANGE[1])
    c.rect(6, 8, 14, .5, ORANGE[5]).rect(26.5, 9.5, .5, 3, INK).rect(10, 5.5, 3, .5, BLUE[6])
    screws(c, ORANGE, (6.5, 13), (20.5, 13.5), base=3)


def pistol_magazine(c):
    c.add(line(14, 6, 19, 5.4, 1.5), YELLOW, 4, round=1.4)
    c.add(poly((11, 7), (21, 7), (22.4, 26), (11.4, 27)), GUN, 3, round=1.8)
    c.add(poly((10, 25), (23.4, 24), (23.8, 27), (10.4, 28)), GUN, 4, round=1)
    for y in (11, 14, 17, 20):
        c.flat(circle(16.5, y + .5, 1), YELLOW[3])
    c.flat(line(12.2, 8, 12.8, 24.6, .3), GUN[5], only=True)
    c.flat(line(14, 5.4, 17, 5.2, .4), YELLOW[6], only=True)
    for y in (11, 14, 17, 20):
        c.flat(ring(16.5, y + .5, 1.2, .4), GUN[1]).pin(YELLOW[6], (16, y))
        c.rect(19, y + .5, 1, .5, GUN[6])
    text(c, 13, 25.6, GUN[6], 5)


def weapon_cell(c):
    c.add(box(10, 5, 22, 28, 2), GUN, 3, round=2.6)
    c.add(box(12.6, 3.6, 19.4, 6.4, 1), YELLOW, 3, round=1)
    c.add(box(13, 9.6, 19, 22, 1), GUN, 0, round=0)
    for y in (19, 16, 13, 10):
        c.rect(13.5, y, 5, 2, TEAL[4 if y > 10 else 3]).rect(13.5, y, 5, .5, TEAL[6 if y > 10 else 4])
    c.rect(10, 24, 12, 1, YELLOW[3])
    c.rect(10.5, 23.5, 11, .5, YELLOW[5]).rect(10.5, 25, 11, .5, YELLOW[1])
    text(c, 12, 26, GUN[5], 7)
    screws(c, GUN, (10.8, 7), (20.4, 7), (10.8, 21.5), (20.4, 21.5))
    c.rect(14, 4.5, 4, .5, YELLOW[6])


def _round(c, x, y, h=11):
    c.add(line(x, y + 3, x, y + 2, 2.3), ORANGE, 2, round=2.2, sep=True)
    c.add(poly((x - 2.4, y + 4.4), (x - 1.4, y), (x + 1.4, y), (x + 2.4, y + 4.4)), ORANGE, 3, round=2)
    c.add(box(x - 2.8, y + 4, x + 2.8, y + h, .6), YELLOW, 3, round=2.4)
    c.rect(x - 2.5, y + h - 2, 5, .5, YELLOW[1]).rect(x - 2.5, y + h - 1.5, 5, .5, YELLOW[5])
    c.rect(x - 1.5, y + 5, .5, h - 7.5, YELLOW[6]).rect(x - 2.5, y + 5, 5, .5, YELLOW[2]).pin(ORANGE[6], (x - 1, y + 1.5))


def pistol_round(c):
    for x, y in ((9.5, 9), (22.5, 9), (16.5, 14)):
        _round(c, x, y)


def foam_dart(c):
    for d in (0, 7):
        c.add(line(8 + d, 19 + d * .9, 17.6 + d, 9.4 + d * .9, 2.1), BLUE, 3, round=2)
        c.add(line(18.4 + d, 8.6 + d * .9, 20.4 + d, 6.6 + d * .9, 2.4), ORANGE, 4, round=2)
    for d in (0, 7):
        c.flat(line(7.4 + d, 17.4 + d * .9, 16 + d, 9 + d * .9, .3), BLUE[6], only=True)
        threads(c, 17.2 + d, 9.8 + d * .9, 16 + d, 11 + d * .9, 2, 2, BLUE[1])
        c.flat(circle(20 + d, 6.4 + d * .9, .5), ORANGE[6])


def ammo_box(c):
    c.add(poly((8, 8), (24, 8), (27, 14), (5, 14)), OLIVE, 1, round=1)
    for x in (10, 13.4, 16.8, 20.2):
        c.add(line(x + 1, 9, x + .8, 13.4, 1.3), YELLOW, 4, round=1.2)
    c.add(box(5, 13.4, 27, 27, 1), OLIVE, 3, round=1.6)
    c.rect(6, 15.5, 20, .5, OLIVE[1]).rect(6, 16, 20, .5, OLIVE[4])
    c.add(box(9.6, 18.6, 22.4, 24, .4), YELLOW, 3, round=0)
    for x in range(10, 22, 3):
        c.flat(poly((x + 1.6, 19), (x + 3, 19), (x + 1.4, 23.6), (x, 23.6)), GUN[1])
    for x in (10, 13.4, 16.8, 20.2):
        c.flat(circle(x + .8, 8.6, .5), ORANGE[3]).rect(x + .5, 11.5, 1, .5, YELLOW[1])
    c.add(box(14, 12.6, 18, 16.6, .4), STEEL, 4, round=.6).rect(15, 14.5, 2, .5, STEEL[1])
    screws(c, OLIVE, (6, 17.5), (25, 17.5), (6, 25), (25, 25), base=3)
    text(c, 9.5, 25, OLIVE[5], 8)


def casing(c):
    for a, b, x2, y2 in ((9, 20, 14.6, 15.4), (17, 24, 24, 21.6), (19, 14, 23, 9.4)):
        c.add(line(a, b, x2, y2, 2.1), YELLOW, 3, round=2)
        c.flat(circle(x2 + .3, y2 - .2, 1.2), BROWN[0])
    for a, b, x2, y2 in ((9, 20, 14.6, 15.4), (17, 24, 24, 21.6), (19, 14, 23, 9.4)):
        threads(c, a, b, a + (x2 - a) * .14, b + (y2 - b) * .14, 2, 2, YELLOW[1])
        c.flat(line(a, b - 1.2, a + (x2 - a) * .7, b - 1.2 + (y2 - b) * .7, .3), YELLOW[6], only=True)


def rifle(c):
    c.add(poly((2, 13), (10, 13), (11, 17), (3, 20.4)), OLIVE, 2, round=1.6)
    c.add(poly((11.4, 16), (15, 16), (13.8, 23), (10, 22.6)), OLIVE, 2, round=1.4)
    c.add(poly((16.6, 16), (20.6, 16), (22.4, 24), (18.6, 25)), GUN, 3, round=1.4)
    c.add(box(9, 11, 22, 17, 1), GUN, 4, round=1.6)
    c.add(box(20.4, 11.6, 27, 16, .8), OLIVE, 3, round=1.4)
    c.add(box(26.4, 12.6, 31, 14.6, .4), GUN, 3, round=1)
    c.add(box(11, 7.6, 18, 10.4, 1), GUN, 3, round=1.2)
    c.rect(12.5, 10, 1, 1.5, GUN[1]).rect(16, 10, 1, 1.5, GUN[1]).rect(17.5, 8, .5, 2, BLUE[5]).rect(11.5, 8.5, 5, .5, GUN[5])
    c.rect(12, 12.5, 6, 1.5, GUN[1]).rect(12, 12.5, 6, .5, GUN[0]).rect(16, 13, 1.5, .5, YELLOW[4])
    ribs(c, 21.5, 12.5, 0, 5, OLIVE, 3, 1, 2)
    threads(c, 13.4, 17, 12, 22, 1.6, 5, OLIVE[4])
    threads(c, 18.8, 18, 20.4, 23.6, 1.8, 4, GUN[1])
    c.flat(line(4, 14, 9.6, 14, .3), OLIVE[4], only=True).flat(line(3.4, 18, 8, 16.4, .3), OLIVE[1], only=True)
    c.rect(30, 12, .5, 3, GUN[1]).rect(28, 13, .5, 1, INK).rect(29, 13, .5, 1, INK)
    screws(c, GUN, (10, 15), (20, 15))


def laser_rifle(c):
    c.add(poly((2, 12.6), (10, 12), (10, 17), (3, 20)), WHITE, 2, round=1.6)
    c.add(poly((11, 16), (15, 16), (13.6, 23.4), (9.6, 23)), GUN, 3, round=1.4)
    c.add(box(9, 9.6, 22, 17, 2), WHITE, 3, round=1.8)
    c.add(box(16, 16, 21, 21.6, 1), GUN, 3, round=1.4)
    c.add(box(21, 10.6, 27.6, 15.4, 1), GUN, 3, round=1.4)
    c.add(box(27, 11.6, 31, 14.4, .8), STEEL, 4, round=1)
    for x in (22, 24, 26):
        c.rect(x, 10.5, 1, 5, RED[4]).rect(x, 11.5, .5, 2, RED[6])
    c.rect(10.5, 11.5, 9, 2.5, GUN[1]).rect(11, 12, 7, 1, RED[4]).rect(11, 12, 7, .5, RED[5])
    c.rect(17, 17.5, 3, .5, YELLOW[4]).rect(17, 19, 3, .5, YELLOW[4]).rect(17, 20.5, 2, .5, YELLOW[2]).rect(30, 12, 1, 2, RED[5])
    c.rect(10, 15, 11, .5, WHITE[1]).rect(10, 15.5, 11, .5, WHITE[5])
    threads(c, 13, 17, 11.6, 22, 1.6, 5, GUN[1])
    c.flat(line(3.6, 14, 9, 13.4, .3), WHITE[5], only=True).flat(poly((5, 15.4), (8.4, 14.8), (8.4, 16.2), (5.4, 17.4)), WHITE[1])
    screws(c, WHITE, (9.8, 10.4), (20.4, 14))


def shotgun(c):
    c.add(poly((2, 14.6), (9, 12.6), (12, 13), (12, 17), (9.6, 18), (3, 21.6)), BROWN, 3, round=1.8)
    c.add(cut(circle(13.4, 18, 2.8), circle(13.4, 18, 1.6)), GUN, 3, round=1)
    c.add(box(10, 11, 18, 17, 1), GUN, 3, round=1.6)
    c.add(box(17, 11, 31, 13.6, .6), GUN, 4, round=1.2)
    c.add(box(17, 14, 28, 16.2, .6), GUN, 3, round=1)
    c.add(box(19, 13.4, 26, 17.8, 1), BROWN, 3, round=1.6)
    ribs(c, 19.5, 14, 0, 6, BROWN, 3, 1, 3.5)
    c.rect(11.5, 12.5, 5, 2, GUN[1]).rect(12, 13, 4, 1, RED[3]).rect(12, 13, 1, 1, YELLOW[4]).rect(29.5, 10, 1, 1, YELLOW[4])
    for p in (((3.4, 16.4), (7, 14.6), (11, 14.4)), ((3.6, 18.6), (7, 16.8), (10.6, 16)), ((4, 20.4), (6.6, 19), (8.6, 18))):
        c.flat(curve(*p, .28), BROWN[1], only=True)
    c.flat(poly((2, 14.6), (3, 14.2), (4, 21.2), (3, 21.6)), GUN[2], only=True)
    c.rect(18, 11.5, 12, .5, GUN[6]).rect(30, 11.5, .5, 1.5, INK)
    c.flat(line(13.4, 16.6, 13.6, 18.8, .35), GUN[5])


def submachine_gun(c):
    c.add(path(((8, 11), (3, 11), (3, 17)), 1), GUN, 3, round=1)
    c.add(poly((9, 15), (13.4, 15), (12, 23), (8, 22.6)), GUN, 2, round=1.4)
    c.add(poly((15.4, 15), (19.4, 15), (19.4, 28), (15.4, 28)), GUN, 3, round=1.4)
    c.add(box(7, 8.6, 23, 16, 1.2), GUN, 4, round=1.8)
    c.add(box(22.4, 10.4, 28, 13.6, .6), GUN, 3, round=1.2)
    c.add(poly((20, 15), (22.6, 15), (22, 20.6), (19.8, 20)), GUN, 2, round=1)
    ribs(c, 9, 10.5, 0, 7, GUN, 4, 1, 2)
    c.pin(RED[4], (19, 11), (19.5, 11)).rect(25.5, 8, 1, 2.5, GUN[5]).rect(8, 8, 1.5, 1, GUN[5])
    ribs(c, 16, 18, 3, 9, GUN, 3, 1)
    c.rect(17.5, 10.5, 4, 1.5, GUN[1]).rect(8, 13.5, 14, .5, GUN[1]).rect(8, 14, 14, .5, GUN[5])
    threads(c, 11.4, 16.4, 10, 22, 1.8, 5, GUN[4])
    ribs(c, 23.5, 11, 0, 4, GUN, 3, 1, 2)
    screws(c, GUN, (8, 14.6), (21, 14.6))


def antique_laser(c):
    c.add(poly((6, 14), (13, 14), (11.6, 20), (12.4, 27), (5, 26.4)), BROWN, 3, round=1.8)
    c.add(cut(circle(15.4, 17.4, 3), circle(15.4, 17.4, 1.8)), YELLOW, 3, round=1)
    c.add(box(5, 8, 18, 15, 2), YELLOW, 3, round=1.8)
    c.add(poly((17, 9), (26, 10.4), (26, 13.4), (17, 14.4)), STEEL, 4, round=1.6)
    c.add(ring(20, 11.8, 2.6, 1.4), YELLOW, 4, round=.8)
    c.add(circle(27.4, 11.8, 1.9), YELLOW, 4, round=1.4)
    c.add(ellipse(11, 11.4, 3.6, 2), GUN, 1, round=0)
    c.rect(9, 11, 4.5, 1, RED[4]).rect(9, 10.5, 2, .5, RED[6]).rect(28, 11, .5, 1.5, RED[5])
    for y in (18.5, 25):
        c.rect(7, y, 4, .5, YELLOW[4])
    for p in (((8, 16), (9, 20), (8, 24)), ((10, 16), (10.4, 20), (10, 24))):
        c.flat(curve(*p, .28), BROWN[1], only=True)
    c.flat(curve((6, 13.6), (11, 14.6), (16.6, 13.4), .3), YELLOW[1], only=True).flat(curve((7, 9), (11, 8.4), (16, 9), .3), YELLOW[6], only=True)
    threads(c, 22.8, 12, 25, 12, 1.6, 3, STEEL[1])
    c.flat(circle(16.6, 9.8, .5), YELLOW[1])


def plasma_cutter(c):
    c.add(poly((5, 14), (11.4, 14), (10, 25), (3.6, 24)), GUN, 3, round=1.6)
    c.add(box(4, 7, 19, 16, 1.6), ORANGE, 3, round=1.8)
    c.add(poly((18, 8), (25, 6), (25, 17), (18, 15)), GUN, 4, round=1.4)
    c.add(box(24, 5, 27, 8, .5), STEEL, 4, round=1)
    c.add(box(24, 15, 27, 18, .5), STEEL, 4, round=1)
    c.add(box(6, 4.4, 14, 8, 1), GUN, 3, round=1.2)
    c.rect(24, 8, 1.5, 7, TEAL[4]).rect(25, 8.5, 1, 6, TEAL[5]).rect(25.5, 9.5, 1.5, 4, TEAL[6])
    c.rect(5, 12, 13, 2, GUN[1])
    for x in range(5, 17, 2):
        c.flat(poly((x + 1, 12), (x + 2, 12), (x + 1, 14), (x, 14)), YELLOW[4])
    c.rect(7.5, 5.5, 5, 1, TEAL[4]).rect(7.5, 5.5, 2, .5, TEAL[6])
    threads(c, 8.4, 17, 7, 24, 2.2, 6, GUN[1])
    ribs(c, 19.5, 8.5, 0, 4, GUN, 4, 1, 5.5)
    screws(c, ORANGE, (5, 8), (17, 8), (5, 14.5), (17, 14.5), base=3)
    text(c, 8, 9.5, ORANGE[1], 8)


def breaching_charge(c):
    c.add(box(4, 8, 28, 25, 2), GUN, 2, round=1.8)
    for y in (10, 18):
        c.add(box(6, y, 26, y + 5.5, 1.4), ORANGE, 3, round=1.6)
        c.flat(line(7.5, y + 1, 24, y + 1, .4), ORANGE[5], only=True)
    c.add(box(12, 6, 20, 27, 1.2), GUN, 4, round=1.6)
    c.rect(13.5, 8.5, 5, 4, GUN[1]).rect(14, 9, 4, 3, RED[3]).rect(14, 9, 2, 1, RED[5])
    for y in (15, 17, 19):
        c.rect(14, y, 4, 1, GUN[1]).rect(14, y, 4, .5, STEEL[5])
    c.add(circle(16, 23.6, 1.6), RED, 4, round=1.2)
    c.flat(path([(8, 8.5), (9, 5), (13, 5), (14, 7)], .5), YELLOW[4])
    c.flat(path([(24, 8.5), (23, 5), (19, 5), (18, 7)], .5), TEAL[4])
    screws(c, GUN, (5.5, 9.5), (26.5, 9.5), (5.5, 23.5), (26.5, 23.5), base=4)


def rifle_magazine(c):
    c.add(line(14, 6, 21, 5, 1.5), YELLOW, 4, round=1.4)
    c.add(poly((10, 7), (22, 6.4), (23, 15), (26, 25), (14, 28), (11, 17)), GUN, 3, round=1.8)
    c.add(poly((13, 26), (26, 23), (27, 26), (14, 29)), OLIVE, 3, round=1)
    for y, x in ((11, 16.6), (15, 17.4), (19, 18.6)):
        c.flat(circle(x, y, 1.1), YELLOW[3])
    for y, x in ((11, 16.6), (15, 17.4), (19, 18.6)):
        c.flat(ring(x, y, 1.3, .4), GUN[1]).pin(YELLOW[6], (x - .5, y - .5))
    c.flat(path([(11, 8), (12, 17), (15, 26)], .3), GUN[5], only=True)
    c.flat(line(14.4, 5.4, 19, 4.8, .4), YELLOW[6], only=True)
    c.flat(path([(20.4, 8), (21, 15), (24, 24)], .3), GUN[1], only=True)


def smg_magazine(c):
    c.add(line(14, 5, 18, 4.4, 1.4), YELLOW, 4, round=1.4)
    c.add(box(12, 5.6, 20, 27, 1), GUN, 4, round=1.8)
    c.add(box(11, 25.6, 21, 28.4, .6), GUN, 3, round=1)
    for y in (9, 12, 15, 18, 21):
        c.flat(circle(16, y + .5, 1), YELLOW[3])
    for y in (9, 12, 15, 18, 21):
        c.flat(ring(16, y + .5, 1.2, .4), GUN[1]).pin(YELLOW[6], (15.5, y))
        c.rect(18.5, y + .5, .5, .5, GUN[6])
    c.rect(13, 7, .5, 17, GUN[6]).rect(12, 27, 8, .5, GUN[1])
    c.flat(line(14, 4.4, 17, 4, .4), YELLOW[6], only=True)


def rifle_round(c):
    for x, y in ((9.5, 6), (22.5, 6), (16, 10)):
        c.add(poly((x - 1.6, y + 6), (x, y), (x, y), (x + 1.6, y + 6)), ORANGE, 3, round=1.6)
        c.add(box(x - 2.4, y + 7, x + 2.4, y + 17, .6), YELLOW, 3, round=2.2)
        c.add(poly((x - 1.7, y + 5), (x + 1.7, y + 5), (x + 2.4, y + 8), (x - 2.4, y + 8)), YELLOW, 4, round=1.4)
        c.rect(x - 2, y + 15, 4, .5, YELLOW[1]).rect(x - 2, y + 15.5, 4, .5, YELLOW[5])
        c.rect(x - 1.5, y + 8, .5, 6, YELLOW[6]).flat(line(x - .4, y + 2.4, x - .8, y + 4.6, .3), ORANGE[6], only=True)


def shotgun_shell(c):
    for x, y in ((9.5, 7), (22.5, 7), (16, 12)):
        c.add(box(x - 3, y, x + 3, y + 10, 1), RED, 3, round=2.4)
        c.add(box(x - 3.2, y + 9, x + 3.2, y + 13, .5), YELLOW, 3, round=2)
        c.rect(x - 1.5, y + 1, 3, .5, RED[1]).rect(x - 1.5, y + 1.5, .5, 7, RED[5]).rect(x + .5, y + 2, .5, 6, RED[2]).rect(x + 1.5, y + 2, .5, 6, RED[2])
        c.rect(x - 2.5, y + 10, 5, .5, YELLOW[6]).rect(x - 2.5, y + 11.5, 5, .5, YELLOW[1])
