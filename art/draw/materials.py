"""What things are built from, and what they are built out of."""
from kit import *


def steel_sheet(c):
    for dy in (6, 3, 0):
        c.add(poly((8, 8 + dy), (27, 8 + dy), (24, 19 + dy), (5, 19 + dy)),
              STEEL, 3 if dy else 4, round=1)
    c.flat(poly((13, 9.5), (17, 9.5), (13, 17.5), (9, 17.5)), STEEL[5])
    c.flat(poly((19, 9.5), (20.5, 9.5), (16.5, 17.5), (15, 17.5)), STEEL[5])
    screws(c, STEEL, (8.5, 9), (24.5, 9), (6.5, 17), (22, 17))
    for dy in (3, 6):
        c.flat(line(6, 18 + dy, 23, 18 + dy, .25), STEEL[5], only=True)
    text(c, 20, 15, STEEL[2], 2, 1.5)


def metal_sheets(c):
    for dy in (6, 3, 0):
        c.add(poly((8, 8 + dy), (27, 8 + dy), (24, 19 + dy), (5, 19 + dy)),
              HULL, 4 if dy else 5, round=1)
    screws(c, HULL, (9, 9.5), (24, 9.5), (6.5, 17), (21.5, 17))
    c.flat(poly((11.6, 10.4), (22.4, 10.4), (19.6, 16.4), (8.8, 16.4)), HULL[4]).flat(line(11.6, 10.4, 22.4, 10.4, .3), HULL[2])
    c.flat(line(11.4, 10.6, 9, 16.2, .3), HULL[2]).flat(line(9, 16.6, 19.6, 16.6, .3), HULL[6])
    for dy in (3, 6):
        c.flat(line(6, 18 + dy, 23, 18 + dy, .25), HULL[6], only=True)


def glass_sheet(c):
    for dy in (5, 0):
        c.add(poly((8, 8 + dy), (27, 8 + dy), (24, 20 + dy), (5, 20 + dy)),
              GLASS, 3 if dy else 4, round=1)
    c.flat(poly((12, 9.5), (17, 9.5), (13, 18.5), (8, 18.5)), GLASS[5])
    c.flat(poly((19, 9.5), (20.5, 9.5), (16.5, 18.5), (15, 18.5)), GLASS[5])
    c.flat(line(8.4, 8.8, 26, 8.8, .3), GLASS[6], only=True).flat(line(5.6, 19.4, 23.6, 19.4, .3), GLASS[2], only=True)
    c.flat(line(6, 24, 23, 24, .25), GLASS[6], only=True)
    c.rows(21, 15, ["a.a", ".a.", "a.a"], {"a": GLASS[2]}, .5)


def glass_shard(c):
    c.add(poly((9, 25), (12, 13), (18, 5), (19, 14), (15, 24)), GLASS, 4, round=1.2)
    c.add(poly((17, 26), (20, 17), (25, 13), (24, 21)), GLASS, 3, round=1)
    c.add(poly((5, 21), (8, 16), (9, 22), (6, 25)), GLASS, 3, round=1)
    c.flat(poly((13, 14), (17, 8), (15, 17), (12, 22)), GLASS[6])
    c.flat(line(18, 6, 15.6, 17, .3), GLASS[3], only=True).flat(line(10, 24.4, 12.6, 14, .3), GLASS[6], only=True)
    c.flat(line(20.4, 17.6, 19, 24.6, .3), GLASS[6], only=True).flat(line(7.8, 17, 6.6, 23, .3), GLASS[6], only=True)
    c.flat(poly((13, 27), (14, 26), (15, 27.4)), GLASS[5]).flat(poly((22, 26), (23.4, 25), (23.6, 26.6)), GLASS[4])


def cable_coil(c):
    c.add(cut(ellipse(16, 18, 10.5, 7.5), ellipse(16, 17, 4, 2.4)), YELLOW, 3, round=3)
    c.add(cut(ellipse(16, 14.5, 10.5, 7.5), ellipse(16, 14, 4, 2.4)), YELLOW, 4, round=3)
    for r in (6, 8.2):
        c.flat(cut(ellipse(16, 14.4, r + .5, r * .68 + .4), ellipse(16, 14.4, r - .4, r * .68 - .4)),
               YELLOW[2], only=True)
    c.add(curve((22, 21), (27, 24), (25, 26.5), 1.1), YELLOW, 4, round=1)
    c.dot(BROWN[4], (25, 27), (24, 27))
    for i in range(-9, 10, 2):
        c.flat(line(16 + i, 17 + (100 - i * i) ** .5 * .5, 16.8 + i, 19 + (100 - i * i) ** .5 * .5, .25), YELLOW[2], only=True)
    c.flat(arc(16, 13.6, 7.6, .5, 200, 290), YELLOW[6], only=True)
    c.add(box(14.6, 18, 17.4, 25.4, .4), WHITE, 5, round=.5)
    c.flat(circle(25, 27, .8), BROWN[4]).pin(BROWN[6], (24.5, 26.5))


