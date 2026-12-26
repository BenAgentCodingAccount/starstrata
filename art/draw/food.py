"""Food and drink."""
from kit import *


def ration(c):
    c.add(box(6, 8, 26, 26, 2), OLIVE, 3, round=2)
    ribs(c, 6.5, 8, 0, 19, OLIVE, 3, 1, 2)
    ribs(c, 6.5, 24, 0, 19, OLIVE, 3, 1, 2)
    c.add(box(9, 12, 23, 22, .8), SAND, 5, round=0)
    c.add(ellipse(16, 17.6, 4.4, 2.6), BROWN, 4, round=2)
    c.rect(9.5, 12.5, 13, 1.5, RED[3])
    specks(c, ellipse(16, 17.6, 4, 2.2), 9, BROWN[2], BROWN[6])
    text(c, 10.5, 13, RED[6], 10)
    text(c, 10, 21, SAND[2], 11)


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
    c.flat(line(9, 13.6, 12, 13, .35), BROWN[6], only=True)
    specks(c, ellipse(11.2, 14.8, 3.4, 2.4), 6, BROWN[2])
    for x, y in ((19, 14), (21.6, 13.4), (23, 15.6), (20.6, 16.2)):
        c.pin(GREEN[6], (x - .5, y - .5))
    threads(c, 9, 21.6, 17, 21.6, 1.6, 6, YELLOW[2])
    c.pin(RED[6], (21, 21)).flat(circle(23.6, 21, .7), RED[3])
    c.rect(6, 10, 20, .5, STEEL[6]).rect(6, 24.8, 20, .5, STEEL[2])


def mug(c):
    c.add(cut(ellipse(23, 17.6, 4.6, 5), ellipse(23, 17.6, 2.4, 2.8)), RED, 3, round=1)
    c.add(box(7, 10, 22, 27, 3), RED, 3, round=3.6)
    c.add(ellipse(14.5, 10.4, 7.5, 2.9), WHITE, 5, round=.9)
    c.flat(ellipse(14.5, 10.8, 5.6, 1.8), BROWN[1])
    c.flat(line(11.6, 10.6, 14, 10.4, .5), BROWN[3])
    c.rect(7, 19.5, 15, 3, WHITE[4]).rect(7, 19.5, 15, .5, WHITE[6]).rect(7, 22, 15, .5, WHITE[2])
    c.flat(poly((14.5, 19.8), (15.2, 21), (14.5, 22.2), (13.8, 21)), RED[3]).flat(circle(11, 21, .5), BLUE[3]).flat(circle(18, 21, .5), BLUE[3])
    c.rect(8, 12.5, .5, 6, RED[5]).rect(8, 23.5, .5, 2, RED[5])
    c.flat(curve((12, 7.6), (10.6, 5.6), (12.6, 3.6), .4), WHITE[5]).flat(curve((16.6, 7), (18, 5), (16, 3), .4), WHITE[5])
    c.flat(ellipse(16.6, 11.2, 1.4, .5), BROWN[4])


def item(c):
    c.add(poly((8, 9), (24, 9), (27, 15), (5, 15)), GUN, 5, round=1)
    c.add(box(5, 14.6, 27, 27, 1), GUN, 4, round=1.4)
    c.rect(6, 15, 20, 1, GUN[1])
    c.add(box(11, 17, 21, 25, .6), WHITE, 5, round=0)
    c.flat(arc(16, 20, 1.9, 1, 180, 405), BLUE[2]).flat(line(16.4, 21.4, 16, 22.4, .5), BLUE[2]).flat(circle(16, 24, .6), BLUE[2])
    screws(c, GUN, (6, 16.5), (25, 16.5), (6, 25), (25, 25))


def _bowl(c, ramp=STEEL):
    c.add(ellipse(16, 21, 10.6, 7), ramp, 4, round=3)
    c.add(ellipse(16, 16.6, 10.6, 5.2), ramp, 5, round=1)
    c.flat(ellipse(16, 17, 8.8, 3.9), INK)
    c.flat(arc(16, 16.6, 9.8, .4, 200, 300), ramp[6], only=True)
    c.flat(both(ring(16, 14, 11, .5), box(5, 21, 27, 28)), ramp[2], only=True)
    c.flat(line(7.4, 21, 9.4, 24.4, .4), ramp[6], only=True)


def bread(c):
    c.add(box(4.4, 12, 27.6, 25, 5), BROWN, 4, round=4)
    c.add(ellipse(16, 13.4, 11.6, 5), ORANGE, 3, round=3)
    for x in (10, 16, 22):
        c.flat(line(x - 1.6, 14.6, x + 1.6, 11, .8), SAND[5])
    c.flat(curve((6, 18), (16, 21), (26, 18), .3), BROWN[2], only=True)
    specks(c, ellipse(16, 12.6, 9, 3.4), 16, SAND[5], ORANGE[1], seed=3)
    specks(c, box(6, 19, 26, 24), 12, BROWN[5], BROWN[2])
    c.flat(line(9, 10, 14, 9, .35), ORANGE[6], only=True)


def baked_potato(c):
    c.add(ellipse(16, 18, 11, 7.4), BROWN, 4, round=4)
    c.add(ellipse(16, 15.6, 7.6, 3.4), YELLOW, 5, round=1.4)
    c.add(box(13.6, 13.4, 18.4, 16.6, .8), YELLOW, 4, round=1)
    for x, y in ((11, 15), (20, 14), (21, 17), (12, 17)):
        c.flat(circle(x, y, .8), GREEN[4]).pin(GREEN[6], (x - .5, y - .5))
    c.flat(line(14.2, 14, 17, 14, .3), YELLOW[6]).flat(curve((18, 16.4), (20, 17), (20.4, 18.4), .6), YELLOW[4])
    specks(c, ellipse(16, 20.6, 9, 3.6), 14, BROWN[2], BROWN[5], seed=2)


