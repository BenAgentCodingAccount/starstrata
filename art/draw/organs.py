"""Organs."""
from kit import *


def brain(c):
    c.add(box(14.6, 22, 19, 28, 1.8), FLESH, 3, round=1.8)
    c.add(ellipse(21.4, 21.4, 5, 3.6), FLESH, 3, round=2)
    c.add(union(ellipse(16, 14.6, 10.6, 8), circle(9.6, 17.4, 4.4)), FLESH, 4, round=5)
    for p in (((16, 7), (18, 11), (14, 14)), ((9, 10), (13, 12), (10, 15)), ((14, 14), (17, 17), (13, 20)),
              ((21, 8), (20, 12), (24, 13)), ((19, 15), (23, 16), (21, 19)), ((6, 17), (9, 18), (9, 21))):
        c.flat(curve(*p, .55), FLESH[2])
    for p in (((7, 13), (10, 12), (11, 9)), ((22, 13), (25, 15), (24, 19)), ((12, 17), (12, 21), (9, 22)), ((17, 17), (20, 19), (18, 22))):
        c.flat(curve(*p, .3), FLESH[3], only=True)
    for p in (((8.4, 11), (10, 9), (12, 8.4)), ((17, 7.6), (20, 8), (22, 9.6)), ((14.8, 15), (17, 15.6), (18, 17))):
        c.flat(curve(*p, .3), FLESH[6], only=True)
    ribs(c, 17.4, 20.5, 7.5, 3, FLESH, 3, 1.5)


def heart(c):
    c.add(curve((17, 9), (17, 4), (22, 5), 1.9), RED, 4, round=1.6)
    c.add(line(13, 10, 12, 5, 1.6), BLUE, 3, round=1.5)
    c.add(union(circle(12.4, 14.4, 5.8), circle(19.6, 14.4, 5.8),
                poly((7.2, 17), (24.8, 17), (21.6, 23), (16.6, 27.4), (10, 22.6))), RED, 3, round=7)
    c.flat(curve((16, 10), (14, 17), (18.4, 23.4), .55), RED[1])
    c.flat(curve((16, 17), (20, 17), (22, 14), .5), RED[2])
    c.flat(curve((8.6, 14), (9, 11), (12, 10.4), .7), RED[5], only=True).flat(circle(9.4, 12.4, .5), WHITE[6])
    for p in (((16, 13), (12, 14), (10, 18)), ((14.6, 17), (12, 19), (12.4, 22)), ((22, 14), (23.4, 17), (21, 20))):
        c.flat(curve(*p, .3), BLUE[2], only=True)
    threads(c, 12.8, 8.6, 12.2, 5.8, 1.4, 2, BLUE[1])
    c.flat(ellipse(22, 5, 1, .9), RED[0], only=True)


def lungs(c):
    c.add(line(16, 4.6, 16, 13, 1.6), WHITE, 4, round=1.4)
    ribs(c, 14.5, 5.5, 3, 6, WHITE, 3, 1)
    c.add(poly((13.4, 10), (11, 8), (7, 13), (4.6, 22), (6, 27), (11, 26), (14.6, 22), (14.6, 14)), FLESH, 4, round=4)
    c.add(poly((18.6, 10), (21, 8), (25, 13), (27.4, 22), (26, 27), (21, 26), (17.4, 22), (17.4, 14)), FLESH, 4, round=4)
    c.flat(curve((14, 13), (11, 15), (9, 22), .55), FLESH[2])
    c.flat(curve((18, 13), (21, 15), (23, 22), .55), FLESH[2])
    for m in (1, -1):
        for p in (((14, 16), (11, 18), (10.6, 24)), ((12.4, 15), (9, 16), (7.4, 20)), ((11, 18), (12.6, 20), (12.4, 23))):
            c.flat(curve(*[(16 + m * (16 - x), y) for x, y in p], .28), FLESH[2], only=True)
    specks(c, box(4, 8, 28, 28), 18, FLESH[5], FLESH[3])


