"""For the dead, and for throwing things out: the morgue's drawers and slab,
the incinerator, the chute in the hull."""
from kit import *

from .furniture import TURN
from .ground import front, wall
from .machines import cabinet, feet, vents


def morgue_drawers(c, h, out=False):
    """Three drawers of cold steel one over the other, the top one `out`."""
    c.add(box(3, 1, 29, 9, 1.4), STEEL, 4, round=1.2)
    c.add(box(3, 6, 29, 31, 1), STEEL, 3, round=1.4)
    c.rect(5, 3, 22, .5, STEEL[6])
    if h == "s":
        for i, y in enumerate((8, 15.5, 23)):
            dark = out and i == 0
            c.rect(5, y, 22, 6.5, STEEL[1])
            c.rect(5.5, y + .5, 21, 5.5, INK if dark else STEEL[2])
            if dark:
                continue
            c.rect(6, y + 1, 20, 4.5, STEEL[4]).rect(6, y + 1, 20, .5, STEEL[6]).rect(6, y + 5, 20, .5, STEEL[2])
            c.rect(12, y + 2.5, 8, 1.5, GUN[2]).rect(12, y + 2.5, 8, .5, GUN[5])
            c.rect(7.5, y + 2, 3, 2, WHITE[5]).rect(8, y + 2.5, 2, .5, GUN[2])
            c.dot(on(TEAL[4]), (23, y + 2))
        if out:
            # The tray, pulled out over the floor.
            c.add(box(6, 10, 26, 31.6, 1), STEEL, 4, round=1.2)
            c.add(box(7.6, 11.6, 24.4, 30, .8), STEEL, 2, round=1)
            c.rect(6, 29.5, 20, 2, STEEL[3]).rect(6, 29.5, 20, .5, STEEL[6]).rect(12, 30.4, 8, .5, GUN[2])
            c.dot(on(ORANGE[4]), (23, 9))
    elif h == "n":
        c.add(box(6, 11, 26, 28, .8), STEEL, 2, round=1)
        vents(c, 8, 13, 16, 4, GUN)
        screws(c, STEEL, (6.5, 12), (24.5, 12), (6.5, 26), (24.5, 26), base=2)
        # The cold runs through it.
        c.add(line(11, 22, 11, 30, 1), TEAL, 3, round=.9)
        c.add(line(21, 22, 21, 30, 1), TEAL, 3, round=.9)
    else:
        c.rect(25, 8, .5, 22, STEEL[1])
        for i, y in enumerate((8, 15.5, 23)):
            c.rect(26, y, 2.5, 6.5, INK if out and i == 0 else STEEL[5]).rect(28, y + 2, .5, 2.5, GUN[2])
        if out:
            c.add(box(20, 9, 31.6, 13.4, .8), STEEL, 4, round=1)
            c.rect(20, 10, 10, 1.4, STEEL[2])
        c.rect(6, 12, 15, 14, STEEL[2]).rect(6, 12, 15, .5, STEEL[1]).rect(6, 25.5, 15, .5, STEEL[5])
        ribs(c, 8, 14, 10, 4, STEEL, 2, 2.6)


def morgue_slab(c, h):
    """A steel table with a rim, a drain and a block for the head."""
    c.view(turn=TURN[h])
    c.add(box(10, 25, 22, 31, 1), GUN, 3, round=1.2)
    c.add(box(7, 2, 25, 29, 2), STEEL, 5, round=1.4)
    c.flat(box(9, 4, 23, 27, 1.4), STEEL[3])
    c.flat(box(9.6, 4.6, 22.4, 26.4, 1), STEEL[4])
    c.add(box(12, 5, 20, 8.4, 1), GUN, 4, round=1)
    for x in (12, 16, 20):
        c.flat(line(x, 11, 16 + (x - 16) * .2, 23, .3), STEEL[2])
    c.flat(circle(16, 24, 1.3), GUN[1]).flat(circle(16, 24, .7), INK)
    c.flat(box(9, 4, 9.6, 27), STEEL[6])
    c.view()


