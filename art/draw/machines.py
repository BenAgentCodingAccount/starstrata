"""Machines: cabinets on the deck. Facing south shows the front, facing
north the back, facing east the side with the front on the right edge."""
from random import Random

from kit import *


def cabinet(c, ramp, x0=3, x1=29, y0=3, yt=11, y1=29, base=3):
    """The body: its top, lit, above the side towards us."""
    c.add(box(x0, y0, x1, yt + 3, 1.6), ramp, base + 1, round=1.2)
    c.add(box(x0, yt, x1, y1, 1), ramp, base, round=1.3)
    # A lip along the top, and screws where the panels meet.
    c.rect(x0 + 2, y0 + 2, x1 - x0 - 4, .5, ramp[min(6, base + 2)])
    screws(c, ramp, (x0 + 1, yt + 1.5), (x1 - 2, yt + 1.5), (x0 + 1, y1 - 2), (x1 - 2, y1 - 2), base=base)
    return c


def screen(c, x, y, w, h, rows=(), key=None, back=None):
    """A glass panel let into something, with what it shows lit."""
    c.rect(x - 1, y - 1, w + 2, h + 2, GUN[3]).rect(x - 1, y - 1, w + 2, .5, GUN[1]).rect(x - .5, y - .5, w + 1, h + 1, INK)
    c.rect(x, y, w, h, back or on(TEAL[1]))
    if rows:
        c.rows(x, y, rows, key)


def vents(c, x, y, w, n, ramp, step=2):
    for i in range(n):
        c.rect(x, y + i * step, w, .5, ramp[0]).rect(x, y + i * step + .5, w, .5, ramp[1]).rect(x, y + i * step + 1, w, .5, ramp[4])


def feet(c, x0=5, x1=27, y=29):
    c.rect(x0, y, 3, 1, INK).rect(x1 - 3, y, 3, 1, INK)


T = {"g": on(GREEN[5]), "t": on(TEAL[5]), "T": on(TEAL[3]), "b": on(BLUE[5]), "w": on(WHITE[6]),
     "y": on(YELLOW[4]), "o": on(ORANGE[4]), "r": on(RED[4])}


def machine(c, h, lit=True):
    cabinet(c, BLUE, base=2)
    if h == "s":
        if lit:
            screen(c, 6, 14, 13, 7, [".............", ".tt.......t..", "...t..t..t.t.", "....tt.tt...t",
                                      ".............", ".TTTTTT.TTT..", "............."], T)
            c.dot(on(GREEN[5]), (23, 14)).dot(on(YELLOW[4]), (25, 14))
        else:
            screen(c, 6, 14, 13, 7, back=GUN[1])
            c.dot(GUN[2], (23, 14), (25, 14))
        c.rect(22, 17, 5, 1, BLUE[1]).rect(22, 19, 5, 1, BLUE[1])
        vents(c, 6, 24, 20, 2, BLUE)
    elif h == "n":
        c.add(box(6, 14, 14, 26, .6), BLUE, 1, round=1)
        vents(c, 7, 16, 6, 5, GUN)
        c.add(line(19, 5, 19, 20, 1.6), STEEL, 4, round=1.4)
        c.add(line(24, 5, 24, 25, 1.6), STEEL, 4, round=1.4)
        c.rect(17, 14, 9, 1, STEEL[2])
        c.rect(5, 5, 9, 2, on(TEAL[3]) if lit else GUN[1])
    else:
        vents(c, 6, 15, 9, 5, BLUE)
        c.rect(24, 12, 1, 16, BLUE[0])
        c.rect(26, 14, 2, 7, on(TEAL[4]) if lit else GUN[1])
        c.dot(on(GREEN[5]) if lit else GUN[2], (26, 24))
        c.rect(17, 14, 5, 4, BLUE[1]).rect(18, 15, 3, 2, YELLOW[3])
    feet(c)
    if h == "s":
        ribs(c, 7, 6, 0, 6, BLUE, 2, 1.5, 3)
        c.rect(18.5, 6, 7.5, 3, BLUE[1]).rect(18.5, 6, 7.5, .5, BLUE[0])
        c.rect(19.5, 7, 3, .5, YELLOW[4]).rect(19.5, 8, 4.5, .5, WHITE[4])
        c.rect(6, 14, 13, .5, GUN[0])
        if lit:
            c.rect(6.5, 20, 3, .5, on(GREEN[5])).rect(15, 20, 3, .5, on(YELLOW[4])).pin(on(WHITE[6]), (18, 15))
            for x in (8.5, 11, 13.5, 16):
                c.pin(on(TEAL[3]), (x, 15), (x, 17), (x, 19))
        for j in range(2):
            for i in range(3):
                c.rect(21.5 + i * 2, 17 + j * 2, 1.5, 1.5, GUN[4]).rect(21.5 + i * 2, 17 + j * 2, 1.5, .5, GUN[6])
        c.rect(25.5, 19, 1.5, 1.5, RED[3]).rect(25.5, 19, 1.5, .5, RED[5])
        c.rect(21, 24, 5, 3, BLUE[1]).rect(21, 24, 5, .5, BLUE[0]).rect(21, 26.5, 5, .5, BLUE[4]).rect(22, 25, 3, .5, STEEL[5])
    elif h == "n":
        for y in (6, 11, 17, 21):
            c.rect(17, y, 9.5, 1, STEEL[2]).rect(17, y, 9.5, .5, STEEL[5])
        c.rect(6.5, 5.5, 6, .5, on(TEAL[5]) if lit else GUN[2])
        text(c, 7, 9, BLUE[4], 6)
        screws(c, BLUE, (6.5, 14.5), (12.5, 14.5), (6.5, 24.5), (12.5, 24.5))
    else:
        ribs(c, 6, 6, 0, 8, BLUE, 2, 1.5, 3)
        ribs(c, 6, 25, 9, 2, BLUE)
        c.rect(18, 15.5, 3, .5, YELLOW[5]).rect(17, 20, 5, 5, BLUE[1]).rect(17, 24.5, 5, .5, BLUE[4]).rect(18, 21, 3, .5, STEEL[5])
        if lit:
            c.rect(26.5, 15, .5, 5, on(TEAL[6]))


