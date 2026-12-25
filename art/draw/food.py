"""Food and drink."""
from kit import *


def ration(c):
    c.add(box(6, 8, 26, 26, 2), OLIVE, 3, round=2)
    for x in range(6, 26, 2):
        c.rect(x, 8, 1, 2, OLIVE[2]).rect(x, 24, 1, 2, OLIVE[2])
    c.add(box(9, 12, 23, 22, .8), SAND, 5, round=0)
    c.add(ellipse(16, 17.6, 4.4, 2.6), BROWN, 4, round=2)
    c.rect(10, 13, 12, 1, RED[3])
    c.dot(BROWN[2], (14, 17), (17, 17), (15, 19))


def meal_tray(c):
    c.add(box(4.6, 9, 27.4, 26, 2.4), STEEL, 4, round=1.8)
    c.add(box(7, 11.4, 15.4, 18, 1), STEEL, 2, round=0)
    c.add(box(17, 11.4, 25, 18, 1), STEEL, 2, round=0)
    c.add(box(7, 19.6, 25, 24, 1), STEEL, 2, round=0)
    c.add(ellipse(11.2, 14.8, 3.6, 2.7), BROWN, 4, round=2.4)
    for x, y in ((19, 14), (21.6, 13.4), (23, 15.6), (20.6, 16.2)):
        c.add(circle(x, y, 1.5), GREEN, 4, round=1.4)
    c.add(ellipse(13, 21.6, 5, 1.9), YELLOW, 4, round=1.4)
    c.add(circle(21.6, 21.8, 1.9), RED, 4, round=1.5)


def mug(c):
    c.add(cut(ellipse(23, 17.6, 4.6, 5), ellipse(23, 17.6, 2.4, 2.8)), RED, 3, round=1)
    c.add(box(7, 10, 22, 27, 3), RED, 3, round=3.6)
    c.add(ellipse(14.5, 10.4, 7.5, 2.9), WHITE, 5, round=.9)
    c.flat(ellipse(14.5, 10.8, 5.6, 1.8), BROWN[1])
    c.flat(line(11.6, 10.6, 14, 10.4, .5), BROWN[3])
    c.rect(7, 20, 15, 2, WHITE[4]).rect(20, 20, 2, 2, WHITE[3])


def item(c):
    """A thing with no picture of its own: a plain sealed parcel."""
    c.add(poly((8, 9), (24, 9), (27, 15), (5, 15)), GUN, 5, round=1)
    c.add(box(5, 14.6, 27, 27, 1), GUN, 4, round=1.4)
    c.rect(6, 15, 20, 1, GUN[1])
    c.add(box(11, 17, 21, 25, .6), WHITE, 5, round=0)
    c.rows(14, 18, [".aa.", "a..a", "..a.", ".a..", "....", ".a.."], {"a": BLUE[2]})


def _bowl(c, ramp=STEEL):
    c.add(ellipse(16, 21, 10.6, 7), ramp, 4, round=3)
    c.add(ellipse(16, 16.6, 10.6, 5.2), ramp, 5, round=1)
    c.flat(ellipse(16, 17, 8.8, 3.9), INK)


def bread(c):
    c.add(box(4.4, 12, 27.6, 25, 5), BROWN, 4, round=4)
    c.add(ellipse(16, 13.4, 11.6, 5), ORANGE, 3, round=3)
    for x in (10, 16, 22):
        c.flat(line(x - 1.6, 14.6, x + 1.6, 11, .8), SAND[5])


def baked_potato(c):
    c.add(ellipse(16, 18, 11, 7.4), BROWN, 4, round=4)
    c.add(ellipse(16, 15.6, 7.6, 3.4), YELLOW, 5, round=1.4)
    c.add(box(13.6, 13.4, 18.4, 16.6, .8), YELLOW, 4, round=1)
    for x, y in ((11, 15), (20, 14), (21, 17), (12, 17)):
        c.dot(GREEN[4], (x, y), (x + 1, y))


def vegetable_soup(c):
    _bowl(c, BLUE)
    c.flat(ellipse(16, 17, 8.4, 3.5), ORANGE[3])
    for x, y in ((11, 16), (18, 18), (21, 16)):
        c.add(circle(x, y, 1.4), ORANGE, 5, round=1)
    for x, y in ((14, 18), (16, 15), (22, 18)):
        c.add(ellipse(x, y, 1.6, 1), GREEN, 4, round=1)


def stir_fry(c):
    _bowl(c, RED)
    c.flat(ellipse(16, 16.6, 8.4, 3.6), BROWN[2])
    for x, y in ((10.6, 15.6), (16, 14), (21, 16)):
        c.add(box(x - 1.8, y - 1.8, x + 1.8, y + 1.4, .6), SAND, 5, round=1)
    for x, y in ((13.6, 17.4), (18.6, 17.6)):
        c.add(ellipse(x, y, 2.2, 1.3), GREEN, 4, round=1)
    c.flat(line(12, 13.4, 14.4, 15, .8), RED[4]).flat(line(19, 13.6, 21, 12.8, .8), RED[4])
    c.add(line(19, 13, 29, 4.6, .7), BROWN, 4, round=1).add(line(21.4, 14, 30, 7.4, .7), BROWN, 4, round=1)


def chilli_stew(c):
    _bowl(c, GUN)
    c.flat(ellipse(16, 17, 8.4, 3.5), RED[2])
    for x, y in ((11, 16.4), (15, 18.4), (20, 17.6), (17, 15.4)):
        c.add(ellipse(x, y, 1.6, 1.1), BROWN, 4, round=1)
    c.add(curve((12, 14.4), (15, 12), (19.6, 13.6), 1.3, .5), RED, 5, round=1)
    for x in (12, 17, 21):
        c.dot(WHITE[5], (x, 9), (x + 1, 8), (x, 7), (x - 1, 6))


def pizza(c):
    c.add(poly((5, 9), (27, 9), (16, 29)), YELLOW, 4, round=1.6)
    c.add(box(4, 5.6, 28, 10.6, 2.4), BROWN, 4, round=2.4)
    for x, y in ((11, 14), (20, 14), (16, 20)):
        c.add(circle(x, y, 2.3), RED, 4, round=1.4)
    c.dot(GREEN[4], (15, 13), (16, 13), (18, 18), (13, 18), (22, 11))


def cake(c):
    c.add(poly((5, 15), (22, 9), (28, 15), (28, 25), (5, 25)), SAND, 4, round=1.4)
    c.flat(box(5, 19, 28, 21), RED[4])
    c.add(poly((5, 15.6), (22, 9), (28, 15.6)), WHITE, 5, round=1)
    c.add(union(ellipse(19, 9, 3.2, 2.4), poly((16, 9.6), (22, 9.6), (19, 13.6))), RED, 4, round=1.6)
    c.dot(GREEN[4], (18, 6), (19, 6), (20, 6)).dot(YELLOW[5], (18, 9), (20, 10))