def wire_coil(c):
    c.add(box(7, 8, 25, 25), RED, 3, round=4)
    for y in range(10, 24, 2):
        c.rect(7, y, 18, 1, RED[2])
    c.shift(box(9, 8, 12, 25), 1)
    for y0 in (5.6, 23.4):
        c.add(box(5, y0, 27, y0 + 3.4, 1.4), GUN, 4, round=1.4)
    c.add(curve((23, 20), (27.6, 20), (27.4, 16), .9), RED, 4, round=.8)
    for y in range(10, 24, 2):
        c.rect(8, y + 1, 5, .5, RED[5])
    screws(c, GUN, (7, 6.5), (24, 6.5), (7, 24.5), (24, 24.5))
    c.add(box(12.6, 5.8, 19.4, 8.6, .4), WHITE, 5, round=.4)
    text(c, 13.5, 6.5, WHITE[2], 5, 3)
    c.flat(line(27.2, 15.6, 27.4, 14.6, .5), YELLOW[4])


def gear(x, y, r, teeth=8):
    from math import cos, pi, sin
    bits = [circle(x, y, r - 1.6)]
    for i in range(teeth):
        a = 2 * pi * (i + .5) / teeth
        bits.append(line(x, y, x + (r - 1) * cos(a), y + (r - 1) * sin(a), 1.35))
    return union(*bits)


def machine_parts(c):
    c.add(cut(gear(12.4, 13.4, 8.4), circle(12.4, 13.4, 2.4)), STEEL, 4, round=2)
    c.flat(ring(12.4, 13.4, 4.2, .8), STEEL[2])
    c.add(cut(gear(21.4, 21, 6.6, 7), circle(21.4, 21, 1.8)), ORANGE, 3, round=1.8)
    c.add(line(6.6, 26, 12.6, 24, 1.8), GUN, 4, round=1.6)
    c.add(circle(6.6, 26, 2.2), GUN, 4, round=1.4)
    for a in range(6):
        c.flat(turned(circle(12.4, 8.2, .55), 12.4, 13.4, a * 60), STEEL[1])
    c.flat(ring(12.4, 13.4, 2.9, .5), STEEL[6])
    for a in range(5):
        c.flat(turned(circle(21.4, 17.8, .5), 21.4, 21, a * 72), ORANGE[1])
    c.flat(ring(21.4, 21, 2.3, .5), ORANGE[5])
    threads(c, 8.6, 25.4, 12.4, 24, 1.7, 5, GUN[1])
    c.flat(turned(box(5.4, 24.8, 7.8, 27.2), 6.6, 26, 20), GUN[5])


def circuit_board(c):
    c.add(box(5, 8, 27, 25, 1), GREEN, 2, round=1.2)
    t = {"a": GREEN[4], "y": YELLOW[4]}
    c.rows(6, 9, [
        "aa.....aa...aaaaaa..",
        ".a.....a....a....a..",
        ".aaaaaaa....a.......",
        "............a...aaa.",
        "aaa.........a...a.a.",
        "..a......a..aaaaa.a.",
        "..aaaaa..a........a.",
        "......a..aaaaaaa..a.",
        "aaaa..a........a..a.",
        "...a..a..aaaaa.a..a.",
        "...aaaa..a...aaa..a.",
        "................a.a.",
        ], t)
    c.add(box(11.4, 12.4, 18.6, 18.6, .4), GUN, 2, round=1)
    c.rect(13, 14, 4, 1, GUN[4])
    c.add(box(20.4, 10.4, 24.6, 14.6), GUN, 2, round=1)
    c.add(box(7, 19.6, 11, 22.6), BLUE, 3, round=1)
    for x in range(7, 26, 2):
        c.rect(x, 23, 1, 3, YELLOW[4])
    for x, y in ((6.5, 9), (12, 9.5), (22, 18), (9, 18.5), (22.5, 20.5), (14, 21)):
        c.flat(circle(x + .5, y + .5, .7), YELLOW[4]).pin(INK, (x + .25, y + .25))
    for y in (13, 14.5, 16, 17.5):
        c.rect(10.5, y, 1, .5, STEEL[5]).rect(18.5, y, 1, .5, STEEL[5])
    text(c, 13, 14, GUN[5], 4, 3, 3.5, step=1.5)
    c.pin(WHITE[5], (12, 13)).rect(8, 20, 2, .5, BLUE[5]).rect(21, 11, 3, .5, GUN[4])
    for x, r in ((16, RED), (18, ORANGE)):
        c.add(box(x, 20, x + 1.2, 22.4), r, 4, round=.5)
    for x in range(7, 26, 2):
        c.rect(x, 23, .5, 3, YELLOW[6])