def helm(c, h):
    """The pilot's desk: a bank of screens over a yoke."""
    if h == "s":
        c.add(box(2, 3, 30, 17, 2), GUN, 3, round=1.6)
        screen(c, 4, 6, 7, 7, [".......", "..bbb..", ".b...b.", ".b.w.b.", ".b...b.", "..bbb..", "......."], T, on(BLUE[1]))
        screen(c, 13, 6, 6, 7, ["......", ".gg...", "...g..", ".g..g.", "..gg..", "......"], T, on(GREEN[1]))
        screen(c, 21, 6, 7, 7, [".......", ".oo.o..", ".oo.oo.", ".oo.oo.", ".oooooo", "......."], T, on(ORANGE[0]))
        c.add(poly((3, 17), (29, 17), (31, 26), (1, 26)), STEEL, 3, round=1.4)
        c.add(box(1, 25, 31, 29.4, 1), GUN, 3, round=1.2)
        c.add(cut(ellipse(16, 21.4, 5, 3.6), ellipse(16, 20.6, 3, 1.9)), GUN, 4, round=1)
        for i, k in enumerate((RED, YELLOW, GREEN)):
            c.rect(5 + i * 2, 20, 1, 2, k[4])
        c.rect(23, 19, 5, 1, GUN[1]).rect(23, 21, 5, 1, GUN[1]).dot(on(TEAL[5]), (24, 23), (26, 23))
    elif h == "n":
        c.add(box(1, 3, 31, 10, 1.6), STEEL, 4, round=1.2)
        c.add(box(2, 8, 30, 29, 1.6), GUN, 3, round=1.6)
        c.rect(5, 4, 22, 1, on(BLUE[4]))
        for x in (5, 17):
            c.add(box(x, 12, x + 10, 24, .6), GUN, 2, round=1)
            vents(c, x + 2, 14, 6, 4, GUN)
        c.add(line(16, 24, 16, 29, 1.4), YELLOW, 3, round=1)
    else:
        c.add(poly((14, 12), (30, 17), (30, 24), (14, 24)), STEEL, 4, round=1.4)
        c.add(box(3, 3, 16, 24, 1.6), GUN, 3, round=1.6)
        c.rect(14, 6, 2, 13, on(BLUE[4])).rect(14, 11, 2, 1, GUN[1])
        c.add(box(3, 23, 30, 29.4, 1), GUN, 3, round=1.2)
        vents(c, 5, 9, 6, 5, GUN)
        c.add(line(22, 18, 23, 12.6, 1), GUN, 4, round=.8)
        c.add(line(20.6, 12, 25.4, 13, 1.2), GUN, 4, round=1)
        c.dot(on(RED[4]), (27, 20)).dot(on(TEAL[5]), (25, 20))
    if h == "s":
        c.rect(3, 4, 26, .5, GUN[5])
        for x, w in ((4, 7), (13, 6), (21, 7)):
            c.rect(x, 6, w, .5, on(WHITE[2])).rect(x, 13.5, w, .5, GUN[5])
        for x in range(4, 28, 2):
            c.rect(x, 26.5, 1, 1, GUN[5] if x % 6 else on(YELLOW[4])).pin(GUN[1], (x + .5, 27))
        c.rect(15.5, 20.5, 1, 1, STEEL[5]).rect(12, 21, 1, .5, STEEL[5]).rect(19, 21, 1, .5, STEEL[5])
        for x in (5, 7, 9):
            c.rect(x, 20, 1, .5, WHITE[6]).rect(x, 22, 1, .5, INK)
        text(c, 23, 19, STEEL[5], 4, 0, 3)
        screws(c, STEEL, (3, 24), (28, 24))
    elif h == "n":
        c.rect(5, 4.5, 22, .5, on(BLUE[6]))
        ribs(c, 6, 6.5, 0, 14, STEEL, 4, 1.5, 1.5)
        for x in (5, 17):
            screws(c, GUN, (x + .5, 12.5), (x + 8.5, 12.5), (x + .5, 22.5), (x + 8.5, 22.5))
        threads(c, 16, 25, 16, 28, 1.3, 3, YELLOW[1])
    else:
        ribs(c, 5, 18, 6, 3, GUN)
        c.rect(14, 6, .5, 13, on(BLUE[6]))
        for x in range(5, 28, 3):
            c.rect(x, 25.5, 1.5, 1, GUN[5]).rect(x, 26.5, 1.5, .5, GUN[1])
        screws(c, STEEL, (16, 22), (28, 22))


def sensor_console(c, h, lit=True):
    """A round scope with a sweep across it."""
    if h == "s":
        c.add(box(3, 3, 29, 21, 2), GUN, 4, round=1.6)
        c.add(circle(12.5, 12, 7.4), INKR, 0, round=0)
        c.flat(circle(12.5, 12, 6.6), on(GREEN[0]) if lit else GUN[1])
        if lit:
            c.flat(ring(12.5, 12, 5.6, .9), on(GREEN[2]))
            c.flat(ring(12.5, 12, 2.6, .8), on(GREEN[2]))
            c.flat(poly((12.5, 12), (18, 8), (15.4, 5.6)), on(GREEN[3]))
            c.flat(line(12.5, 12, 17, 7.6, .55), on(GREEN[6]))
            c.dot(on(YELLOW[5]), (9, 14), (15, 15), (10, 8))
        for i in range(4):
            c.rect(22, 6 + i * 3, 5, 2, on((GREEN, GREEN, ORANGE, GREEN)[i][4 - i % 2]) if lit else GUN[1])
        c.add(poly((4, 21), (28, 21), (30, 27), (2, 27)), STEEL, 3, round=1.2)
        c.add(box(2, 26, 30, 29.4, 1), GUN, 3, round=1)
        for x in range(6, 26, 3):
            c.rect(x, 23, 2, 1, GUN[1]).rect(x - 1, 25, 2, 1, GUN[1])
    elif h == "n":
        c.add(box(2, 3, 30, 10, 1.6), GUN, 5, round=1.2)
        c.add(box(3, 8, 29, 29, 1.6), GUN, 4, round=1.6)
        c.rect(6, 4, 12, 1, on(GREEN[4]) if lit else GUN[2])
        c.add(circle(12.5, 17, 6), GUN, 3, round=1.4)
        c.add(circle(12.5, 17, 3), GUN, 2, round=1)
        vents(c, 21, 13, 6, 6, GUN)
    else:
        c.add(poly((14, 14), (30, 19), (30, 25), (14, 25)), STEEL, 4, round=1.4)
        c.add(box(3, 3, 16, 25, 1.6), GUN, 4, round=1.6)
        c.rect(14, 6, 2, 13, on(GREEN[4]) if lit else GUN[1])
        c.add(box(3, 24, 30, 29.4, 1), GUN, 3, round=1.2)
        vents(c, 5, 10, 6, 5, GUN)
        c.dot(GUN[1], (20, 19), (22, 20), (24, 20), (26, 21), (21, 22), (24, 23))
    if h == "s":
        if lit:
            c.flat(ring(12.5, 12, 4.1, .4), on(GREEN[2])).rect(6.5, 12, 12, .5, on(GREEN[2])).rect(12.5, 6, .5, 12, on(GREEN[2]))
            c.pin(on(WHITE[6]), (9, 14), (15.5, 15), (10.5, 8))
            for i in range(4):
                c.rect(22, 6 + i * 3, 5, .5, on(GREEN[6]))
        c.rect(5, 4, 22, .5, GUN[6])
        for x in range(6, 26, 3):
            c.rect(x, 22.5, 2, .5, GUN[5]).rect(x - 1, 24.5, 2, .5, GUN[5])
        screws(c, GUN, (4, 18.5), (27, 18.5))
        c.rect(4, 27.5, 9, .5, GUN[1]).rect(20, 27.5, 7, .5, GUN[1])
    elif h == "n":
        ribs(c, 21, 25, 6, 2, GUN, 4)
        for a in range(0, 360, 60):
            c.flat(turned(circle(12.5, 12.4, .5), 12.5, 17, a), GUN[1])
        c.add(curve((12.5, 18), (13, 24), (17, 29), .7), YELLOW, 3, round=.6)
        screws(c, GUN, (4, 10), (27, 10), (4, 26.5), (27, 26.5))
        text(c, 20, 5, GUN[1], 7, 4)
    else:
        ribs(c, 5, 20, 6, 3, GUN)
        screws(c, GUN, (4.5, 4.5), (12.5, 4.5))
        c.rect(5, 26, 22, .5, GUN[1]).rect(5, 26.5, 22, .5, GUN[5])
        if lit:
            c.rect(14, 6, .5, 13, on(GREEN[6]))


