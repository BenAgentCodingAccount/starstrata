"""What shots and fire do, wall lights and the system map's icons."""
from math import cos, pi, sin
from random import Random

from kit import *


def bullet_hole(c):
    c.flat(circle(16, 16, 3.4), GUN[4])
    c.flat(circle(16.3, 16.3, 2.6), GUN[1])
    c.flat(circle(16, 16, 1.7), INK)
    c.dot(STEEL[5], (13, 14), (14, 13), (15, 12), (13, 15)).dot(GUN[1], (19, 18), (18, 19), (20, 14), (12, 19))


def scorch(c):
    r = Random(2)
    for x in range(8, 24):
        for y in range(8, 24):
            d = ((x - 15.5) ** 2 + (y - 15.5) ** 2) ** .5 + r.uniform(-1.4, 1.4)
            if d < 7:
                c.dot(INK if d < 2.6 else GUN[0] if d < 4.6 else BROWN[0], (x, y))


def blood_spatter(c):
    c.flat(union(ellipse(13.5, 16, 4.4, 3.4), circle(18, 14.6, 2), circle(17.6, 18.4, 1.6)), RED[1])
    c.flat(union(ellipse(13, 15.6, 3, 2.1), circle(17.8, 14.6, 1.1)), RED[2])
    c.dot(RED[4], (11, 14), (12, 14))
    for x, y in ((21, 14), (22, 14), (24, 13), (21, 18), (23, 19), (26, 16), (22, 16), (25, 21), (19, 21), (8, 14), (27, 12)):
        c.dot(RED[2], (x, y))
    c.dot(RED[1], (23, 14), (22, 17), (24, 16), (20, 11))


def sparks(c):
    r = Random(7)
    for i in range(12):
        a = 2 * pi * i / 12 + r.uniform(-.2, .2)
        n = r.uniform(3.4, 7.4)
        c.flat(line(16 + 2 * cos(a), 16 + 2 * sin(a), 16 + n * cos(a), 16 + n * sin(a), .5), YELLOW[4])
        c.dot(ORANGE[3], (int(16 + n * cos(a)), int(16 + n * sin(a))))
    c.flat(circle(16, 16, 2.4), YELLOW[5])
    c.flat(circle(16, 16, 1.3), WHITE[6])


def dust_puff(c):
    for x, y, r, k in ((13, 17, 3.4, 3), (18.6, 17.6, 3, 3), (16, 14, 3.4, 4), (20.6, 14, 1.6, 4), (11, 13, 1.4, 4)):
        c.add(circle(x, y, r), DECK, k, round=2.4, sep=False)
    c.dot(DECK[3], (23, 18), (9, 18), (22, 10), (12, 10), (17, 9))


def flame(i):
    """One of a loop of six: tongues that rise and lean in turn."""
    c = Canvas()
    t = 2 * pi * i / 6
    layers = ((RED[3], 1.0, 0), (ORANGE[3], .84, .5), (YELLOW[3], .66, 1), (YELLOW[5], .42, 1.4), (WHITE[6], .2, 1.8))
    tongues = [(16, 24, 8.4, 0), (9.6, 15, 5.4, 2.1), (22.6, 16.4, 5.4, 4.2), (12.6, 19, 5.4, 1), (19.4, 19, 5.4, 3.4)]
    for colour, k, _ in layers:
        for x, h, w, ph in tongues:
            hh = h * (1 + .16 * sin(t + ph)) * k
            lean = 1.8 * sin(t + ph + 1)
            for j in range(int(hh)):
                u = j / hh
                half = w / 2 * k * (1 - u) ** .7 * (1 + .25 * sin(u * 7 - t + ph))
                mid = x + lean * u * u + .7 * sin(u * 6 - t + ph)
                for px in range(int(mid - half + .5), int(mid + half + .5)):
                    if 2 <= px < 30:
                        c.dot(colour, (px, 31 - j))
    r = Random(i)
    for _ in range(4):
        x, y = r.randint(8, 23), r.randint(3, 13)
        c.dot(ORANGE[4] if r.random() < .5 else YELLOW[4], (x, y))
    return c


def wall_light(h, lit):
    """A strip on the wall this tile is in front of: `s` has it above."""
    c = Canvas()
    glow = on(WHITE[6]) if lit else STEEL[2]
    edge = on(BLUE[6]) if lit else STEEL[1]
    if h == "s":
        c.bar(4, 0, 28, 7, STEEL, 3)
        c.rect(6, 2, 20, 3, edge).rect(7, 2, 18, 2, glow)
        c.rect(4, 7, 24, 1, INK)
        for x in (3, 28):
            c.rect(x, 0, 1, 7, INK)
        c.rect(15, 0, 2, 1, STEEL[1])
    elif h == "n":
        c.bar(4, 27, 28, 32, STEEL, 4)
        c.rect(6, 27, 20, 1, glow).rect(6, 28, 20, 1, edge)
        c.rect(4, 26, 24, 1, INK)
        for x in (3, 28):
            c.rect(x, 27, 1, 5, INK)
    else:
        c.bar(0, 4, 6, 28, STEEL, 3)
        c.rect(2, 6, 3, 20, edge).rect(2, 7, 2, 18, glow)
        c.rect(6, 4, 1, 24, INK)
        for y in (3, 28):
            c.rect(0, y, 6, 1, INK)
    return c