def scrap_metal(c):
    c.add(poly((6, 20), (13, 16), (17, 24), (8, 27)), BROWN, 3, round=1.4)
    c.add(poly((14, 17), (25, 14), (27, 24), (17, 27)), STEEL, 3, round=1.4)
    c.add(line(9, 10, 20, 21, 1.7), GUN, 4, round=1.6)
    c.add(cut(gear(20, 11, 6.2, 7), circle(20, 11, 2), box(20, 4, 28, 9)), BROWN, 4, round=1.6)
    specks(c, poly((14, 17), (25, 14), (27, 24), (17, 27)), 16, BROWN[4], BROWN[3], ORANGE[2])
    c.dot(STEEL[5], (17, 19), (18, 18))
    specks(c, poly((6, 20), (13, 16), (17, 24), (8, 27)), 12, BROWN[4], BROWN[2])
    screws(c, STEEL, (17, 24), (24, 22))
    c.flat(path([(19, 16.6), (20, 18), (19.4, 19.4), (21, 21)], .28), STEEL[1])
    threads(c, 10.4, 11.2, 13, 13.8, 1.5, 4, GUN[1])


def box_(c):
    c.add(poly((8, 9), (24, 9), (27, 15), (5, 15)), SAND, 4, round=1)
    c.add(box(5, 14.6, 27, 27), SAND, 3, round=1.2)
    c.flat(poly((14.6, 9.4), (17.4, 9.4), (18, 15), (14, 15)), BROWN[5])
    c.flat(box(14, 15, 18, 19.4), BROWN[4])
    c.rect(6, 15, 8, 1, SAND[1]).rect(18, 15, 8, 1, SAND[1])
    c.flat(path([(22.5, 25.6), (22.5, 20.6)], .4), SAND[1]).flat(path([(20.8, 22.4), (22.5, 20.4), (24.2, 22.4)], .4), SAND[1])
    c.rect(20.5, 26, 4, .5, SAND[1])
    c.add(box(6.5, 19.5, 13, 24.5, .3), WHITE, 5, round=.3)
    text(c, 7.5, 20.5, WHITE[1], 4, 3)
    for i, w in enumerate((.5, 1, .5, .5, 1, .5)):
        c.rect(7.5 + i, 22.5, w / 2 + .25, 1.5, INK)
    c.rect(14.5, 10, .5, 9, BROWN[6]).rect(5.5, 26, 21, .5, SAND[2])
    specks(c, box(6, 16, 26, 26), 10, SAND[2], SAND[4])


def battery(c):
    c.add(box(12.5, 5, 19.5, 9, 1), STEEL, 4, round=1)
    c.add(box(9, 8, 23, 27, 2), GUN, 3, round=3)
    c.add(box(9, 13, 23, 22), YELLOW, 3, round=3, sep=False)
    c.flat(poly((17, 13.6), (12.6, 18.4), (15.4, 18.4), (14.4, 21.6), (19.2, 16.8), (16.4, 16.8),
                (18, 13.6)), GUN[1])
    c.rect(12.5, 6, 1.5, .5, STEEL[6]).rect(14.5, 5.5, 3, .5, STEEL[2])
    c.rect(9.5, 13, 13, .5, YELLOW[6]).rect(9.5, 21.5, 13, .5, YELLOW[1])
    c.rect(19.5, 10, 2, .5, WHITE[5]).rect(20.25, 9.25, .5, 2, WHITE[5]).rect(19.5, 24.5, 2, .5, WHITE[5])
    text(c, 11, 24, GUN[5], 6, 4)
    ribs(c, 11, 9.5, 6, 2, GUN, 3)


def fuel_rod(c):
    """A bundle of three tubes with yellow collars, pellets behind a window."""
    for x, y in ((-2.8, -2.2), (4.2, 2.6), (.7, .2)):
        c.add(line(7 + x, 24.4 + y, 23 + x, 6.4 + y, 2.1), STEEL, 4, round=1.8)
        c.add(line(6.4 + x, 25 + y, 8.4 + x, 22.8 + y, 2.4), GUN, 3, round=1.2)
        c.add(line(21.8 + x, 7.8 + y, 23.6 + x, 5.8 + y, 2.4), YELLOW, 4, round=1.2)
        c.flat(line(11.4 + x, 19.4 + y, 18.4 + x, 11.6 + y, .8), GREEN[2], only=True)
        for k in (0, .33, .66, 1):
            c.flat(circle(11.4 + x + 7 * k, 19.4 + y - 7.8 * k, .7), GREEN[5], only=True)