def liver(c):
    c.add(poly((4.6, 14), (9, 9), (18, 8), (27.4, 10), (26, 15), (18, 19), (13, 25), (7, 24)), RED, 2, round=5)
    c.flat(curve((16, 9), (17, 14), (15.4, 21), .55), RED[1])
    c.add(ellipse(16.6, 20.6, 2, 3), GREEN, 3, round=1.6)
    c.flat(curve((7, 15), (8.6, 11.4), (14, 10), .6), RED[4], only=True).flat(line(8.6, 12.4, 10, 11.4, .4), RED[5], only=True)
    c.flat(curve((9, 22), (12, 20), (13, 16), .3), RED[1], only=True).flat(curve((20, 11), (22, 13), (21, 16), .3), RED[1], only=True)
    c.flat(line(16, 19.4, 15.8, 21.4, .35), GREEN[5])


def stomach(c):
    c.add(curve((19, 4.6), (19, 8), (17, 11), 1.8), FLESH, 4, round=1.6)
    c.add(union(curve((16, 12), (25, 14), (21, 20), 4.6, 5), curve((21, 20), (17, 25), (10, 23), 5, 2.6)), FLESH, 4, round=4)
    c.add(curve((9.6, 23), (6, 22), (6, 18.6), 1.9), FLESH, 3, round=1.8, sep=False)
    c.flat(curve((20, 13), (23, 17), (17, 22), .55), FLESH[2])
    threads(c, 19, 5.4, 18.4, 8.4, 1.5, 3, FLESH[2])
    c.flat(curve((14, 13), (18, 11), (22, 13), .4), FLESH[6], only=True)
    for p in (((23.4, 16), (22, 20), (18, 23)), ((16, 24), (13, 24), (11, 23))):
        c.flat(curve(*p, .3), FLESH[2], only=True)
    threads(c, 6.4, 21.6, 6, 19, 1.5, 3, FLESH[1])


def organ(c):
    c.add(ellipse(16, 17, 9, 8), FLESH, 3, round=6)
    c.add(curve((18, 9.4), (19, 5.4), (23, 6), 1.6), BLUE, 3, round=1.4)
    c.flat(curve((10, 14), (15, 18), (13, 23), .55), FLESH[1])
    c.flat(curve((20, 12), (19, 17), (23, 20), .55), FLESH[1])
    c.flat(curve((9.6, 15), (10.6, 11.6), (14, 10.4), .6), FLESH[6], only=True)
    for p in (((15, 18), (18, 19), (18, 23)), ((12, 12), (15, 13), (16, 11))):
        c.flat(curve(*p, .3), BLUE[3], only=True)
    threads(c, 18.4, 8, 20, 6.2, 1.4, 2, BLUE[1])


# -- limbs, and parts that were made -----------------------------------------
# Salvage is scrap plate and bare wire; bionics are white shell over dark
# joints with a blue light.


def eye(c):
    c.add(curve((17, 18), (20, 26), (25, 25), 1.5), FLESH, 3, round=1.2)
    c.add(circle(15, 14.4, 8.2), WHITE, 5, round=6)
    c.add(circle(14.2, 14.4, 4.3), BLUE, 3, round=2, sep=False)
    c.flat(ring(14.2, 14.4, 3, .5), BLUE[5]).flat(circle(14.2, 14.4, 2), INK)
    c.flat(circle(12.6, 12.6, 1), WHITE[6])
    for p in (((22.6, 17), (20, 17.4), (19.4, 16)), ((20, 8.6), (19, 10.6), (20, 11.8)), ((10, 20.6), (10.8, 19), (12.8, 19.6))):
        c.flat(path(p, .3), RED[4], only=True)


def _limb(c, ramp, base, joint, jbase, foot):
    """An arm, or a leg with its foot, from the top left down."""
    if foot:
        c.add(line(10, 6, 13, 15, 3.6, 3), ramp, base, round=2.6)
        c.add(line(13.4, 17, 14.6, 25, 2.8, 2.1), ramp, base, round=2.2)
        c.add(poly((12.4, 24), (17, 24), (23.6, 26.4), (23.6, 28.6), (12.4, 28.6)), ramp, base, round=1.6)
        c.add(circle(13.2, 16, 2.5), joint, jbase, round=1.6)
    else:
        c.add(line(8, 7, 14, 15, 3.2, 2.7), ramp, base, round=2.4)
        c.add(line(15, 16.4, 21.4, 22.4, 2.6, 2), ramp, base, round=2)
        c.add(circle(23, 24, 2.7), ramp, base, round=1.8)
        for x, y in ((26, 25), (25.4, 27), (23.4, 28), (21, 26.6)):
            c.add(line(23, 24, x, y, .95), ramp, base, round=.8)
        c.add(circle(14.4, 15.6, 2.4), joint, jbase, round=1.6)