def incinerator(c, h, lit=False):
    """A squat furnace of black iron with a round door and a flue."""
    c.add(box(19, 0, 27, 11, 1.6), GUN, 3, round=1.6)
    c.flat(ellipse(23, 2.6, 2.4, 1.2), on(ORANGE[3]) if lit else INK)
    cabinet(c, GUN, x0=3, x1=29, y0=5, yt=11, base=3)
    c.rect(3, 10, 26, 1, GUN[1])
    hot, warm, dim = (on(YELLOW[5]), on(ORANGE[4]), on(ORANGE[2])) if lit else (INK, INK, INK)
    if h == "s":
        c.add(circle(14, 20, 8), GUN, 4, round=1.6)
        c.flat(circle(14, 20, 5.6), GUN[1])
        c.flat(circle(14, 20, 4.8), dim)
        c.flat(both(ellipse(14, 24, 4.8, 4.6), circle(14, 20, 4.8)), warm)
        c.flat(both(ellipse(14, 24.6, 3, 3.4), circle(14, 20, 4.8)), hot)
        c.rect(9.4, 19.6, 9.2, .5, GUN[4]).rect(13.6, 15.4, .5, 9.2, GUN[4])
        for a in range(0, 360, 60):
            c.flat(turned(circle(14, 13.2, .5), 14, 20, a), GUN[6])
        c.add(box(21.4, 18.6, 24, 21.4, .6), RED, 3, round=.8)
        c.rect(25, 13, 2, 1, on(RED[5]) if lit else on(GREEN[4]))
        # A warning stripe.
        for x in range(4, 28, 4):
            c.rect(x, 27.5, 2, 1, YELLOW[3])
    elif h == "n":
        c.add(line(23, 10, 23, 28, 2.6), GUN, 4, round=2)
        c.rect(6, 14, 11, 12, GUN[1]).rect(6, 14, 11, .5, GUN[0]).rect(6, 25.5, 11, .5, GUN[5])
        vents(c, 7, 16, 9, 4, GUN)
        for y in (15, 24):
            c.rect(20, y, 6, .5, GUN[6])
    else:
        c.add(line(10, 12, 10, 28, 2), ORANGE, 2, round=1.8)
        c.rect(25, 13, .5, 15, GUN[1]).rect(26.5, 15, 2, 9, warm if lit else GUN[1]).rect(26.5, 18, 2, 4, hot)
        for y in (14, 20, 26):
            c.rect(14, y, 9, .5, GUN[5])
        screws(c, GUN, (14, 16), (22, 16), (14, 23), (22, 23))
    feet(c)


def ejection_chute(c, h, lit=False):
    """A round hatch let into the hull, a lamp over it: its front in the
    room, a ribbed tube to space behind."""
    lamp = on(RED[5]) if lit else on(YELLOW[4])
    if h == "s":
        c.over(wall(10))
        front(c, 10)
        c.add(circle(16, 18, 12.4), HULL, 4, round=2)
        c.add(circle(16, 18, 9.8), STEEL, 4, round=1.6)
        c.flat(circle(16, 18, 7.6), GUN[1])
        c.add(circle(16, 18, 6.8), STEEL, 3, round=1.4)
        for a in range(0, 360, 45):
            c.flat(turned(circle(16, 9.2, .7), 16, 18, a), YELLOW[3] if a % 90 else GUN[2])
        c.add(line(12, 18, 20, 18, 1), YELLOW, 3, round=.9)
        c.add(line(16, 14, 16, 22, 1), YELLOW, 3, round=.9)
        c.add(circle(16, 18, 1.8), GUN, 4, round=1)
        c.rect(13, 2, 6, 2, GUN[1]).rect(13.5, 2.5, 5, 1, lamp)
    elif h == "n":
        c.over(wall(10))
        front(c, 10)
        c.add(circle(16, 19, 11), GUN, 4, round=2)
        c.flat(circle(16, 19, 8), INK)
        for r in (6.6, 4.6):
            c.flat(ring(16, 19, r, .5), lamp if lit else GUN[3])
        for a in (45, 135, 225, 315):
            c.flat(turned(box(15.2, 8.6, 16.8, 11.4), 16, 19, a), YELLOW[3])
    else:
        c.over(wall(5))
        c.add(box(20, 4, 31, 28, 3), HULL, 4, round=2)
        c.add(box(25, 7, 31.4, 25, 2.4), STEEL, 4, round=1.6)
        c.rect(28.5, 9, 1, 14, YELLOW[3]).rect(28.5, 9, .5, 14, YELLOW[5])
        c.add(box(0, 6, 7, 26, 2), GUN, 3, round=2)
        for x in (1.5, 3.5, 5.5):
            c.rect(x, 7, .5, 18, GUN[1])
        c.rect(22, 14, 1.5, 4, lamp)