INKR = [INK] * 7


def battery(c, h):
    """A rack of cells."""
    cabinet(c, GUN, base=4)
    if h == "e":
        for y in (14, 19, 24):
            c.rect(5, y, 18, 3, GUN[1]).rect(5, y, 18, 1, GUN[0])
            for x in range(6, 22, 4):
                c.rect(x, y + 1, 3, 1, on(GREEN[4]))
        c.rect(26, 13, 2, 14, YELLOW[3]).rect(26, 13, 2, 1, YELLOW[5])
    else:
        for x in (5, 11, 17, 23):
            c.rect(x - 1, 13, 6, 14, GUN[0])
            c.rect(x, 14, 4, 12, GUN[2]).rect(x, 14, 1, 12, GUN[4])
            if h == "s":
                for y in range(16, 26, 2):
                    c.rect(x + 1, y, 2, 1, on(GREEN[5 if y > 17 else 3]))
            else:
                c.rect(x + 1, 15, 2, 2, ORANGE[4])
                c.rect(x + 1, 24, 2, 1, STEEL[4])
        if h == "n":
            c.add(line(6, 20, 26, 20, 1.3), YELLOW, 3, round=1)
    c.add(line(7, 6.6, 12, 6.6, 1.3), RED, 3, round=1)
    c.add(line(20, 6.6, 25, 6.6, 1.3), BLUE, 3, round=1)
    feet(c)
    if h == "e":
        for y in (14, 19, 24):
            c.rect(5, y + 3, 18, .5, GUN[5])
            for x in range(6, 22, 4):
                c.rect(x, y + 1, 3, .5, on(GREEN[6]))
        c.rect(26, 16, 2, .5, YELLOW[1]).rect(26, 21, 2, .5, YELLOW[1])
    else:
        for x in (5, 11, 17, 23):
            c.rect(x + 1, 14, 2, 1, STEEL[4]).rect(x + 1, 14, 2, .5, STEEL[6]).rect(x + 3.5, 14, .5, 12, GUN[1])
            if h == "s":
                for y in range(16, 26, 2):
                    c.rect(x + 1, y, 1, .5, on(GREEN[6]))
            else:
                text(c, x + 1, 18, WHITE[4], 2, 1.5, 2)
        if h == "n":
            threads(c, 7, 20, 25, 20, 1.2, 7, YELLOW[1])
    c.rect(13, 6, 6, 1.5, GUN[2]).rect(13, 6, 6, .5, GUN[1])
    for x, r in ((7, RED), (11.5, RED), (20, BLUE), (24.5, BLUE)):
        c.rect(x - .5, 5.5, 1, 2, STEEL[5]).rect(x - .5, 7, 1, .5, STEEL[2])


def _way(c, h):
    """Draw as for what flows south, turned to `h`."""
    c.view(turn={"s": 0, "n": 180, "e": -90}[h])


def _ends(c):
    """The pipe through a fitting, up and down the tile, with its collars."""
    c.add(box(12, 1, 20, 31, 1), STEEL, 3, round=3)
    for y in (2, 26):
        c.add(box(10, y, 22, y + 4, 1), GUN, 5, round=1.4)
        c.rect(10.5, y + 1, 11, .5, GUN[6]).rect(10.5, y + 3, 11, .5, GUN[2])
        screws(c, GUN, (11, y + 1.5), (20, y + 1.5), base=5)


def gas_pump(c, h):
    """A motor on a pipe, an arrow showing which way it pushes."""
    _way(c, h)
    _ends(c)
    c.add(circle(16, 15.5, 9), GUN, 4, round=2)
    c.add(circle(16, 15.5, 6.6), ORANGE, 3, round=1.6)
    c.flat(poly((11.6, 13), (20.4, 13), (16, 20)), WHITE[5])
    c.flat(box(14.6, 10, 17.4, 14), WHITE[5])
    c.add(box(23, 11, 28, 20, 1), GUN, 3, round=1.4)
    for a in range(0, 360, 45):
        c.flat(turned(circle(16, 7.6, .55), 16, 15.5, a + 22), GUN[1])
    c.flat(poly((12.8, 13.5), (15, 13.5), (15.4, 17.4)), WHITE[6])
    ribs(c, 24, 13, 3, 5, GUN)
    c.view()
    c.dot(on(GREEN[5]), (16, 6))


def gas_filter(c, h):
    """A pump's housing round a pleated cartridge."""
    _way(c, h)
    _ends(c)
    c.add(box(7, 8, 25, 23, 2.4), GUN, 4, round=2)
    c.add(box(9.6, 10, 22.4, 21, 1), PURPLE, 3, round=1)
    for x in range(11, 22, 3):
        c.rect(x, 11, 1, 9, PURPLE[1]).rect(x + 1, 11, 1, 9, PURPLE[5])
    c.flat(poly((13, 23.6), (19, 23.6), (16, 26.6)), WHITE[5])
    c.view()
    c.dot(on(GREEN[5]), (16, 6))
    _way(c, h)
    for x in range(11, 22, 3):
        c.rect(x + 1, 11, .5, 9, PURPLE[6]).rect(x + 2, 11, .5, 9, PURPLE[2])
    screws(c, GUN, (7.8, 9), (23.2, 9), (7.8, 21), (23.2, 21))
    c.view()


def _grille(c, h, ramp, lamp):
    """A grille in the deck with a coloured rim and a lamp."""
    c.add(box(4, 4, 28, 28, 3), ramp, 3, round=1.6)
    c.flat(box(7, 7, 25, 25, 2), INK)
    c.view(turn=90 if h == "e" else 0)
    for y in (9, 12, 15, 18, 21):
        c.flat(box(8, y, 24, y + 1), STEEL[5])
        c.flat(box(8, y + 1, 24, y + 2), STEEL[2])
    c.view()
    p = {"s": (15, 26), "n": (15, 5), "e": (26, 15)}[h]
    c.rect(p[0], p[1], 2, 1, lamp)
    c.view(turn=90 if h == "e" else 0)
    for x in (11.5, 20):
        c.rect(x, 8.5, .5, 14.5, STEEL[1])
    c.view()
    screws(c, ramp, (5, 5), (26, 5), (5, 26), (26, 26))
    c.rect(9, 4.5, 14, .5, ramp[5])


def air_vent(c, h):
    """Air comes out: a blue rim, arrows apart."""
    _grille(c, h, BLUE, on(GREEN[5]))
    for t in (0, 90, 180, 270):
        c.view(turn=t)
        c.flat(poly((12.6, 12.6), (19.4, 12.6), (16, 8.4)), BLUE[6])
        c.view()


def air_intake(c, h):
    """Stale air goes in: an orange rim, arrows together."""
    _grille(c, h, ORANGE, on(GREEN[5]))
    for t in (0, 90, 180, 270):
        c.view(turn=t)
        c.flat(poly((12.6, 9), (19.4, 9), (16, 13.2)), ORANGE[5])
        c.view()