def _stump(c, x, y):
    c.add(ellipse(x, y, 3, 2), RED, 3, round=1.2)
    c.flat(circle(x, y, 1), WHITE[4])


def arm(c):
    _limb(c, SKIN, 4, SKIN, 4, False)
    _stump(c, 7.4, 6.2)
    c.flat(curve((13, 17), (14.6, 16.6), (16, 14.6), .3), SKIN[2], only=True)


def leg(c):
    _limb(c, SKIN, 4, SKIN, 4, True)
    _stump(c, 9.6, 5)
    c.flat(curve((11.4, 17), (13, 17.8), (15, 16.6), .3), SKIN[2], only=True)
    for x in (19.5, 21, 22.5):
        c.rect(x, 27, .5, 1.2, SKIN[2])


def salvage_eye(c):
    c.add(curve((18, 20), (21, 27), (26, 26), .8), ORANGE, 3, round=.8)
    c.add(curve((15, 21), (16, 27), (21, 28), .8), RED, 3, round=.8)
    c.add(circle(15, 14.4, 8), GUN, 4, round=5)
    c.add(circle(14.2, 14.4, 5), ROCK, 3, round=2)
    c.add(circle(14.2, 14.4, 3.4), RED, 2, round=2, sep=False)
    c.flat(circle(13, 13.2, 1), RED[5])
    screws(c, STEEL, (15, 7.8), (21, 14.4), (15, 21))
    c.flat(curve((8, 10), (9.6, 8), (12, 7.4), .5), BROWN[3], only=True)


def salvage_arm(c):
    _limb(c, STEEL, 2, BROWN, 3, False)
    c.add(poly((5, 6), (9.6, 3.6), (11.6, 7), (7, 10)), BROWN, 3, round=1.2)
    c.flat(curve((10, 6), (17, 9), (19, 18), .55), ORANGE[3]).flat(curve((8, 10), (10, 17), (17, 21), .5), RED[3])
    screws(c, STEEL, (8.4, 6.8), (14.4, 15.6))
    c.flat(line(17.4, 17.6, 20, 20, .4), BROWN[4], only=True)


def salvage_leg(c):
    _limb(c, STEEL, 2, BROWN, 3, True)
    c.add(box(6.6, 3.4, 13.4, 7.4, 1), BROWN, 3, round=1.2)
    c.flat(curve((13, 7), (18, 14), (15.6, 23), .55), ORANGE[3])
    screws(c, STEEL, (10, 5.4), (13.2, 16), (15, 26.4))
    c.flat(line(9.6, 10, 11, 14, .4), BROWN[4], only=True)


def salvage_heart(c):
    c.add(curve((18, 9), (18, 4.6), (24, 5), 1.7), BROWN, 3, round=1.4)
    c.add(line(12, 10, 10.6, 5, 1.6), GUN, 4, round=1.3)
    c.add(box(7, 9, 24.4, 25.6, 3.4), STEEL, 2, round=3)
    c.add(circle(15.6, 17.4, 5), BROWN, 3, round=2)
    c.add(circle(15.6, 17.4, 3), RED, 2, round=2, sep=False)
    c.flat(circle(14.6, 16.4, .8), RED[5])
    screws(c, STEEL, (9.2, 11.2), (22.2, 11.2), (9.2, 23.4), (22.2, 23.4))
    c.flat(curve((21, 14), (27, 18), (22, 24), .5), ORANGE[3])


