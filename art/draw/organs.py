"""Organs."""
from kit import *


def brain(c):
    c.add(box(14.6, 22, 19, 28, 1.8), FLESH, 3, round=1.8)
    c.add(ellipse(21.4, 21.4, 5, 3.6), FLESH, 3, round=2)
    c.add(union(ellipse(16, 14.6, 10.6, 8), circle(9.6, 17.4, 4.4)), FLESH, 4, round=5)
    for p in (((16, 7), (18, 11), (14, 14)), ((9, 10), (13, 12), (10, 15)), ((14, 14), (17, 17), (13, 20)),
              ((21, 8), (20, 12), (24, 13)), ((19, 15), (23, 16), (21, 19)), ((6, 17), (9, 18), (9, 21))):
        c.flat(curve(*p, .55), FLESH[2])


def eyes(c):
    for x, y in ((10.6, 14), (21.4, 17.6)):
        c.add(curve((x, y + 3), (x + 1, y + 9), (x + 3.6, y + 9), 1.1), FLESH, 3, round=1)
        c.add(circle(x, y, 5.6), WHITE, 5, round=4)
        c.add(circle(x - .4, y, 2.9), BLUE, 3, round=1.4, sep=False)
        c.flat(circle(x - .4, y, 1.4), INK)
        c.dot(WHITE[6], (int(x) - 2, int(y) - 2))
        c.dot(RED[4], (int(x) + 3, int(y) + 2), (int(x) + 4, int(y) + 1), (int(x) + 3, int(y) - 3))


def heart(c):
    c.add(curve((17, 9), (17, 4), (22, 5), 1.9), RED, 4, round=1.6)
    c.add(line(13, 10, 12, 5, 1.6), BLUE, 3, round=1.5)
    c.add(union(circle(12.4, 14.4, 5.8), circle(19.6, 14.4, 5.8),
                poly((7.2, 17), (24.8, 17), (21.6, 23), (16.6, 27.4), (10, 22.6))), RED, 3, round=7)
    c.flat(curve((16, 10), (14, 17), (18.4, 23.4), .55), RED[1])
    c.flat(curve((16, 17), (20, 17), (22, 14), .5), RED[2])
    c.dot(RED[5], (9, 12), (10, 11), (11, 11), (9, 13))


def lungs(c):
    c.add(line(16, 4.6, 16, 13, 1.6), WHITE, 4, round=1.4)
    c.rect(15, 6, 3, 1, WHITE[2]).rect(15, 8, 3, 1, WHITE[2]).rect(15, 10, 3, 1, WHITE[2])
    c.add(poly((13.4, 10), (11, 8), (7, 13), (4.6, 22), (6, 27), (11, 26), (14.6, 22), (14.6, 14)), FLESH, 4, round=4)
    c.add(poly((18.6, 10), (21, 8), (25, 13), (27.4, 22), (26, 27), (21, 26), (17.4, 22), (17.4, 14)), FLESH, 4, round=4)
    c.flat(curve((14, 13), (11, 15), (9, 22), .55), FLESH[2])
    c.flat(curve((18, 13), (21, 15), (23, 22), .55), FLESH[2])


def liver(c):
    c.add(poly((4.6, 14), (9, 9), (18, 8), (27.4, 10), (26, 15), (18, 19), (13, 25), (7, 24)), RED, 2, round=5)
    c.flat(curve((16, 9), (17, 14), (15.4, 21), .55), RED[1])
    c.add(ellipse(16.6, 20.6, 2, 3), GREEN, 3, round=1.6)
    c.dot(RED[4], (8, 13), (9, 12), (10, 12), (8, 14))


def stomach(c):
    c.add(curve((19, 4.6), (19, 8), (17, 11), 1.8), FLESH, 4, round=1.6)
    c.add(union(curve((16, 12), (25, 14), (21, 20), 4.6, 5), curve((21, 20), (17, 25), (10, 23), 5, 2.6)), FLESH, 4, round=4)
    c.add(curve((9.6, 23), (6, 22), (6, 18.6), 1.9), FLESH, 3, round=1.8, sep=False)
    c.flat(curve((20, 13), (23, 17), (17, 22), .55), FLESH[2])


def organ(c):
    c.add(ellipse(16, 17, 9, 8), FLESH, 3, round=6)
    c.add(curve((18, 9.4), (19, 5.4), (23, 6), 1.6), BLUE, 3, round=1.4)
    c.flat(curve((10, 14), (15, 18), (13, 23), .55), FLESH[1])
    c.flat(curve((20, 12), (19, 17), (23, 20), .55), FLESH[1])