def ore(c, veins):
    """A heap of rock with something in it."""
    c.add(poly((15, 15), (20, 12), (26, 17), (27.4, 25), (22, 27), (15, 25)), ROCK, 3, round=3)
    c.add(poly((6, 14), (12, 7), (18, 8), (21, 15), (19, 23), (10, 24), (5, 20)), ROCK, 4, round=4)
    c.add(poly((5, 22), (9, 19), (14, 21), (15, 27), (6, 27.4)), ROCK, 3, round=2.6)
    veins(c)
    for a in (((7, 14.4), (11, 13), (13, 9)), ((11, 13), (13.4, 17), (11, 22)), ((13.4, 17), (18.6, 16)), ((19, 13.8), (21, 18), (26, 20)), ((21, 18), (20, 25)), ((6, 23), (10, 22), (13.6, 25))):
        c.flat(path(a, .28), ROCK[1], only=True)
    specks(c, box(4, 6, 28, 28), 26, ROCK[5], ROCK[2], ROCK[2], seed=4)


def iron_ore(c):
    def veins(c):
        for x, y, r in ((11.6, 13, 2.6), (16, 18.4, 2), (22.6, 19, 2.2), (9.4, 23.6, 1.7), (17, 10, 1.1), (24, 23.6, 1.2)):
            c.add(circle(x, y, r), ORANGE, 2, round=2)
        c.dot(ORANGE[4], (10, 12), (22, 18), (15, 17))
    ore(c, veins)


def ice(c):
    """Broken lumps of dirty ice."""
    c.add(poly((15, 14), (20, 10), (27, 15), (27, 25), (21, 27), (15, 25)), BLUE, 4, round=1.4)
    c.add(poly((6, 13), (12, 6), (18, 8), (20, 16), (18, 23), (9, 24), (5, 19)), BLUE, 5, round=1.4)
    c.add(poly((5, 22), (10, 19), (15, 22), (15, 27), (7, 27.4)), BLUE, 4, round=1.2)
    c.flat(line(9, 15, 13, 9.4, .5), BLUE[6])
    c.flat(line(20, 14, 24, 17, .5), BLUE[6])
    c.dot(BLUE[6], (8, 22), (13, 13), (12, 14), (22, 23))
    c.dot(ROCK[2], (16, 20), (11, 21), (24, 21), (8, 25), (15, 11), (19, 25))
    c.flat(path([(12, 6.6), (13, 13), (9, 23.4)], .3), BLUE[3], only=True).flat(path([(13, 13), (19.6, 16)], .3), BLUE[3], only=True)
    c.flat(path([(20, 10.6), (21, 18), (18, 26)], .3), BLUE[2], only=True).flat(path([(21, 18), (26.6, 17)], .3), BLUE[6], only=True)
    c.flat(path([(10, 19.6), (10.6, 26.6)], .3), BLUE[6], only=True)
    specks(c, box(4, 6, 28, 28), 16, WHITE[6], BLUE[6], seed=2)


def titanium_ore(c):
    def veins(c):
        for p in (((9, 13), (13, 10), (15, 14), (11, 17)), ((20, 18), (24, 17), (25, 22), (21, 23)),
                  ((14, 19), (17, 18), (17, 21)), ((8, 22), (12, 22.6), (10, 25.6))):
            c.add(poly(*p), STEEL, 5, round=1.2)
    ore(c, veins)


def rare_alloy(c):
    def veins(c):
        for x, y, r in ((12, 12.6, 2.4), (15.6, 18, 2.2), (22, 19, 2), (24, 22.6, 1.4), (10, 24, 1.8)):
            c.add(circle(x, y, r), YELLOW, 3, round=2)
        c.dot(PURPLE[4], (9, 17), (18, 12), (20, 23), (12, 21), (24, 17))
        c.dot(PURPLE[5], (9, 16), (18, 11), (20, 22))
    ore(c, veins)


def copper_ore(c):
    def veins(c):
        for x, y, r in ((12, 12.4, 2.8), (16.4, 18.6, 2.2), (22.8, 19, 2.4), (9.6, 23.8, 1.8)):
            c.add(circle(x, y, r), ORANGE, 3, round=2)
        for x, y, r in ((17, 10.4, 1.4), (24, 23.6, 1.6), (8.4, 17.6, 1.2)):
            c.add(circle(x, y, r), TEAL, 3, round=1.4)
        c.dot(ORANGE[5], (11, 11), (22, 18), (16, 18))
    ore(c, veins)