def air_supply(c, h):
    """A cabinet with a green tank of algae behind glass: stale air in at
    its back, by the orange pipe, clean air out in front, by the blue."""
    cabinet(c, STEEL, base=4)
    c.rect(6, 5, 20, 1, STEEL[2])
    if h == "s":
        c.rect(5, 13, 14, 14, INK).rect(6, 14, 12, 12, on(GREEN[2]))
        for x, y in ((7, 23), (9, 20), (12, 24), (14, 18), (16, 22), (10, 16), (15, 15)):
            c.rect(x, y, 2, 1, on(GREEN[5]))
        c.rect(6, 14, 1, 12, on(GREEN[4]))
        c.add(circle(23.6, 23, 3.6), BLUE, 4, round=1.4)
        c.add(circle(23.6, 23, 1.8), GUN, 1, round=1)
        c.rect(21, 14, 6, 1, on(BLUE[5])).rect(21, 16, 4, 1, on(TEAL[5]))
    elif h == "n":
        c.add(circle(9, 21, 4.6), ORANGE, 4, round=1.6)
        c.add(circle(9, 21, 2.4), GUN, 1, round=1)
        vents(c, 16, 14, 10, 6, STEEL)
    else:
        c.add(line(4, 21, 11, 21, 2.4), ORANGE, 3, round=2)
        c.add(line(21, 21, 29, 21, 2.4), BLUE, 4, round=2)
        c.rect(11, 14, 10, 12, INK).rect(12, 15, 8, 10, on(GREEN[2]))
        for x, y in ((13, 22), (16, 19), (18, 23), (14, 17)):
            c.rect(x, y, 2, 1, on(GREEN[5]))
    feet(c)
    if h == "s":
        c.rect(6.5, 14.5, .5, 11, on(GREEN[6])).pin(on(GREEN[6]), (9, 20), (12, 24), (14, 18), (10, 16), (16, 22))
        for x, y in ((8.5, 18), (13, 21.5), (11.5, 14.5), (16.5, 19.5)):
            c.pin(on(TEAL[6]), (x, y), (x + .5, y + 1))
        c.flat(ring(23.6, 23, 2.8, .4), BLUE[1])
        c.rect(5, 27, 14, .5, STEEL[6])
        text(c, 21, 18, STEEL[2], 5)
    elif h == "n":
        c.flat(ring(9, 21, 3.5, .4), ORANGE[1])
        ribs(c, 16, 14, 10, 6, STEEL, 3, 2)
    else:
        for x, r in ((5, ORANGE), (24, BLUE)):
            c.rect(x, 18.5, .5, 5, r[1]).rect(x + 2, 18.5, .5, 5, r[1])
        c.pin(on(GREEN[6]), (13, 22), (16, 19), (14, 17)).rect(12.5, 15.5, .5, 9, on(GREEN[4]))
    ribs(c, 7, 7, 0, 12, STEEL, 4, 1.5, 2)


def pipe_valve(c, h):
    """A hand wheel over a pipe."""
    _way(c, h)
    _ends(c)
    c.add(box(9, 11, 23, 21, 2), STEEL, 4, round=1.6)
    c.view()
    c.add(ring(16, 16, 7.6, 2.4), RED, 4, round=1.2)
    for a in (0, 120, 240):
        c.add(turned(box(15, 9, 17, 16), 16, 16, a), RED, 3, round=.8, sep=False)
    c.add(circle(16, 16, 2), GUN, 5, round=1)
    for a in (0, 120, 240):
        c.view(turn=a)
        c.flat(line(16, 10.4, 16, 13, .3), RED[6]).flat(circle(19.4, 9.6, .45), RED[1])
        c.view()
    c.flat(circle(16, 16, 1), GUN[2]).pin(GUN[6], (15.5, 15.5))
    screws(c, STEEL, (9.8, 12), (21.4, 19))


def gas_tank(c, h):
    """A fat upright bottle in a cradle, with a gauge on its front."""
    c.add(box(4, 22, 28, 30, 2), GUN, 3, round=1.4)
    c.add(box(6, 2, 26, 28, 9), TEAL, 4, round=7)
    c.rect(7, 10, 18, 2, WHITE[5]).rect(7, 22, 18, 1, TEAL[1])
    c.add(box(13, 1, 19, 5, 1), STEEL, 4, round=1.2)
    if h == "s":
        c.add(circle(16, 17, 4), STEEL, 4, round=1)
        c.flat(circle(16, 17, 3), WHITE[6])
        c.flat(line(16, 17, 17.6, 15.2, .5), RED[4])
    elif h == "e":
        c.add(box(23, 14, 28, 20, 1), STEEL, 4, round=1.2)
    feet(c, y=30)
    c.rect(7, 10, 18, .5, WHITE[6]).rect(7, 11.5, 18, .5, WHITE[2])
    text(c, 8.5, 25, TEAL[1], 5, 3)
    c.flat(curve((8.4, 19), (7.8, 10), (11.6, 5), .5), TEAL[6], only=True)
    threads(c, 14, 3, 18, 3, 1.4, 4, STEEL[2])
    if h == "s":
        for a in range(-120, 121, 40):
            c.flat(turned(circle(16, 14.4, .35), 16, 17, a), GUN[1])
        c.rect(20.5, 24, 3.5, 3, ORANGE[4]).rect(21.5, 25, 1.5, .5, INK).rect(22, 24.5, .5, 2, INK)
    elif h == "n":
        c.add(line(16, 12, 16, 27, 1), STEEL, 4, round=.8)
    screws(c, GUN, (5, 27.5), (26, 27.5))


def water_tank(c, h):
    """A squat see-through drum of water between two steel hoops."""
    c.add(box(4, 22, 28, 30, 2), GUN, 3, round=1.4)
    c.add(box(5, 3, 27, 28, 5), STEEL, 4, round=4)
    c.add(box(7, 7, 25, 25, 3), BLUE, 3, round=4)
    c.rect(8, 9, 16, 2, on(BLUE[5])).rect(9, 9, 5, 1, WHITE[6])
    for x, y in ((11, 20), (20, 16), (15, 14)):
        c.dot(BLUE[5], (x, y), (x, y - 1))
    c.rect(5, 12, 22, 1, STEEL[2]).rect(5, 22, 22, 1, STEEL[2])
    c.add(box(13, 1, 19, 5, 1), GREEN, 4, round=1.2)
    if h == "s":
        c.add(circle(16, 26, 2.4), GREEN, 4, round=1)
    elif h == "e":
        c.add(box(24, 22, 29, 26, 1), GREEN, 4, round=1.2)
    feet(c, y=30)
    for y in (12, 22):
        c.rect(5.5, y, 21, .5, STEEL[6])
        screws(c, STEEL, (6, y), (15.5, y), (25, y))
    c.rect(8, 9, 16, .5, on(BLUE[6])).flat(line(9, 14, 9, 21, .4), BLUE[5])
    for x, y in ((11, 20), (20, 16), (15, 14), (22, 20.5), (13, 17)):
        c.pin(WHITE[6], (x, y))
    for y in range(13, 22, 2):
        c.rect(22.5, y, 1.5, .5, WHITE[4])
    threads(c, 14, 3, 18, 3, 1.4, 4, GREEN[1])
    if h == "s":
        c.flat(circle(16, 26, 1), INK).pin(GREEN[6], (14.5, 24.5))


