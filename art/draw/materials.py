"""What things are built from, and what they are built out of."""
from kit import *


def steel_sheet(c):
    for dy in (6, 3, 0):
        c.add(poly((8, 8 + dy), (27, 8 + dy), (24, 19 + dy), (5, 19 + dy)),
              STEEL, 3 if dy else 4, round=1)
    c.flat(poly((13, 9.5), (17, 9.5), (13, 17.5), (9, 17.5)), STEEL[5])
    c.flat(poly((19, 9.5), (20.5, 9.5), (16.5, 17.5), (15, 17.5)), STEEL[5])


def metal_sheets(c):
    for dy in (6, 3, 0):
        c.add(poly((8, 8 + dy), (27, 8 + dy), (24, 19 + dy), (5, 19 + dy)),
              HULL, 4 if dy else 5, round=1)
    for x, y in ((9, 10), (24, 10), (7, 17), (21, 17)):
        c.dot(HULL[2], (x, y))


def glass_sheet(c):
    for dy in (5, 0):
        c.add(poly((8, 8 + dy), (27, 8 + dy), (24, 20 + dy), (5, 20 + dy)),
              GLASS, 3 if dy else 4, round=1)
    c.flat(poly((12, 9.5), (17, 9.5), (13, 18.5), (8, 18.5)), GLASS[5])
    c.flat(poly((19, 9.5), (20.5, 9.5), (16.5, 18.5), (15, 18.5)), GLASS[5])


def glass_shard(c):
    c.add(poly((9, 25), (12, 13), (18, 5), (19, 14), (15, 24)), GLASS, 4, round=1.2)
    c.add(poly((17, 26), (20, 17), (25, 13), (24, 21)), GLASS, 3, round=1)
    c.add(poly((5, 21), (8, 16), (9, 22), (6, 25)), GLASS, 3, round=1)
    c.flat(poly((13, 14), (17, 8), (15, 17), (12, 22)), GLASS[6])


def cable_coil(c):
    c.add(cut(ellipse(16, 18, 10.5, 7.5), ellipse(16, 17, 4, 2.4)), YELLOW, 3, round=3)
    c.add(cut(ellipse(16, 14.5, 10.5, 7.5), ellipse(16, 14, 4, 2.4)), YELLOW, 4, round=3)
    for r in (6, 8.2):
        c.flat(cut(ellipse(16, 14.4, r + .5, r * .68 + .4), ellipse(16, 14.4, r - .4, r * .68 - .4)),
               YELLOW[2], only=True)
    c.add(curve((22, 21), (27, 24), (25, 26.5), 1.1), YELLOW, 4, round=1)
    c.dot(BROWN[4], (25, 27), (24, 27))


def wire_coil(c):
    c.add(box(7, 8, 25, 25), RED, 3, round=4)
    for y in range(10, 24, 2):
        c.rect(7, y, 18, 1, RED[2])
    c.shift(box(9, 8, 12, 25), 1)
    for y0 in (5.6, 23.4):
        c.add(box(5, y0, 27, y0 + 3.4, 1.4), GUN, 4, round=1.4)
    c.add(curve((23, 20), (27.6, 20), (27.4, 16), .9), RED, 4, round=.8)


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


def scrap_metal(c):
    c.add(poly((6, 20), (13, 16), (17, 24), (8, 27)), BROWN, 3, round=1.4)
    c.add(poly((14, 17), (25, 14), (27, 24), (17, 27)), STEEL, 3, round=1.4)
    c.add(line(9, 10, 20, 21, 1.7), GUN, 4, round=1.6)
    c.add(cut(gear(20, 11, 6.2, 7), circle(20, 11, 2), box(20, 4, 28, 9)), BROWN, 4, round=1.6)
    c.dot(BROWN[4], (19, 23), (20, 22), (24, 18), (23, 17), (25, 20))
    c.dot(STEEL[5], (17, 19), (18, 18))