# -- the system map ----------------------------------------------------------

def home(c):
    c.add(cut(circle(16, 16, 12), circle(16, 16, 8.4)), STEEL, 4, round=1.8)
    c.add(box(14.6, 5, 17.4, 27), STEEL, 4, round=1)
    c.add(box(5, 14.6, 27, 17.4), STEEL, 4, round=1)
    c.add(circle(16, 16, 4.6), BLUE, 4, round=3)
    for a in range(4):
        c.add(turned(box(14.6, 4.4, 17.4, 7, .4), 16, 16, a * 90), YELLOW, 4, round=.6)
    for a in range(12):
        c.flat(turned(box(15.6, 5.4, 16.4, 6.2), 16, 16, a * 30 + 15), TEAL[5])
    c.flat(ring(16, 16, 9.2, .4), STEEL[1], only=True)
    c.flat(ring(16, 16, 3, .4), BLUE[6]).flat(circle(14.6, 14.4, .7), WHITE[6])
    for a in range(4):
        c.flat(turned(line(16, 8.6, 16, 11, .3), 16, 16, a * 90), STEEL[1])


def asteroid_field(c):
    c.add(poly((5, 12), (9, 5), (17, 4), (21, 10), (19, 18), (11, 20), (6, 17)), ROCK, 4, round=4)
    c.add(poly((18, 21), (24, 18), (28, 22), (26, 28), (20, 27)), ROCK, 4, round=3)
    c.add(poly((5, 23), (10, 22), (12, 26), (7, 28)), ROCK, 4, round=2)
    c.add(circle(25, 9, 2.6), ROCK, 4, round=2)
    for x, y, r in ((11, 10, 2), (15.4, 14, 1.5), (23.6, 23.4, 1.3)):
        c.flat(circle(x, y, r), ROCK[2])
        c.flat(circle(x + .5, y + .5, r - .7), ROCK[3])
    specks(c, box(4, 3, 29, 29), 36, ROCK[5], ROCK[2], ROCK[2], seed=2)
    c.flat(path([(13, 5), (15, 8), (19, 9)], .28), ROCK[2], only=True).flat(path([(8, 16), (11, 17), (12, 19.6)], .28), ROCK[2], only=True)
    for x, y in ((25, 13.6), (15, 23), (15.6, 26), (22, 5)):
        c.add(circle(x, y, .8), ROCK, 4, round=.8)
    c.flat(circle(24.6, 9, .7), ROCK[2])


def derelict(c):
    c.add(poly((4, 11), (13, 8), (18, 12), (14, 15), (16, 19), (6, 20)), STEEL, 3, round=2)
    c.add(poly((20, 15), (27, 14), (28, 23), (22, 26), (17, 23), (21, 20)), GUN, 4, round=2)
    c.rect(7, 13, 2, 2, INK).rect(11, 12, 2, 2, INK).rect(24, 18, 2, 2, INK)
    c.dot(STEEL[4], (18, 7), (22, 9), (13, 24), (9, 26), (19, 28))
    c.dot(ORANGE[4], (16, 16), (19, 18))
    c.flat(path([(6, 16.6), (12, 15.4), (15, 17)], .3), STEEL[1], only=True).flat(path([(9, 9.6), (10, 19)], .3), STEEL[1], only=True)
    c.flat(path([(22, 16), (23, 25)], .3), GUN[1], only=True)
    ribs(c, 11, 16.5, 3, 2, STEEL, 3)
    ribs(c, 24.5, 21, 2, 2, GUN, 4)
    c.rect(7, 13, 2, .5, STEEL[5]).rect(24, 18, 2, .5, GUN[6])
    specks(c, box(4, 8, 18, 20), 10, STEEL[5], BROWN[3])
    c.pin(ORANGE[5], (16.5, 16.5), (18, 17), (17, 14)).pin(YELLOW[5], (19, 18), (15.5, 15.5))


def distress_beacon(c):
    c.add(poly((13, 15), (19, 15), (23, 28), (9, 28)), STEEL, 3, round=1.6)
    c.flat(poly((14.6, 19), (17.4, 19), (18, 22), (14, 22)), INK)
    c.rect(11, 25, 10, 1, STEEL[1])
    c.add(circle(16, 11, 4), ORANGE, 4, round=3)
    for r in (8, 12):
        c.add(arc(16, 11, r, 1.6, -38, 38), RED, 4, round=0)
        c.add(arc(16, 11, r, 1.6, 142, 218), RED, 4, round=0)
    c.flat(path([(13.4, 16), (20.6, 22), (10.6, 24.4)], .3), STEEL[5], only=True)
    c.flat(ring(16, 11, 2.4, .4), ORANGE[5]).flat(circle(14.8, 9.8, .8), WHITE[6])
    screws(c, STEEL, (10.5, 26.5), (20.5, 26.5))
    c.pin(RED[4], (15.5, 20), (16, 20))