def water_melter(c, h):
    """A steel tub heaped with ice over an orange heater, with a green pipe
    out at its side."""
    c.add(box(2, 12, 30, 30, 1.8), STEEL, 3, round=1.6)
    c.add(box(4, 6, 28, 18, 2), GUN, 2, round=1.2)
    for x, y, r in ((9, 9, 4), (16, 7.4, 4.8), (23, 9.4, 4), (13, 12.4, 3.6), (20, 12.8, 3.8)):
        c.add(poly((x - r, y + r * .5), (x - r * .4, y - r), (x + r * .7, y - r * .8), (x + r, y + r * .6), (x, y + r)), BLUE, 5, round=1.2)
        c.dot(WHITE[6], (int(x) - 1, int(y) - 2))
    c.rect(3, 17, 26, 2, STEEL[4])
    if h == "n":
        c.rect(7, 22, 18, 1, STEEL[1]).rect(7, 25, 18, 1, STEEL[1])
    else:
        x = 7 if h == "s" else 12
        c.rect(x, 21, 12, 6, INK)
        for i in range(3):
            c.rect(x + 1, 22 + i * 2, 10, 1, on(ORANGE[5 - i % 2]))
        c.dot(on(GREEN[5]), (x + 15, 22), (x + 15, 23))
    c.add(box(26, 20, 31, 25, 1), GREEN, 4, round=1.2)
    feet(c, y=30)
    for x, y in ((8, 9.5), (15.5, 7), (23, 9), (13, 13), (20, 12)):
        c.flat(line(x - .5, y + 1.6, x + 1.4, y - .8, .3), BLUE[6]).flat(line(x + 1.4, y - .8, x + 2, y + 1.4, .3), BLUE[3])
    c.rect(3, 17, 26, .5, STEEL[6]).rect(3, 18.5, 26, .5, STEEL[2])
    screws(c, STEEL, (3.5, 20), (3.5, 27), (23.5, 27))
    if h != "n":
        for i in range(3):
            c.rect(9 if h == "s" else 14, 22 + i * 2, 6, .5, on(YELLOW[5]))
    c.rect(27, 21.5, .5, 2.5, GREEN[1]).rect(28.5, 21.5, .5, 2.5, GREEN[1])


def _post(c):
    """The short post signal controls stand on."""
    c.add(box(9, 24, 23, 29, 2), GUN, 3, round=1.4)
    c.add(box(13, 17, 19, 27, 1), STEEL, 3, round=1.4)
    c.rect(13.5, 20, 5, .5, STEEL[1]).rect(13.5, 22, 5, .5, STEEL[1])
    screws(c, GUN, (10, 26.5), (21, 26.5))


def signal_button(c):
    """A big red button on a post, in a striped collar."""
    _post(c)
    c.add(box(6, 6, 26, 20, 3), YELLOW, 4, round=1.8)
    for x in (8, 14, 20):
        c.flat(poly((x, 19), (x + 3, 19), (x + 6, 16.4), (x + 3, 16.4)), GUN[1])
    c.add(ellipse(16, 12, 6.4, 4.6), GUN, 1, round=1)
    c.add(ellipse(16, 11, 5, 3.6), RED, 4, round=2)
    c.flat(ellipse(14.4, 9.8, 1.6, .8), RED[6])
    screws(c, YELLOW, (7, 7), (24, 7))
    c.flat(ring(16, 11, 2.2, .35), RED[5], only=True).rect(9, 6.5, 14, .5, YELLOW[6])


def _lever(c, up):
    _post(c)
    c.add(box(6, 6, 26, 21, 2), STEEL, 4, round=1.6)
    c.rect(10, 10, 6, 8, INK).rect(11, 11, 4, 6, GUN[2])
    y = 8 if up else 19
    c.add(line(13, 14, 13, y, 1.6), STEEL, 5, round=1)
    c.add(circle(13, y, 2.4), RED, 4, round=1.4)
    lamp = on(GREEN[5]) if up else GREEN[1]
    c.rect(20, 11, 3, 3, INK).rect(20, 11, 2, 2, lamp)
    c.rect(20, 16, 3, 1, GUN[2])
    screws(c, STEEL, (6.8, 6.8), (24.2, 6.8), (6.8, 19), (24.2, 19))
    for i in range(4):
        c.rect(17, 10.5 + i * 2, 1.5, .5, STEEL[1])
    c.pin(RED[6], (12, y - 1)).rect(20, 18, 3, .5, STEEL[1]).rect(20, 11, 1, .5, on(WHITE[6]) if up else GREEN[3])


def signal_switch(c):
    """A lever down on a plate, its lamp dark."""
    _lever(c, False)


def signal_switch_on(c):
    """The lever up, its lamp lit."""
    _lever(c, True)


def logic_box(c, h):
    """A flat box in the deck with a chip under glass: numbers in at its
    back, by the dark end, out at its front, by the lit arrow."""
    c.add(box(5, 6, 27, 26, 2.4), GUN, 4, round=1.8)
    c.view(turn={"s": 0, "n": 180, "e": -90}[h])
    c.flat(box(8, 9, 24, 21, 1), TEAL[0])
    c.flat(box(12, 12, 20, 18, .6), INK)
    c.flat(box(13, 13, 19, 17, .4), GUN[3])
    for x in (13, 15.6, 18.2):
        c.flat(box(x, 9, x + .9, 12), YELLOW[4])
        c.flat(box(x, 18, x + .9, 21), YELLOW[4])
    c.flat(poly((13, 22), (19, 22), (16, 25)), on(GREEN[5]))
    c.view()
    c.view(turn={"s": 0, "n": 180, "e": -90}[h])
    for x, y in ((9.4, 11), (9.4, 13.4), (22, 11), (22, 16.4), (22, 13.6)):
        c.flat(line(x, y, 13 if x < 16 else 19, y, .28), TEAL[4], only=True).flat(circle(x, y, .5), YELLOW[5])
    c.flat(box(14, 14.2, 17, 14.8), GUN[5]).flat(box(14, 15.6, 16, 16.2), GUN[5])
    c.view()
    screws(c, GUN, (6.2, 7.2), (24.8, 7.2), (6.2, 23.8), (24.8, 23.8))


def signal_sensor(c):
    """A round eye behind a cage, with a little mast."""
    _post(c)
    c.add(line(24, 12, 24, 3, 1), STEEL, 4, round=.8)
    c.rect(23, 2, 2, 2, on(TEAL[5]))
    c.add(box(6, 6, 24, 21, 3), TEAL, 3, round=2)
    c.add(circle(15, 13.4, 5.6), GUN, 2, round=1.4)
    c.add(circle(15, 13.4, 3.8), GLASS, 3, round=2)
    c.flat(circle(13.8, 12.2, 1), WHITE[6])
    c.flat(ring(15, 13.4, 2.8, .4), GLASS[5]).pin(WHITE[6], (17, 15))
    for a in (45, 135, 225, 315):
        c.flat(turned(circle(15, 8.8, .5), 15, 13.4, a), GUN[5])
    ribs(c, 8, 18.8, 10, 1, TEAL)
    c.pin(on(TEAL[6]), (23, 2))