def aluminium_ore(c):
    """Bauxite: red lumps with round pale grains in them."""
    def veins(c):
        c.add(poly((7, 14), (12, 8.6), (17.4, 9.4), (19, 15), (17, 21), (10, 22.4)), RED, 2, round=3)
        c.add(poly((17, 17), (21, 14.6), (25.4, 18), (25.8, 24), (18, 25)), RED, 2, round=2.4)
        for x, y, r in ((11, 13, 1.3), (15.4, 12, 1), (14, 17.4, 1.5), (10.4, 19, .9), (21.4, 18.4, 1.3), (23.4, 22.4, 1), (19.4, 22.8, .8)):
            c.add(circle(x, y, r), SAND, 4, round=1)
    ore(c, veins)


def tungsten_ore(c):
    def veins(c):
        for p in (((8, 12), (17, 9), (17.6, 11.4), (8.6, 14.6)), ((10, 18), (18, 16), (18, 18.6), (10.6, 20.6)),
                  ((18, 21), (26, 18.4), (26.4, 21), (18.6, 23.6)), ((6.6, 23.4), (13, 22.4), (13.4, 24.6), (7, 25.8))):
            c.add(poly(*p), GUN, 2, round=1)
        c.flat(line(8.6, 12.2, 16.8, 9.5, .3), GUN[6], only=True).flat(line(10.4, 18.2, 17.8, 16.4, .3), GUN[6], only=True)
        c.flat(line(18.4, 21.2, 25.8, 18.8, .3), GUN[6], only=True)
    ore(c, veins)


def raw_quartz(c):
    """Points of clear crystal standing on rock."""
    for pts, b in ((((6, 13), (9, 10), (12, 14), (14, 25), (9, 26)), 3), (((21, 13), (24, 9.6), (26.6, 13), (23, 26), (17.6, 26)), 3),
                   (((12, 9), (15.6, 4), (19.4, 8.6), (19, 26), (12.8, 26)), 4)):
        c.add(poly(*pts), GLASS, b, round=1)
    c.flat(line(14.2, 9.6, 14.4, 24, .5), GLASS[6]).flat(line(17.4, 9, 17.2, 24, .4), GLASS[3], only=True)
    c.flat(line(8.6, 13, 11, 24, .4), GLASS[6], only=True).flat(line(24, 12.6, 20.6, 24.6, .4), GLASS[6], only=True)
    c.add(poly((5, 25), (10, 22.6), (16, 24.6), (22, 22.6), (27, 25.4), (25, 28), (7, 28)), ROCK, 3, round=1.4)
    c.flat(circle(15, 13, .5), WHITE[6]).flat(circle(23.4, 16, .4), WHITE[6])
    specks(c, box(6, 24, 28, 28), 10, ROCK[5], SAND[4])


def flux_crystal(c):
    for pts, b in ((((8, 14), (11, 11), (14, 15), (14, 26), (9, 26)), 2),
                   (((20, 12), (23, 9), (26, 13), (24, 26), (18, 26)), 2),
                   (((12, 8), (16, 4), (20, 8), (20, 26), (12, 26)), 3)):
        c.add(poly(*pts), BLUE, b + 1, round=1)
        xs = sorted(p[0] for p in pts)
        m = (xs[0] + xs[-1]) / 2
        c.flat(both(poly(*pts), box(m, 0, 40, 40)), BLUE[b])
    c.rect(13, 9, 1, 14, BLUE[6])
    c.add(poly((6, 25), (10, 23), (16, 25), (22, 23), (27, 26), (24, 28), (8, 28)), ROCK, 3, round=1.4)
    c.flat(line(9.6, 13.6, 9.6, 25, .3), BLUE[5], only=True).flat(line(21, 12.4, 19.4, 25, .3), BLUE[5], only=True)
    c.flat(line(12.4, 8.6, 16, 11, .3), BLUE[5], only=True).flat(line(16, 11, 19.8, 8.4, .3), BLUE[2], only=True).flat(line(16, 11, 16, 24, .3), BLUE[5], only=True)
    c.flat(circle(14.4, 12, .5), WHITE[6]).flat(circle(22.8, 15, .4), WHITE[6]).flat(circle(17.8, 18, .4), BLUE[6])
    c.flat(line(10.8, 24.4, 9, 26.6, .3), ROCK[1], only=True).flat(line(21, 24.4, 23, 27, .3), ROCK[1], only=True)
    specks(c, box(6, 24, 28, 28), 10, ROCK[5], BLUE[4])


