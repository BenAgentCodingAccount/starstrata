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