def recharger(c, h):
    """Two cradles, with a bar that fills."""
    c.add(box(6, 22, 26, 29, 1.4), GUN, 2, round=1.2)
    c.add(box(4, 6, 28, 14, 2), YELLOW, 4, round=1.2)
    c.add(box(4, 11, 28, 25, 1.4), GUN, 4, round=1.4)
    if h == "s":
        for x in (7, 17):
            c.rect(x, 13, 8, 6, GUN[0]).rect(x + 1, 14, 6, 4, GUN[1])
            c.rect(x + 2, 15, 4, 3, STEEL[3]).rect(x + 2, 15, 4, 1, STEEL[5])
        for i in range(7):
            c.rect(7 + i * 2 + (i > 3) * 2, 21, 1, 2, on(GREEN[5]) if i < 5 else GUN[1])
        for x in (7, 18):
            c.rect(x, 7, 7, 2, YELLOW[1])
    elif h == "n":
        vents(c, 8, 14, 16, 4, GUN)
        c.add(line(16, 20, 16, 29, 1.4), YELLOW, 3, round=1)
        c.rect(7, 7, 18, 1, on(GREEN[4]))
    else:
        c.rect(7, 14, 10, 6, GUN[2]).rect(7, 14, 10, 1, GUN[1])
        c.flat(poly((13, 14.6), (9.6, 17.4), (11.6, 17.4), (10.6, 19.6), (14.4, 16.6), (12.4, 16.6)), YELLOW[4])
        c.rect(25, 14, 2, 8, on(GREEN[4]))
        c.rect(19, 7, 5, 2, YELLOW[1])
    c.rect(5, 12, 22, .5, GUN[6])
    screws(c, GUN, (5, 23), (26, 23))
    if h == "s":
        for x in (7, 17):
            c.rect(x + 2, 13, .5, 1.5, YELLOW[5]).rect(x + 5.5, 13, .5, 1.5, YELLOW[5]).rect(x + 2.5, 16, 3, .5, on(GREEN[5]))
            c.rect(x, 18.5, 8, .5, GUN[6])
        c.rect(7, 7, 7, .5, YELLOW[0]).rect(18, 7, 7, .5, YELLOW[0])
        text(c, 9, 27, GUN[5], 5, 3)
    elif h == "n":
        threads(c, 16, 21, 16, 28, 1.3, 5, YELLOW[1])
        text(c, 7, 9.5, YELLOW[1], 8)
    else:
        for y in (15, 17, 19):
            c.rect(25, y + .5, 2, .5, on(GREEN[6]))
        ribs(c, 19, 15, 4, 4, GUN)


def oxygen_generator(c, h):
    """Two bottles and a fan."""
    cabinet(c, STEEL, base=4)
    if h == "s":
        c.add(circle(12, 20, 7), STEEL, 3, round=1)
        c.flat(circle(12, 20, 5.8), GUN[1])
        for a in range(0, 360, 60):
            c.add(turned(ellipse(12, 16.6, 1.4, 2.6), 12, 20, a), BLUE, 4, round=1.2, sep=False)
        c.add(circle(12, 20, 1.6), STEEL, 5, round=1)
        c.add(box(21, 13, 27, 27, 2.6), BLUE, 3, round=2.6)
        c.rect(22, 18, 4, 2, WHITE[5])
        c.dot(on(BLUE[6]), (23, 24), (24, 24))
        c.rect(22, 4, 4, 2, on(BLUE[5]))
    elif h == "n":
        for x in (5, 12, 19):
            c.add(box(x, 13, x + 6, 28, 2.6), BLUE, 3, round=2.6)
            c.rect(x + 1, 18, 4, 2, WHITE[5])
        c.rect(27, 14, 1, 12, STEEL[2])
        c.add(line(8, 13, 22, 13, 1), STEEL, 5, round=.8)
    else:
        c.add(box(5, 13, 12, 28, 2.6), BLUE, 3, round=3)
        c.rect(6, 18, 5, 2, WHITE[5])
        vents(c, 15, 15, 8, 5, STEEL)
        c.rect(26, 14, 2, 12, GUN[1]).rect(26, 17, 2, 6, on(BLUE[5]))
    c.add(ellipse(9.6, 7, 4, 2), STEEL, 3, round=1)
    feet(c)
    if h == "s":
        for r in (3, 4.6, 6.2):
            c.flat(ring(12, 20, r, .3), STEEL[5], only=True)
        c.pin(STEEL[6], (11.5, 19.5)).rect(22, 18, 4, .5, WHITE[6]).rect(23, 19, 2, .5, BLUE[2])
        c.rect(23, 12, 2, 1.5, STEEL[4]).rect(22, 4, 2, .5, on(BLUE[6]))
        c.flat(line(22.4, 15.6, 22.4, 17, .3), BLUE[6])
    elif h == "n":
        for x in (5, 12, 19):
            c.rect(x + 2, 12, 2, 2, STEEL[4]).rect(x + 2, 12, 2, .5, STEEL[6])
            c.rect(x + 2, 19, 2, .5, BLUE[2]).rect(x + .5, 25, 5, .5, BLUE[1])
    else:
        ribs(c, 15, 15, 8, 5, STEEL, 3, 2)
        c.rect(7, 19, 3, .5, BLUE[2]).rect(5.5, 25, 6, .5, BLUE[1]).rect(26.5, 17.5, .5, 5, on(BLUE[6]))
    c.flat(ring(9.6, 7, 1.3, .4), STEEL[1])
    ribs(c, 16, 6, 0, 4, STEEL, 4, 1.5, 2.5)


def refinery(c, h, lit=True):
    """A furnace with a chimney."""
    c.add(box(4, 1, 12, 12, 2), GUN, 4, round=1.6)
    c.flat(ellipse(8, 3, 2.6, 1.2), INK)
    cabinet(c, STEEL, y0=6, yt=12, base=3)
    c.rect(4, 11, 24, 1, STEEL[1])
    for x in range(14, 26, 4):
        c.rect(x, 8, 2, 2, YELLOW[3]).rect(x + 2, 8, 2, 2, GUN[1])
    hot, warm, dim = (on(YELLOW[5]), on(ORANGE[4]), on(ORANGE[2])) if lit else (GUN[2], GUN[2], GUN[1])
    if h == "s":
        c.add(box(6, 14, 22, 27, 3), GUN, 3, round=1.2)
        c.flat(box(8, 16, 20, 25, 2), dim)
        c.flat(both(ellipse(14, 25, 6, 6), box(8, 16, 20, 25)), warm)
        c.flat(both(ellipse(14, 25.4, 3.6, 4), box(8, 16, 20, 25)), hot)
        for x in (10, 13, 16):
            c.rect(x, 16, 1, 9, GUN[1])
        c.rect(24, 15, 3, 1, on(RED[4]) if lit else GUN[1]).rect(24, 18, 3, 1, STEEL[1]).rect(24, 20, 3, 1, STEEL[1])
        c.add(circle(25.4, 24, 1.6), RED, 3, round=1)
    elif h == "n":
        c.add(line(8, 14, 8, 27, 2.4), ORANGE, 2, round=2.2)
        c.add(line(15, 14, 15, 27, 2.4), STEEL, 4, round=2.2)
        c.add(line(22, 14, 22, 27, 2.4), STEEL, 4, round=2.2)
        c.rect(4, 17, 24, 1, STEEL[1]).rect(4, 24, 24, 1, STEEL[1])
    else:
        c.add(circle(13, 20, 5.4), GUN, 4, round=1.6)
        c.add(circle(13, 20, 2.4), GUN, 2, round=1)
        c.rect(26, 15, 2, 10, warm).rect(26, 19, 2, 4, hot)
        c.rect(24, 13, 1, 14, STEEL[1])
        for x, y in ((6, 14), (19, 14), (6, 26), (19, 26)):
            c.dot(STEEL[5], (x, y))
    feet(c)
    for y in (5.5, 8.5):
        c.rect(4.5, y, 7, .5, GUN[2])
    if h == "s":
        for x in (10, 13, 16):
            c.rect(x, 16, .5, 9, GUN[4])
        screws(c, GUN, (6.6, 15), (20.4, 15), (6.6, 25), (20.4, 25))
        if lit:
            c.pin(on(YELLOW[6]), (12, 19), (15, 20.5), (17.5, 18), (11.5, 21))
            c.rect(24, 15, 1.5, .5, on(RED[6]))
        c.pin(RED[6], (24.5, 23)).rect(23.5, 22, 4, .5, STEEL[1])
    elif h == "n":
        for y in (17, 24):
            c.rect(4, y + .5, 24, .5, STEEL[5])
            screws(c, STEEL, (5, y), (11, y), (18, y), (25.5, y))
    else:
        for a in range(0, 360, 45):
            c.flat(turned(circle(13, 16, .5), 13, 20, a), GUN[1])
        c.rect(24.5, 13, .5, 14, STEEL[5])


