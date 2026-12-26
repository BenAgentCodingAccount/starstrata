"""What hangs on a hull's outside, in space. Drawn facing south, off a wall
to the north, and turned."""
from kit import *

from .furniture import TURN


def _mount(c, w=7):
    """The bracket bolted to the wall."""
    c.add(box(16 - w, 0, 16 + w, 3.6, .8), STEEL, 4, round=1.2)
    c.add(box(12.6, 3, 19.4, 9, .8), GUN, 4, round=1.4)
    for x in (16 - w + 1.5, 16 + w - 1.5):
        c.flat(circle(x, 1.8, .7), STEEL[1])
    c.flat(box(16 - w + 3, .8, 16 + w - 3, 1.3), STEEL[6]).flat(box(13.4, 5, 18.6, 5.5), GUN[1]).flat(box(13.4, 7, 18.6, 7.5), GUN[1])


def telescope(c, h):
    c.view(turn=TURN[h])
    _mount(c)
    c.add(circle(16, 9, 4), GUN, 3, round=2)
    c.add(poly((12.6, 9), (19.4, 9), (20.4, 18), (11.6, 18)), WHITE, 4, round=2.6)
    c.add(poly((11, 17), (21, 17), (22, 28), (10, 28)), WHITE, 5, round=3)
    c.add(box(9, 26, 23, 30, 1), BLUE, 3, round=1.4)
    c.flat(box(10.6, 28.6, 21.4, 30), BLUE[6])
    c.flat(box(11.4, 20, 20.6, 21.2), ORANGE[3])
    c.add(line(21.6, 12, 22.2, 17, 1.3), GUN, 4, round=1)
    c.view()
    c.view(turn=TURN[h])
    c.flat(line(13, 18.6, 12, 27, .4), WHITE[6]).flat(box(11.4, 22.4, 20.6, 22.8), WHITE[2]).flat(box(10.8, 25, 21.2, 25.4), WHITE[2])
    c.flat(circle(16, 9, 1.4), GUN[1]).flat(circle(15.6, 8.6, .5), GUN[6])
    for x in (11, 21):
        c.flat(circle(x, 27.4, .5), BLUE[5])
    c.view()


def passive_radar(c, h):
    """A fan of aerials."""
    c.view(turn=TURN[h])
    _mount(c, 9)
    c.add(box(4, 8, 28, 13, 1.4), STEEL, 4, round=1.6)
    for i, x in enumerate((5.5, 9, 12.5, 16, 19.5, 23, 26.5)):
        y = (22, 25, 27, 29, 27, 25, 22)[i]
        c.add(line(x, 13, x, y, .9), STEEL, 5, round=.8)
        c.add(circle(x, y, 1.3), GREEN, 4, round=1)
    for y, w in ((17, 11.4), (21, 9.4)):
        c.add(line(16 - w, y, 16 + w, y, .7), STEEL, 3, round=.6)
    c.view()
    c.view(turn=TURN[h])
    for x in range(6, 27, 3):
        c.flat(box(x, 9.6, x + 1.5, 10.2), STEEL[1])
    c.flat(box(6, 11.4, 26, 11.8), STEEL[5])
    for i, x in enumerate((5.5, 9, 12.5, 16, 19.5, 23, 26.5)):
        y = (22, 25, 27, 29, 27, 25, 22)[i]
        c.flat(box(x - 1, 14.4, x + 1, 14.9), GUN[2]).flat(circle(x - .3, y - .3, .4), on(GREEN[6]))
    c.view()


def active_radar(c, h):
    """A dish with its horn."""
    c.view(turn=TURN[h])
    _mount(c)
    c.add(poly((13, 8), (19, 8), (22, 14), (10, 14)), GUN, 4, round=2)
    c.add(both(ellipse(16, 21, 14, 11), box(0, 9, 32, 21)), WHITE, 4, round=3)
    c.add(box(1.4, 19.6, 30.6, 22.4, 1.2), WHITE, 5, round=1)
    c.add(line(6, 22, 16, 27, .7), STEEL, 4, round=.6)
    c.add(line(26, 22, 16, 27, .7), STEEL, 4, round=.6)
    c.add(line(16, 21, 16, 26, 1), STEEL, 4, round=.8)
    c.add(circle(16, 28, 2.4), RED, 3, round=1.6)
    c.flat(circle(15.6, 28, 1), on(RED[5]))
    c.view()
    c.view(turn=TURN[h])
    for a in (-52, -26, 0, 26, 52):
        c.flat(turned(line(16, 11.6, 16, 18.6, .25), 16, 26, a), WHITE[2], only=True)
    c.flat(curve((4, 18.4), (16, 13), (28, 18.4), .25), WHITE[2], only=True)
    c.flat(box(3, 20.4, 29, 20.8), WHITE[6]).flat(circle(15.6, 27.6, .4), on(WHITE[6]))
    c.view()