def flux_wafer(c):
    wafers(c, BLUE, 4)
    c.flat(ring(16, 12.6, 2, .5), WHITE[6], only=True)


def sheets(c, ramp, base):
    """Three sheets of a refined metal, one on the other: all metals alike but
    for their colour and what is done to the top one."""
    for dy in (6, 3, 0):
        c.add(poly((8, 8 + dy), (27, 8 + dy), (24, 19 + dy), (5, 19 + dy)), ramp, base - 1 if dy else base, round=1)
    c.flat(poly((13, 9.5), (17, 9.5), (13, 17.5), (9, 17.5)), ramp[base + 1])
    c.flat(poly((19, 9.5), (20.5, 9.5), (16.5, 17.5), (15, 17.5)), ramp[base + 1])
    c.flat(line(8.4, 8.6, 26.4, 8.6, .25), ramp[6], only=True)
    for dy in (3, 6):
        c.flat(line(6, 18 + dy, 23, 18 + dy, .25), ramp[min(base + 1, 6)], only=True)


def wafers(c, ramp, base):
    """Three thin round slices of a crystal, one on the other."""
    for dy in (7, 3.5, 0):
        c.add(ellipse(16, 13.6 + dy, 11, 6.6), ramp, base - 1, round=1)
        c.add(ellipse(16, 12.6 + dy, 11, 6.4), ramp, base if dy else base + 1, round=1.4, sep=False)
    c.flat(cut(ellipse(16, 12.6, 9.4, 5.2), ellipse(16, 12.6, 8.8, 4.7)), ramp[base - 1], only=True)
    c.flat(poly((13.4, 8.4), (16.4, 8.2), (12, 17), (9.4, 16)), ramp[6], only=True)
    c.flat(line(19.6, 8.8, 15.6, 17.2, .35), ramp[6], only=True)
    c.flat(circle(22, 14.6, .6), WHITE[6], only=True)


def titanium_sheet(c):
    sheets(c, STEEL, 5)
    c.flat(line(22.4, 9.6, 19.4, 17.4, .3), BLUE[4], only=True)


def alloy_sheet(c):
    sheets(c, YELLOW, 4)
    c.flat(poly((22, 9.5), (23.6, 9.5), (20.2, 17.5), (18.6, 17.5)), PURPLE[3], only=True)


def copper_sheet(c):
    sheets(c, ORANGE, 3)
    c.flat(poly((23.4, 8.4), (26.6, 8.4), (25.6, 11.4)), TEAL[3], only=True)
    text(c, 18.4, 15, BROWN[2], 3, 1.5)


def aluminium_sheet(c):
    sheets(c, WHITE, 4)
    for x in (21.4, 22.8, 24.2):
        c.flat(line(x, 9.6, x - 3, 17.4, .2), WHITE[2], only=True)


def tungsten_sheet(c):
    sheets(c, GUN, 2)
    c.flat(poly((22, 9.5), (23.6, 9.5), (20.2, 17.5), (18.6, 17.5)), TEAL[3], only=True)


def uranium_sheet(c):
    """Dull and greenish, with a yellow warning stripe over one corner."""
    sheets(c, GREEN, 2)
    c.flat(poly((20.6, 8.4), (23, 8.4), (19.2, 18.6), (16.8, 18.6)), YELLOW[4], only=True)
    c.flat(line(23.6, 9.6, 20.4, 18, .25), GUN[1], only=True)


def uranium_ore(c):
    def veins(c):
        for p in (((8, 12), (12, 9.4), (16.6, 11), (15, 14.4), (9.6, 15.4)), ((18, 17.6), (23, 15.4), (26, 18.6), (21.4, 21)),
                  ((7, 22), (11.4, 21), (13.6, 24), (8.4, 26))):
            c.add(poly(*p), YELLOW, 3, round=1.6)
        for x, y, r in ((13.4, 19, 1.5), (22.6, 24, 1.3), (17, 8.8, 1)):
            c.add(circle(x, y, r), GREEN, 3, round=1.2)
        c.dot(YELLOW[5], (10, 12), (14, 12), (22, 17), (10, 23))
        c.dot(GREEN[5], (13, 18), (22, 23))
    ore(c, veins)


