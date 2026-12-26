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


def eyes(c):
    for x, y in ((10.6, 14), (21.4, 17.6)):
        c.add(curve((x, y + 3), (x + 1, y + 9), (x + 3.6, y + 9), 1.1), FLESH, 3, round=1)
        c.add(circle(x, y, 5.6), WHITE, 5, round=4)
        c.add(circle(x - .4, y, 2.9), BLUE, 3, round=1.4, sep=False)
        c.flat(circle(x - .4, y, 1.4), INK)
        c.flat(circle(x - 1.6, y - 1.2, .8), WHITE[6]).pin(WHITE[6], (x + .4, y + 1)).flat(ring(x - .4, y, 2.1, .4), BLUE[5]).flat(circle(x - 1.4, y - 1, .6), WHITE[6])
        for p in (((x + 5, y + 2), (x + 3.4, y + 2.4), (x + 2.8, y + 1.4)), ((x + 3.6, y - 3.8), (x + 3, y - 2.4), (x + 3.8, y - 1.6)), ((x - 3, y + 4), (x - 2.6, y + 3), (x - 1.4, y + 3.4))):
            c.flat(path(p, .25), RED[4], only=True)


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