def bionic_eye(c):
    c.add(curve((18, 19), (20, 26), (26, 25), 1.2), GUN, 4, round=1)
    threads(c, 19, 23.4, 24.6, 25.4, 1.1, 3, BLUE[4])
    c.add(circle(15, 14.4, 8.2), WHITE, 4, round=6)
    c.add(circle(14.2, 14.4, 5.2), GUN, 2, round=2)
    c.add(circle(14.2, 14.4, 3.4), BLUE, 3, round=2, sep=False)
    c.flat(ring(14.2, 14.4, 4.3, .5), BLUE[5]).flat(circle(14.2, 14.4, 1.4), BLUE[6])
    c.flat(circle(12.4, 12.4, .8), WHITE[6])
    c.flat(curve((20.6, 9), (22.8, 13), (21.6, 18), .3), WHITE[2], only=True)


def bionic_arm(c):
    _limb(c, WHITE, 4, GUN, 3, False)
    c.add(circle(8, 7, 3), GUN, 4, round=1.8).flat(circle(8, 7, 1.1), BLUE[4])
    c.flat(circle(14.4, 15.6, 1), BLUE[4]).flat(line(17, 18, 20, 20.8, .4), BLUE[4], only=True)
    c.flat(curve((10.4, 12), (11.6, 12), (13.4, 10), .3), WHITE[2], only=True)
    c.flat(line(20, 23.4, 23, 20.8, .4), GUN[3], only=True)


def bionic_leg(c):
    _limb(c, WHITE, 4, GUN, 3, True)
    c.add(circle(9.8, 5.8, 3), GUN, 4, round=1.8).flat(circle(9.8, 5.8, 1.1), BLUE[4])
    c.flat(circle(13.2, 16, 1), BLUE[4]).flat(line(14, 19, 14.6, 23, .4), BLUE[4], only=True)
    c.flat(line(12.4, 26.8, 23.6, 27.6, .4), GUN[3], only=True)


def synthetic_heart(c):
    c.add(curve((18, 9), (18, 4.4), (23.6, 5), 1.8), GUN, 4, round=1.5)
    c.add(line(12.6, 10, 11.4, 5, 1.6), GUN, 4, round=1.4)
    c.add(union(circle(12.4, 14.4, 5.8), circle(19.6, 14.4, 5.8),
                poly((7.2, 17), (24.8, 17), (21.6, 23), (16.2, 27.4), (10.4, 22.6))), WHITE, 4, round=7)
    c.add(circle(16, 16.4, 3.8), GUN, 3, round=1.6)
    c.flat(circle(16, 16.4, 2.3), BLUE[4]).flat(circle(15.4, 15.8, .9), BLUE[6])
    c.flat(curve((8.4, 19), (12, 22), (14.6, 26), .35), WHITE[2], only=True)
    c.flat(curve((23.6, 19), (20.4, 22), (17.8, 26), .35), WHITE[2], only=True)
    c.flat(line(20.6, 5, 22, 5.2, .5), BLUE[4], only=True)


def bionic_lungs(c):
    c.add(line(16, 4.6, 16, 13, 1.8), GUN, 4, round=1.4)
    ribs(c, 14.5, 5.5, 3, 6, GUN, 3, 1)
    for m in (1, -1):
        side = [(16 + m * (x - 16), y) for x, y in ((13.4, 10), (11, 8), (7, 13), (4.6, 22), (6, 27), (11, 26), (14.6, 22), (14.6, 14))]
        c.add(poly(*side), WHITE, 4, round=4)
        for y in (15, 18, 21):
            c.flat(line(16 + m * -8, y, 16 + m * -3.4, y, .45), GUN[3], only=True)
        c.flat(circle(16 - m * 7.4, 24, 1), BLUE[4])


def bionic_liver(c):
    c.add(poly((4.6, 14), (9, 9), (18, 8), (27.4, 10), (26, 15), (18, 19), (13, 25), (7, 24)), WHITE, 4, round=5)
    c.add(ellipse(16.8, 20.4, 2.2, 3.2), GREEN, 3, round=1.6)
    c.flat(line(16, 19, 15.8, 21.4, .35), GREEN[5])
    c.add(box(9, 12.6, 15, 17.4, 1.2), GUN, 3, round=1)
    for x in (10.5, 12, 13.5):
        c.rect(x - .25, 13.5, .5, 3, BLUE[4])
    c.flat(curve((18, 9.4), (19.4, 13), (17.8, 18), .35), WHITE[2], only=True)