def hostile_outpost(c):
    c.add(poly((16, 3), (27, 9), (27, 22), (16, 29), (5, 22), (5, 9)), RED, 2, round=2)
    c.add(poly((16, 7), (23.4, 11), (23.4, 20.4), (16, 25), (8.6, 20.4), (8.6, 11)), GUN, 2, round=1.4)
    c.add(box(11.4, 10.4, 20.6, 17.6, 3), WHITE, 4, round=2)
    c.add(box(13.4, 16, 18.6, 20.6, .8), WHITE, 4, round=1)
    c.flat(poly((12.4, 12.6), (15.4, 13.6), (15, 16), (12.8, 15.6)), RED[3]).flat(poly((19.6, 12.6), (16.6, 13.6), (17, 16), (19.2, 15.6)), RED[3])
    ribs(c, 14, 18, 0, 5, WHITE, 2, 1, 2.5)
    c.flat(poly((16, 15.6), (16.6, 17), (15.4, 17)), INK).pin(RED[5], (13.5, 13.5), (18, 13.5))
    c.flat(path([(18, 10.6), (18.6, 12), (18, 12.8)], .25), WHITE[1])
    for x, y in ((16, 4.8), (25.4, 10), (25.4, 21), (16, 27), (6.6, 21), (6.6, 10)):
        c.flat(circle(x, y, .5), RED[5])


def ship(c):
    c.add(poly((16, 22), (19, 25), (16, 30), (13, 25)), ORANGE, 4, round=2, sep=False)
    c.add(poly((16, 3), (20, 12), (27, 24), (18, 22), (14, 22), (5, 24), (12, 12)), STEEL, 4, round=2.6)
    c.add(ellipse(16, 12, 2.2, 3.6), BLUE, 4, round=2)
    c.flat(line(9, 21.4, 12, 17, .6), RED[3])
    c.flat(line(23, 21.4, 20, 17, .6), RED[3])
    c.flat(line(16, 16, 16, 21.6, .3), STEEL[1]).flat(line(12.6, 13, 7.4, 22.4, .3), STEEL[6], only=True)
    c.flat(line(14, 17, 13, 21.6, .3), STEEL[2], only=True).flat(line(18, 17, 19, 21.6, .3), STEEL[2], only=True)
    c.flat(line(15.4, 10.4, 15, 12.4, .4), BLUE[6]).flat(circle(16, 24.8, 1), YELLOW[5])
    c.pin(RED[4], (5.5, 23)).pin(GREEN[5], (26, 23)).rect(15.5, 5, .5, 2.5, STEEL[6])
    screws(c, STEEL, (11.6, 18.6), (19.4, 18.6))


MAP = [home, asteroid_field, derelict, distress_beacon, hostile_outpost, ship]


def reactor():
    """Two tiles square: a glowing column in its cage."""
    c = Canvas(64, 64)
    c.add(box(4, 50, 60, 62, 3), GUN, 3, round=2)
    for x in range(8, 56, 8):
        c.flat(poly((x + 3, 54), (x + 7, 54), (x + 4, 59), (x, 59)), YELLOW[3])
    # Coolant pipes up either side.
    for x in (9, 55):
        c.add(line(x, 22, x, 52, 4), STEEL, 4, round=3.6)
        for y in (28, 38, 48):
            c.add(box(x - 5, y, x + 5, y + 3, .8), GUN, 4, round=1)
        c.add(line(x, 20, 20 if x < 32 else 44, 12, 3.4), STEEL, 4, round=3)
    c.add(box(14, 8, 50, 54, 5), HULL, 3, round=5)
    c.add(box(17, 2, 47, 14, 5), STEEL, 4, round=3)
    c.add(box(24, 0.6, 40, 6, 2), GUN, 4, round=1.4)
    c.add(box(19, 18, 45, 46, 4), GUN, 1, round=1)
    c.flat(box(21, 20, 43, 44, 3), on(TEAL[1]))
    c.flat(box(24, 20, 40, 44, 4), on(TEAL[2]))
    c.flat(box(26.6, 20, 37.4, 44, 3), on(TEAL[4]))
    c.flat(box(29, 20, 35, 44, 2), on(TEAL[5]))
    c.flat(box(30.4, 21, 33.6, 43, 1), on(TEAL[6]))
    for y in (27, 36):
        c.add(box(19, y, 45, y + 2.6), STEEL, 4, round=1)
    for x in (18, 42):
        c.add(box(x, 16, x + 4, 48, .8), STEEL, 4, round=1.4)
    for x, y in ((16, 11), (47, 11), (16, 50), (47, 50)):
        c.dot(HULL[6], (x, y))
    c.rect(28, 9, 8, 2, YELLOW[3]).rect(28, 9, 8, 1, YELLOW[5])
    c.dot(on(GREEN[5]), (22, 10), (24, 10)).dot(on(RED[4]), (41, 10))
    return c.outline()