def fabricator(c, h, lit=True):
    """A print bed under a gantry, an arm at work over it."""
    c.add(box(2, 12, 30, 30, 1.6), TEAL, 2, round=1.4)
    c.add(box(3, 3, 29, 22, 1.6), STEEL, 4, round=1.2)
    c.add(box(6, 6, 26, 19, .6), GUN, 1, round=0)
    for x in range(8, 26, 4):
        c.rect(x, 6, 1, 13, GUN[2])
    for y in range(8, 19, 4):
        c.rect(6, y, 20, 1, GUN[2])
    glow = on(BLUE[5]) if lit else GUN[3]
    x, y = {"s": (15, 13), "n": (17, 12), "e": (14, 13)}[h]
    if lit:
        c.flat(ellipse(x, y + 1, 4.6, 3.2), on(BLUE[2]))
        c.flat(ellipse(x, y + 1, 2.8, 1.8), on(BLUE[4]))
    c.add(box(x - 3, y - 1, x + 3, y + 3, .4), STEEL, 4, round=.8)
    c.dot(on(WHITE[6]) if lit else STEEL[4], (x, y - 1), (x - 1, y - 1))
    ax = 24 if h != "n" else 8
    c.add(line(ax, 5, (ax + x) / 2 + 1, 6.6, 1.6), ORANGE, 3, round=1.4)
    c.add(line((ax + x) / 2 + 1, 6.6, x, y - 3, 1.4, .8), ORANGE, 4, round=1.2)
    c.add(circle(ax, 5.4, 2.2), ORANGE, 3, round=1.4)
    if h == "s":
        screen(c, 5, 24, 9, 3, back=on(TEAL[1]) if lit else GUN[1])
        if lit:
            c.rows(5, 24, ["tt.ttt.t.", ".........", "ttt.t.tt."], T)
        c.rect(18, 24, 9, 4, GUN[1]).rect(18, 24, 9, 1, INK).rect(20, 26, 5, 1, STEEL[4])
    elif h == "n":
        vents(c, 6, 24, 20, 2, TEAL)
    else:
        vents(c, 5, 24, 12, 2, TEAL)
        c.rect(27, 24, 2, 4, glow)
    c.rect(6, 6, 20, .5, GUN[0]).rect(4, 4.5, 24, .5, STEEL[6])
    screws(c, STEEL, (4, 20), (27, 20), (27, 4.2), (4, 4.2))
    for i in range(6):
        c.rect(4, 7 + i * 2, 1 + i % 2 * .5, .5, STEEL[1])
    if lit:
        c.pin(on(WHITE[6]), (x, y + 3), (x - 1.5, y + 3.5), (x + 1.5, y + 3.5), (x + 2.5, y + 2.5))
    c.flat(circle(ax, 5.4, .8), ORANGE[1])
    if h == "s":
        c.rect(5, 26.5, 9, .5, TEAL[0])
        for i in range(4):
            c.rect(19 + i * 2, 25.5, 1.5, 1, STEEL[4]).rect(19 + i * 2, 25.5, 1.5, .5, STEEL[6])
        text(c, 5, 28, TEAL[4], 7)
    else:
        ribs(c, 6, 27, 18, 1, TEAL, 2)


def stove(c, h):
    """A cooker: four rings on top, an oven below its front."""
    c.add(box(2, 3, 30, 30, 1.6), STEEL, 4, round=1.4)
    if h == "s":
        c.add(box(3.4, 4.4, 28.6, 19, 1), GUN, 2, round=.8)
        rings = ((10, 8.6), (22, 8.6), (10, 14.8), (22, 14.8))
        c.rect(4, 20, 24, 1, STEEL[2])
        c.rect(7, 23, 18, 5, INK).rect(8, 24, 16, 3, on(ORANGE[2])).rect(8, 26, 16, 1, on(ORANGE[4]))
        c.rect(7, 22, 18, 1, STEEL[6])
        for x in (5, 26):
            c.dot(on(RED[4]), (x, 24)).dot(GUN[1], (x, 27))
    elif h == "n":
        c.add(box(3.4, 9, 28.6, 28.6, 1), GUN, 2, round=.8)
        rings = ((10, 14.6), (22, 14.6), (10, 23), (22, 23))
        vents(c, 6, 5, 20, 2, STEEL)
    else:
        c.add(box(3.4, 4.4, 22, 28.6, 1), GUN, 2, round=.8)
        rings = ((8.6, 10.4), (17, 10.4), (8.6, 22), (17, 22))
        c.rect(25, 7, 3, 18, INK).rect(26, 8, 1, 16, on(ORANGE[3]))
    for i, (x, y) in enumerate(rings):
        hot = i in (1, 2)
        c.flat(ellipse(x, y, 4, 2.8 if h != "e" else 3.4), on(ORANGE[3]) if hot else GUN[4])
        c.flat(ellipse(x, y, 2.6, 1.7 if h != "e" else 2.2), GUN[1])
        c.flat(ellipse(x, y, 1.2, .9), on(ORANGE[5]) if hot else GUN[4])
    # A pot on one of the hot ones.
    x, y = rings[1]
    c.add(ellipse(x, y - .4, 4.4, 3.4), TEAL, 4, round=1.2)
    c.flat(ellipse(x, y - 1, 3.2, 2.2), RED[3])
    c.dot(ORANGE[5], (int(x), int(y) - 1), (int(x) - 2, int(y) - 2))
    for i, (x, y) in enumerate(rings):
        if i != 1:
            c.flat(ring(x, y, 1.9, .35), on(ORANGE[4]) if i == 2 else GUN[4])
    x, y = rings[1]
    c.flat(curve((x - 2.4, y - 1.6), (x, y - 3.4), (x + 2.4, y - 1.6), .3), TEAL[6])
    c.pin(GREEN[5], (x + 1, y - 1.5), (x - .5, y)).pin(YELLOW[5], (x - 1.5, y - .5))
    if h == "s":
        for i in range(4):
            c.rect(9.5 + i * 3.5, 20.8, 1, 1, GUN[2]).pin(WHITE[6], (9.5 + i * 3.5, 20.8))
        c.rect(8, 25, 16, .5, GUN[2]).rect(9, 26.5, 14, .5, on(YELLOW[5])).rect(7, 22.5, 18, .5, STEEL[2])
    elif h == "n":
        ribs(c, 6, 5, 20, 2, STEEL, 4, 2)
    else:
        c.rect(26, 11, 1, .5, INK).rect(26, 16, 1, .5, INK)