def mining_module(c, h):
    c.view(turn=TURN[h])
    _mount(c, 10)
    c.add(box(6, 6, 26, 17, 1.6), YELLOW, 3, round=1.8)
    for x in (8.4, 13.2, 18, 22.8):
        c.flat(poly((x, 13), (x + 2.2, 13), (x + .8, 16), (x - 1.4, 16)), GUN[1])
    c.add(box(13, 7.6, 19, 11.4, .6), TEAL, 1, round=.8)
    c.flat(box(14, 8.6, 18, 10.4), on(TEAL[4]))
    c.add(box(10, 16, 22, 20, 1), GUN, 4, round=1.4)
    c.add(poly((10.6, 20), (21.4, 20), (16, 31.6)), STEEL, 4, round=3)
    for i in range(3):
        y, w = 21.6 + i * 3, 4.4 - i * 1.35
        c.flat(line(16 - w, y, 16 + w - .4, y + 1.9, .6), STEEL[1])
    c.view()
    c.view(turn=TURN[h])
    c.flat(box(14, 8.6, 18, 9), on(TEAL[6])).flat(box(14.4, 9.6, 16.4, 9.9), on(WHITE[5]))
    for x, y in ((7.4, 7.6), (24.6, 7.6), (7.4, 11), (24.6, 11)):
        c.flat(circle(x, y, .55), YELLOW[1])
    for x in range(11, 22, 2):
        c.flat(box(x, 17.4, x + .6, 18.8), GUN[1])
    c.flat(line(12.6, 21.4, 15.4, 28.6, .3), STEEL[6])
    c.view()


def turret_base(c):
    """A plate on the wall that the head turns on."""
    c.rect(0, 0, 32, 32, HULL[0])
    c.add(box(0, 0, 32, 32, 2), HULL, 3, round=2)
    c.add(circle(16, 16, 11.4), GUN, 3, round=1.6)
    c.add(circle(16, 16, 8.6), GUN, 2, round=1.2)
    for x, y in ((3, 3), (28, 3), (3, 28), (28, 28)):
        c.dot(STEEL[5], (x, y))
    for a in range(0, 360, 45):
        c.flat(turned(box(15.4, 5.4, 16.6, 6.8), 16, 16, a), YELLOW[3])
    screws(c, HULL, (2.5, 2.5), (28.5, 2.5), (2.5, 28.5), (28.5, 28.5))
    for a in range(0, 360, 15):
        c.flat(turned(line(16, 7.8, 16, 8.4, .25), 16, 16, a), GUN[5])
    for i in (10, 20):
        c.rect(i, 1.5, 2, .5, HULL[1]).rect(i, 30, 2, .5, HULL[1])


def turret_head(c, turn=0):
    """The head, pointing east."""
    c.view(turn=turn)
    for y in (12, 20):
        c.add(box(16, y - 1.8, 29, y + 1.8, .6), STEEL, 4, round=1.7)
        c.add(box(26.4, y - 2.4, 30, y + 2.4, .6), GUN, 4, round=1.2)
    c.add(poly((6, 10.6), (10, 7.6), (17, 8.6), (19.6, 16), (17, 23.4), (10, 24.4), (6, 21.4)), RED, 3, round=3)
    c.add(box(3.6, 12.6, 8, 19.4, 1), GUN, 3, round=1.2)
    c.add(circle(13, 16, 3), GUN, 2, round=1)
    c.flat(circle(13, 16, 1.7), RED[5])
    c.flat(circle(12.6, 15.4, .8), WHITE[6])
    c.view()
    c.view(turn=turn)
    for y in (12, 20):
        for x in (18.5, 20.5, 22.5):
            c.flat(line(x, y - 1.5, x, y + 1.5, .3), STEEL[1])
        c.flat(circle(29, y, .8), INK)
    c.flat(curve((8, 11), (12, 8.8), (16, 9.6), .35), RED[6]).flat(line(16.8, 13, 18, 16, .3), RED[1]).flat(line(18, 16, 16.8, 19, .3), RED[1])
    for y in (14, 16, 18):
        c.flat(box(4.4, y - .3, 7, y + .2), GUN[1])
    c.view()