def carbon_rock(c):
    """Black lumps, wet with tar."""
    c.add(poly((15, 15), (20, 12), (26, 17), (27.4, 25), (22, 27), (15, 25)), GUN, 1, round=3)
    c.add(poly((6, 14), (12, 7), (18, 8), (21, 15), (19, 23), (10, 24), (5, 20)), GUN, 2, round=4)
    c.add(poly((5, 22), (9, 19), (14, 21), (15, 27), (6, 27.4)), GUN, 1, round=2.6)
    for a in (((7, 14.4), (11, 13), (13, 9)), ((11, 13), (13.4, 17), (11, 22)), ((19, 13.8), (21, 18), (26, 20))):
        c.flat(path(a, .3), GUN[0], only=True)
    c.flat(poly((12.4, 8.6), (15.4, 8.8), (12, 12.4), (10, 12.4)), GUN[5], only=True)
    c.flat(poly((20.4, 13.6), (22, 14.2), (19.4, 17), (18.4, 16.4)), GUN[4], only=True)
    c.flat(circle(8.6, 23, .9), GUN[5], only=True)
    c.add(curve((17.4, 17), (18.2, 21), (17.6, 25.6), 1.2), BROWN, 1, round=1)
    c.flat(line(17.2, 18, 17.6, 23.6, .25), BROWN[4], only=True)
    specks(c, box(4, 6, 28, 28), 14, GUN[4], GUN[0], seed=7)


def quartz_wafer(c):
    """Clear through."""
    wafers(c, GLASS, 4)


def plastic_sheet(c):
    for dy in (6, 3, 0):
        c.add(poly((8, 8 + dy), (27, 8 + dy), (24, 19 + dy), (5, 19 + dy)),
              WHITE, 3 if dy else 4, round=1)
    c.flat(poly((13, 9.5), (17, 9.5), (13, 17.5), (9, 17.5)), WHITE[6])
    c.flat(line(19, 9.6, 15.4, 17.4, .35), WHITE[6], only=True)
    c.flat(poly((24, 8), (27, 8), (25.8, 11)), WHITE[2], only=True)
    for dy in (3, 6):
        c.flat(line(6, 18 + dy, 23, 18 + dy, .25), WHITE[6], only=True)
    text(c, 18, 15.5, WHITE[2], 4)


def capacitor(c):
    c.add(line(13, 24, 13, 29, .7), STEEL, 4, round=.6).add(line(19, 24, 19, 27.6, .7), STEEL, 4, round=.6)
    c.add(box(9, 6, 23, 25, 2), BLUE, 3, round=3)
    c.add(ellipse(16, 7, 7, 2.6), STEEL, 4, round=1)
    c.flat(line(12.4, 7, 19.6, 7, .3), STEEL[2]).flat(line(16, 5.2, 16, 8.8, .3), STEEL[2])
    c.add(box(9, 22.4, 23, 25.6, 1), GUN, 3, round=1.4)
    c.flat(box(19, 10.4, 21.6, 22.2), WHITE[5], only=True)
    for y in (12, 15.4, 18.8):
        c.rect(19.5, y, 1.5, .5, BLUE[1])
    c.rect(10.5, 11, .5, 10, BLUE[6]).rect(11.5, 11, .5, 6, BLUE[5])
    text(c, 12.6, 12, BLUE[6], 5, 3.5, 4.5)
    c.flat(poly((15, 16), (12.6, 19.4), (14.4, 19.4), (13.6, 21.8), (16.8, 18.2), (15, 18.2)), YELLOW[5])


def micro_manipulator(c):
    c.add(box(6, 21, 18, 28, 1.4), GUN, 3, round=1.6)
    c.add(line(12, 22, 12, 15, 2.2), ORANGE, 3, round=2)
    c.add(line(12, 14.6, 19.4, 8.6, 1.9), ORANGE, 4, round=1.8)
    c.add(circle(12, 14.6, 2.8), STEEL, 4, round=1.6)
    c.add(circle(19.6, 8.6, 2.3), STEEL, 4, round=1.4)
    for hand in ((22.6, 10.4), (21, 12.4)):
        c.add(line(20.4, 9.4, *hand, .8), STEEL, 4, round=.7)
    c.add(line(22.6, 10.4, 24.2, 15.4, .7), STEEL, 5, round=.6)
    c.add(line(21, 12.4, 22.6, 16, .7), STEEL, 3, round=.6)
    c.flat(circle(12, 14.6, 1), GUN[1]).flat(circle(19.6, 8.6, .8), GUN[1])
    c.flat(line(12.8, 12.6, 17.6, 8.6, .3), ORANGE[6], only=True).rect(10.5, 17.5, .5, 3, ORANGE[5])
    screws(c, GUN, (7.5, 22.5), (15.5, 22.5), (7.5, 25.5), (15.5, 25.5))
    c.rect(10, 25, 4, 1, TEAL[4]).pin(TEAL[6], (10, 25))
    c.add(circle(24, 19, 1.1), YELLOW, 4, round=.8)