def vegetable_soup(c):
    _bowl(c, BLUE)
    c.flat(ellipse(16, 17, 8.4, 3.5), ORANGE[3])
    for x, y in ((11, 16), (18, 18), (21, 16)):
        c.add(circle(x, y, 1.4), ORANGE, 5, round=1)
    for x, y in ((14, 18), (16, 15), (22, 18)):
        c.add(ellipse(x, y, 1.6, 1), GREEN, 4, round=1)
    for x, y in ((11, 16), (18, 18), (21, 16)):
        c.flat(ring(x, y, .8, .35), ORANGE[2])
    specks(c, ellipse(16, 17, 8, 3.2), 14, YELLOW[5], GREEN[5], RED[4])


def stir_fry(c):
    _bowl(c, RED)
    c.flat(ellipse(16, 16.6, 8.4, 3.6), BROWN[2])
    for x, y in ((10.6, 15.6), (16, 14), (21, 16)):
        c.add(box(x - 1.8, y - 1.8, x + 1.8, y + 1.4, .6), SAND, 5, round=1)
    for x, y in ((13.6, 17.4), (18.6, 17.6)):
        c.add(ellipse(x, y, 2.2, 1.3), GREEN, 4, round=1)
    c.flat(line(12, 13.4, 14.4, 15, .8), RED[4]).flat(line(19, 13.6, 21, 12.8, .8), RED[4])
    c.add(line(19, 13, 29, 4.6, .7), BROWN, 4, round=1).add(line(21.4, 14, 30, 7.4, .7), BROWN, 4, round=1)
    for x, y in ((13.6, 17.4), (18.6, 17.6)):
        c.flat(line(x - 1.6, y, x + 1.6, y, .25), GREEN[6], only=True)
    specks(c, ellipse(16, 16.6, 8, 3.2), 14, BROWN[4], YELLOW[5], RED[4])
    threads(c, 26, 7, 28.4, 5, .7, 3, RED[3])
    threads(c, 27.4, 9.2, 29.4, 7.8, .7, 3, RED[3])


def chilli_stew(c):
    _bowl(c, GUN)
    c.flat(ellipse(16, 17, 8.4, 3.5), RED[2])
    for x, y in ((11, 16.4), (15, 18.4), (20, 17.6), (17, 15.4)):
        c.add(ellipse(x, y, 1.6, 1.1), BROWN, 4, round=1)
    c.add(curve((12, 14.4), (15, 12), (19.6, 13.6), 1.3, .5), RED, 5, round=1)
    for x in (12, 17, 21):
        c.flat(path([(x, 10.4), (x + 1.2, 9), (x - .4, 7.4), (x + .8, 5.6)], .4), WHITE[5])
    specks(c, ellipse(16, 17, 8, 3.2), 16, RED[4], GREEN[5], ORANGE[4])
    c.flat(line(13, 13.6, 16, 12.6, .25), RED[6], only=True)


def pizza(c):
    c.add(poly((5, 9), (27, 9), (16, 29)), YELLOW, 4, round=1.6)
    c.add(box(4, 5.6, 28, 10.6, 2.4), BROWN, 4, round=2.4)
    for x, y in ((11, 14), (20, 14), (16, 20)):
        c.add(circle(x, y, 2.3), RED, 4, round=1.4)
    for x, y, a in ((15.5, 12.6, 20), (18.4, 18.4, 60), (13, 18, -30), (22, 11, 0), (16, 25, 45)):
        c.flat(turned(ellipse(x, y, 1.2, .5), x, y, a), GREEN[3], only=True)
    for x, y in ((11, 14), (20, 14), (16, 20)):
        c.pin(RED[2], (x + .5, y), (x - 1, y + 1)).pin(RED[6], (x - 1, y - 1))
    specks(c, poly((8, 11), (24, 11), (16, 25)), 14, YELLOW[6], YELLOW[2], seed=5)
    specks(c, box(5, 6, 27, 10), 10, BROWN[2], BROWN[6])


def cake(c):
    c.add(poly((5, 15), (22, 9), (28, 15), (28, 25), (5, 25)), SAND, 4, round=1.4)
    c.flat(box(5, 19, 28, 21), RED[4])
    c.add(poly((5, 15.6), (22, 9), (28, 15.6)), WHITE, 5, round=1)
    c.add(union(ellipse(19, 9, 3.2, 2.4), poly((16, 9.6), (22, 9.6), (19, 13.6))), RED, 4, round=1.6)
    for a in (-60, -20, 20, 60):
        c.flat(turned(line(19, 7, 19, 5.2, .5, .2), 19, 7.4, a), GREEN[4])
    c.flat(box(5, 18.5, 28, 19), WHITE[6]).flat(box(5, 21, 28, 21.5), WHITE[6])
    specks(c, box(6, 16, 27, 18), 10, SAND[2], SAND[5])
    specks(c, box(6, 22, 27, 24.6), 12, SAND[2], SAND[5], seed=2)
    for x, y in ((18, 9), (20, 10), (19, 11.4), (17.6, 10.4), (20.6, 8.6)):
        c.pin(YELLOW[5], (x, y))
    for x, y in ((9, 14.4), (12.4, 13.2), (23, 13), (25, 14.6)):
        c.flat(circle(x, y, .35), (RED[4], BLUE[4], TEAL[4], ORANGE[4])[int(x) % 4])