def ore_bin(c):
    """A deep steel bin open at the top, ore heaped in it."""
    c.add(box(2, 3, 30, 31, 1.6), STEEL, 2, round=1.4)
    c.add(box(2, 2, 30, 26, 1.6), STEEL, 4, round=1.4)
    c.flat(box(5, 5, 27, 23), GUN[0])
    for x, y, r, ramp in ((9, 9, 3.4, ROCK), (16, 8, 3, BROWN), (23, 9, 3.2, ROCK), (8, 15, 3, BROWN), (24, 16, 3, ROCK), (10, 20, 2.8, ROCK),
                          (22, 20, 2.8, BROWN), (16, 19, 3.2, ROCK), (16, 13, 3.8, ROCK), (13, 16, 2, ORANGE), (20, 12, 1.8, ORANGE)):
        c.add(ellipse(x, y, r, r * .8), ramp, 4, round=1.6)
    # Its front, with a painted band and a hatch to empty it by.
    c.flat(box(4, 27.5, 28, 29.5), ORANGE[3])
    for x in range(5, 28, 4):
        c.rect(x, 27.5, 1.5, 2, GUN[1])
    c.rect(3, 3, 26, .5, STEEL[6])


def storage(c, h):
    """Shelving, a tile wide so that rows of it join."""
    c.rect(0, 0, 32, 32, GUN[1])
    if h == "e":
        for x in (0, 16):
            c.bar(x, 0, x + 3, 32, STEEL, 3)
        spots = [(4, 2, 11, 8), (4, 12, 11, 7), (4, 21, 11, 9), (20, 3, 10, 10), (20, 15, 10, 6), (20, 23, 10, 7)]
    else:
        spots = [(2, 3, 9, 9), (12, 5, 8, 7), (21, 2, 9, 10), (2, 18, 12, 10), (15, 21, 6, 7), (22, 19, 8, 9)]
        if h == "n":
            spots = [(32 - x - w, y, w, hh) for x, y, w, hh in spots]
    for (x, y, w, hh), (ramp, kind) in zip(spots, ((SAND, 0), (BLUE, 1), (ORANGE, 0), (STEEL, 1), (RED, 2), (SAND, 0))):
        c.rect(x, y - 1, w + 1, hh + 1, INK)
        c.bar(x, y, x + w, y + hh, ramp, 3)
        c.rect(x + 1, y + 1, w - 2, 2, ramp[4])
        if kind == 0:
            c.rect(x + w // 2 - 1, y, 2, hh // 2, ramp[2])
            c.rect(x + 1, y + 3, w - 2, 1, ramp[2])
        elif kind == 1:
            c.rect(x + 2, y + 4, w - 4, 1, ramp[1]).rect(x + 2, y + hh - 2, 2, 1, WHITE[5])
        else:
            c.rect(x + 2, y + 3, w - 4, 2, WHITE[5])
    if h != "e":
        for y in (12, 28):
            c.rect(0, y, 32, 1, STEEL[5]).rect(0, y + 1, 32, 2, STEEL[3]).rect(0, y + 3, 32, 1, INK)
        for x in (0, 31):
            c.rect(x, 0, 1, 32, STEEL[2] if x else STEEL[4])
    for (x, y, w, hh), (ramp, kind) in zip(spots, ((SAND, 0), (BLUE, 1), (ORANGE, 0), (STEEL, 1), (RED, 2), (SAND, 0))):
        if kind == 0:
            c.rect(x + w // 2 - .5, y + .5, 1, hh // 2, ramp[5]).rect(x + 1.5, y + hh - 2.5, 2, 1, WHITE[5]).pin(INK, (x + 2, y + hh - 2))
        elif kind == 1:
            c.rect(x + 1, y + 2.5, w - 2, .5, ramp[2]).rect(x + w / 2 - 1, y + 3.5, 2, .5, INK)
        else:
            text(c, x + 2.5, y + 3.5, RED[2], w - 5)
        c.rect(x + .5, y + .5, w - 1, .5, ramp[6])
    if h != "e":
        for y in (12, 28):
            c.rect(0, y, 32, .5, STEEL[6])
            for x in (3, 13, 24):
                c.rect(x, y + 1, 3, 1, WHITE[4]).rect(x + .5, y + 1.5, 1.5, .5, GUN[2])
    else:
        for x in (1, 17):
            screws(c, STEEL, *((x, y) for y in (1, 10, 20, 30)))


def machine_broken(c):
    """What is left of any machine."""
    c.add(poly((3, 12), (8, 9), (13, 12), (18, 8), (24, 11), (29, 9), (29, 29), (3, 29)), GUN, 3, round=1.4)
    c.flat(poly((7, 15), (12, 13), (17, 16), (25, 13), (26, 24), (18, 26), (8, 25)), INK)
    c.add(line(4, 7, 11, 4, 1.8), STEEL, 3, round=1.4)
    c.add(poly((20, 5), (27, 3), (29, 7), (22, 8)), BLUE, 2, round=1.2)
    for p, r in ((((9, 14), (12, 20), (9, 25)), RED), (((14, 15), (17, 20), (15, 26)), YELLOW),
                 (((22, 14), (19, 19), (23, 24)), BLUE), (((25, 15), (23, 18), (26, 21)), GREEN)):
        c.add(curve(*p, .9), r, 3, round=.8)
    c.add(box(11, 19, 17, 23, .4), GREEN, 2, round=.8)
    c.dot(YELLOW[5], (13, 20), (15, 21)).dot(ORANGE[4], (21, 18), (8, 20)).dot(WHITE[6], (20, 17))
    c.add(poly((1, 27), (6, 25), (8, 30), (2, 31)), STEEL, 3, round=1.2)
    c.add(poly((24, 27), (30, 26), (31, 31), (25, 31)), GUN, 4, round=1.2)
    c.rect(4, 26, 24, 1, GUN[1])
    c.pin(YELLOW[6], (13.5, 20.5), (20.5, 17.5), (9.5, 17), (22.5, 22)).pin(ORANGE[5], (10.5, 21.5), (18.5, 16), (24.5, 19))
    threads(c, 12, 21, 16, 21, 1.4, 4, GREEN[0])
    c.flat(line(4.6, 11.4, 8, 14.6, .3), GUN[5]).flat(line(24, 11.6, 27, 15, .3), GUN[5])
    screws(c, GUN, (4, 23), (27, 23))
    c.pin(STEEL[5], (3, 28), (5.5, 27)).rect(21, 5.5, 4, .5, BLUE[4])