def laser_turret(c, h):
    turret_base(c)
    head = Canvas()
    turret_head(head, {"s": 90, "n": -90, "e": 0}[h])
    c.over(head.outline())


def engine(c, h):
    """A bell nozzle under its pumps."""
    c.view(turn=TURN[h])
    _mount(c, 11)
    c.add(box(6, 4, 26, 13, 1.8), STEEL, 4, round=2)
    c.add(box(11.4, 5.4, 20.6, 11.4, 1), ORANGE, 3, round=1.2)
    for x in (8.6, 23.4):
        c.add(circle(x, 8.6, 1.9), GUN, 3, round=1.2)
    c.add(box(11, 12, 21, 16, .8), GUN, 4, round=1.4)
    for x in (9, 23):
        c.add(line(x, 11, x + (2.4 if x < 16 else -2.4), 17.4, .8), ORANGE, 4, round=.6)
    c.add(poly((12, 15.4), (20, 15.4), (25.4, 28.4), (6.6, 28.4)), GUN, 5, round=3)
    for y, w in ((19, 5.4), (22.6, 6.9)):
        c.flat(line(16 - w, y, 16 + w, y, .5), GUN[1])
    c.add(ellipse(16, 28.2, 9.6, 2.6), GUN, 3, round=1)
    c.flat(ellipse(16, 28.4, 7.4, 1.6), on(BLUE[5]))
    c.view()
    c.view(turn=TURN[h])
    for x in (13, 15, 17, 19):
        c.flat(box(x - .3, 6.4, x + .2, 10.4), ORANGE[1])
    for x in (8.6, 23.4):
        c.flat(circle(x, 8.6, .8), GUN[1]).flat(circle(x - .3, 8.2, .35), GUN[6])
    for d in (-4, -2, 0, 2, 4):
        c.flat(line(16 + d * .8, 16.6, 16 + d * 1.7, 26, .22), GUN[3], only=True)
    c.flat(ellipse(16, 28.4, 4.4, .9), on(BLUE[6]))
    c.view()


def ship_frame(c):
    """A new ship's first piece: girders round its airlock."""
    for x, y in ((2, 2), (22, 2), (2, 22), (22, 22)):
        c.add(box(x, y, x + 8, y + 8, 1), STEEL, 4, round=1.4)
        c.flat(circle(x + 4, y + 4, 1), GUN[1])
    for a, b in (((10, 6), (22, 6)), ((10, 26), (22, 26)), ((6, 10), (6, 22)), ((26, 10), (26, 22))):
        c.add(line(*a, *b, 1.7), STEEL, 4, round=1)
    c.add(box(9.4, 9.4, 22.6, 22.6, 1.6), ORANGE, 3, round=1.6)
    c.add(box(12, 12, 20, 20, 1), GUN, 3, round=1.2)
    c.flat(box(14.6, 13.4, 17.4, 18.6), YELLOW[4])
    c.flat(box(13.4, 14.6, 18.6, 17.4), YELLOW[4])
    for x, y in ((2, 2), (22, 2), (2, 22), (22, 22)):
        screws(c, STEEL, (x + 1, y + 1), (x + 6, y + 1), (x + 1, y + 6), (x + 6, y + 6))
        c.pin(GUN[5], (x + 3.5, y + 3.5))
    for i in (13, 15.5, 18):
        for y in (5, 25):
            c.flat(line(i, y, i + 1, y + 2, .3), STEEL[1])
            c.flat(line(y, i, y + 2, i + 1, .3), STEEL[1])
    c.rect(11, 10.5, 10, .5, ORANGE[6])
    screws(c, ORANGE, (10.2, 10.2), (20.8, 10.2), (10.2, 20.8), (20.8, 20.8))
    c.rect(15, 14, .5, 4, YELLOW[6])