def box_(c):
    c.add(poly((8, 9), (24, 9), (27, 15), (5, 15)), SAND, 4, round=1)
    c.add(box(5, 14.6, 27, 27), SAND, 3, round=1.2)
    c.flat(poly((14.6, 9.4), (17.4, 9.4), (18, 15), (14, 15)), BROWN[5])
    c.flat(box(14, 15, 18, 19.4), BROWN[4])
    c.rect(6, 15, 8, 1, SAND[1]).rect(18, 15, 8, 1, SAND[1])
    c.rows(20, 21, ["..a..", ".aaa.", "..a..", "..a.."], {"a": SAND[1]})


def battery(c):
    c.add(box(12.5, 5, 19.5, 9, 1), STEEL, 4, round=1)
    c.add(box(9, 8, 23, 27, 2), GUN, 3, round=3)
    c.add(box(9, 13, 23, 22), YELLOW, 3, round=3, sep=False)
    c.flat(poly((17, 13.6), (12.6, 18.4), (15.4, 18.4), (14.4, 21.6), (19.2, 16.8), (16.4, 16.8),
                (18, 13.6)), GUN[1])


def fuel_canister(c):
    c.add(box(10, 5, 22, 9, 1.4), GUN, 4, round=1.2)
    c.add(box(8, 7.6, 24, 28, 2), GUN, 3, round=3)
    c.add(box(10.6, 11, 21.4, 24, 1), GREEN, 2, round=0)
    c.add(box(13, 12, 19, 23.4, 2.6), GREEN, 4, round=2.6, sep=False)
    c.flat(line(15, 14, 15, 21, .5), GREEN[6])
    c.rect(8, 9, 16, 1, YELLOW[3])
    for x in range(8, 24, 4):
        c.rect(x, 9, 2, 1, GUN[0])
        c.rect(x, 26, 2, 1, YELLOW[3])


def ore(c, veins):
    """A heap of rock with something in it."""
    c.add(poly((15, 15), (20, 12), (26, 17), (27.4, 25), (22, 27), (15, 25)), ROCK, 3, round=3)
    c.add(poly((6, 14), (12, 7), (18, 8), (21, 15), (19, 23), (10, 24), (5, 20)), ROCK, 4, round=4)
    c.add(poly((5, 22), (9, 19), (14, 21), (15, 27), (6, 27.4)), ROCK, 3, round=2.6)
    veins(c)


def iron_ore(c):
    def veins(c):
        for x, y, r in ((11.6, 13, 2.6), (16, 18.4, 2), (22.6, 19, 2.2), (9.4, 23.6, 1.7)):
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


def cut_flux_crystal(c):
    c.add(poly((10, 8), (22, 8), (27, 14), (16, 27), (5, 14)), BLUE, 3, round=.8)
    c.flat(poly((10, 8.6), (13, 14), (5.6, 14)), BLUE[5])
    c.flat(poly((10.6, 8.6), (21.4, 8.6), (19, 14), (13, 14)), BLUE[6])
    c.flat(poly((22, 8.6), (26.4, 14), (19, 14)), BLUE[4])
    c.flat(poly((5.6, 14), (13, 14), (16, 26.4)), BLUE[4])
    c.flat(poly((13, 14), (19, 14), (16, 26.4)), BLUE[5])
    c.flat(poly((19, 14), (26.4, 14), (16, 26.4)), BLUE[3])


def ingots(c, ramp, base):
    for x, y in ((4.6, 17), (15.6, 17), (10, 8)):
        c.add(poly((x + 2.4, y), (x + 9.4, y), (x + 11.4, y + 4), (x + .4, y + 4)), ramp, base + 1, round=.8)
        c.add(poly((x + .4, y + 3.6), (x + 11.4, y + 3.6), (x + 11, y + 9), (x + .8, y + 9)), ramp, base, round=.9)


def refined_titanium(c):
    ingots(c, STEEL, 4)


def refined_alloy(c):
    ingots(c, YELLOW, 3)
    for x, y in ((9, 24), (20, 24), (14, 15)):
        c.rect(x, y, 4, 1, PURPLE[3])


def plastic_sheet(c):
    for dy in (6, 3, 0):
        c.add(poly((8, 8 + dy), (27, 8 + dy), (24, 19 + dy), (5, 19 + dy)),
              WHITE, 3 if dy else 4, round=1)
    c.flat(poly((13, 9.5), (17, 9.5), (13, 17.5), (9, 17.5)), WHITE[6])