def scanning_module(c):
    c.add(box(6, 9, 26, 25, 1.6), GUN, 3, round=2)
    c.add(circle(14.4, 17, 6.6), STEEL, 4, round=1.6)
    c.add(circle(14.4, 17, 5), TEAL, 2, round=3)
    c.flat(ring(14.4, 17, 3.4, .5), TEAL[4]).flat(circle(14.4, 17, 1.5), TEAL[5])
    c.flat(arc(14.4, 17, 4.2, .6, 190, 270), TEAL[6], only=True)
    c.pin(WHITE[6], (13.5, 16), (14, 16), (13.5, 16.5))
    c.rect(22.5, 12, 1.5, 1.5, GREEN[5]).rect(22.5, 15, 1.5, 1.5, YELLOW[4])
    ribs(c, 21.5, 18.5, 3, 4, GUN, 3)
    screws(c, GUN, (7, 10), (24, 10), (7, 23), (24, 23))
    for x in range(9, 24, 3):
        c.add(box(x, 25, x + 1.4, 27.6), YELLOW, 4, round=.5)


def laser_emitter(c):
    c.add(line(9, 24.6, 17.6, 14.6, 4.2), GUN, 3, round=3)
    for i in range(4):
        x, y = 9.4 + i * 2.1, 24 - i * 2.4
        c.flat(line(x - 2.8, y - 2.4, x + 2.8, y + 2.4, .45), GUN[1], only=True)
        c.flat(line(x - 2.2, y - 2.9, x + 3.4, y + 1.9, .25), GUN[5], only=True)
    c.add(line(17.8, 14.4, 21.4, 10.2, 3.4), STEEL, 4, round=2.4)
    c.add(line(21.6, 10, 23.4, 7.9, 2.5), RED, 3, round=2)
    c.flat(circle(23.8, 7.5, 1.6), RED[5]).flat(circle(24, 7.2, .8), WHITE[6])
    c.flat(line(17, 12.4, 20, 8.9, .3), STEEL[6], only=True)
    c.add(curve((8, 26), (5, 28.4), (4.6, 24.6), .8), YELLOW, 4, round=.7)
    screws(c, STEEL, (17.5, 15), (20.5, 11.5))


def matter_bin(c):
    c.add(poly((6, 11), (26, 11), (24, 28), (8, 28)), STEEL, 3, round=2)
    c.add(poly((8, 5.6), (24, 5.6), (27, 11.6), (5, 11.6)), STEEL, 4, round=1)
    c.flat(poly((9.6, 7), (22.4, 7), (24.2, 10.4), (7.8, 10.4)), GUN[1])
    c.flat(poly((9.8, 8.6), (22.4, 8.6), (23.4, 10.4), (8.6, 10.4)), ORANGE[3])
    specks(c, poly((9.8, 8.6), (22.4, 8.6), (23.4, 10.4), (8.6, 10.4)), 12, ORANGE[5], ORANGE[1])
    for x in (11, 15.4, 19.8):
        c.add(box(x - .9, 13.4, x + 1.9, 22, .4), STEEL, 2, round=.8)
    c.add(box(11, 23.4, 21, 26.6, .5), YELLOW, 4, round=.8)
    for x in range(12, 20, 3):
        c.flat(poly((x, 26.4), (x + 1.4, 23.6), (x + 2.8, 23.6), (x + 1.4, 26.4)), GUN[1], only=True)
    screws(c, STEEL, (7.5, 13), (23.5, 13), (9, 25.5), (22, 25.5))


def chassis(c):
    outer = poly((8, 6), (24, 6), (28, 25), (4, 25))
    c.add(cut(outer, poly((10.6, 9), (15, 9), (15, 21.6), (7.8, 21.6)), poly((17, 9), (21.4, 9), (24.2, 21.6), (17, 21.6))),
          STEEL, 4, round=1.4)
    c.add(line(10, 9.6, 14.6, 21, .7), GUN, 4, round=.6).add(line(22, 9.6, 17.4, 21, .7), GUN, 4, round=.6)
    c.add(box(4, 24, 28, 27.6, .8), STEEL, 3, round=1.2)
    c.add(circle(16, 15, 2.6), ORANGE, 3, round=1.4)
    c.flat(circle(16, 15, 1), GUN[1])
    screws(c, STEEL, (8.5, 7), (22.5, 7), (15.5, 7), (5, 22.5), (26, 22.5), (15.5, 22.5))
    ribs(c, 8, 25.5, 16, 1, STEEL, 3)
    text(c, 18.5, 25.5, STEEL[1], 4)
