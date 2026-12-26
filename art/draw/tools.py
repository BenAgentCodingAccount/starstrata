"""Tools. Long things lie from lower left (handle) to upper right (head)."""
from kit import *


def wrench(c):
    jaw = cut(circle(22.5, 9.5, 5), turned(box(20.6, 1, 24.4, 9.6), 22.5, 9.5, 45))
    eye = cut(circle(8.5, 23.5, 3.6), circle(8.5, 23.5, 1.5))
    c.add(line(9.5, 22.5, 20, 12, 2), STEEL, 4, round=2, sep=False)
    c.add(jaw, STEEL, 4, round=1.8, sep=False)
    c.add(eye, STEEL, 4, round=1.6, sep=False)
    c.flat(line(12, 20.6, 17.6, 15, .5), STEEL[2])
    c.flat(line(12.4, 20.9, 18, 15.3, .3), STEEL[5])
    threads(c, 9.2, 20.6, 11.4, 22.8, .1, 2, STEEL[2])
    text(c, 14.5, 17, STEEL[1], 1)
    c.flat(line(20, 6.4, 18.8, 9, .35), STEEL[6], only=True)


def screwdriver(c):
    c.add(line(14, 18, 24.5, 7.5, 1.1), STEEL, 4, round=1.1)
    c.add(line(24, 8, 25.6, 6.4, 1.3, .8), STEEL, 5, round=1)
    c.add(line(8, 24, 14.2, 17.8, 3.1, 2.7), YELLOW, 3, round=3)
    c.flat(line(8.6, 21.6, 12.4, 17.8, .5), YELLOW[5])
    c.flat(line(9.8, 25, 14.4, 20.4, .5), YELLOW[1])
    c.add(line(14.2, 17.8, 15.2, 16.8, 2.1), GUN, 3, round=1.5)
    threads(c, 9.4, 22.6, 12.8, 19.2, 2.4, 4, YELLOW[2])
    c.flat(line(7.4, 22, 11.8, 17.6, .4), YELLOW[6], only=True)
    c.flat(circle(7.4, 24.8, .9), GUN[2], only=True)
    threads(c, 23.6, 8.4, 24.8, 7.2, 1, 2, STEEL[2])


def crowbar(c):
    c.add(line(9, 24, 21, 12, 1.7), RED, 3, round=1.7, sep=False)
    c.add(curve((21, 12), (25.5, 7.5), (21, 5.6), 1.7, 1.2), RED, 3, round=1.7, sep=False)
    c.add(curve((9, 24), (7.4, 25.6), (6, 24.4), 1.6, 1.2), STEEL, 4, round=1.6, sep=False)
    c.add(line(20.6, 5.5, 19.5, 6, 1.2, .8), STEEL, 5, round=1.2, sep=False)
    c.flat(line(9.6, 22.4, 20, 11.2, .4), RED[5], only=True)
    threads(c, 10.4, 22.6, 14, 18.6, 1.5, 6, RED[1])
    c.flat(line(6.6, 25, 8.6, 24.4, .35), STEEL[6], only=True)
    c.flat(line(20, 5.2, 21, 5, .3), STEEL[2], only=True)


def welding_tool(c):
    c.add(line(8.5, 14, 8.5, 23, 3.4), RED, 3, round=3.4)
    c.add(box(6, 9, 11, 12, 1), STEEL, 4, round=1)
    c.add(curve((8.5, 9), (9, 5.5), (14, 8.5), 1), GUN, 4, round=1)
    c.add(poly((15, 14), (20, 14), (17, 26), (12, 25)), GUN, 3, round=1.6)
    c.add(box(11, 8, 22, 14.5, 2), ORANGE, 3, round=2)
    c.add(curve((21, 10.5), (25, 9.5), (26.4, 13), 1.4, 1), STEEL, 4, round=1.4)
    c.add(circle(26.6, 15.6, 1.6), BLUE, 5, round=1.6, sep=False)
    c.rect(12.5, 12.5, 7.5, .5, ORANGE[1]).rect(12.5, 13, 7.5, .5, ORANGE[4])
    c.rect(6.5, 16.5, 4, 4.5, WHITE[4]).rect(6.5, 16.5, 4, .5, WHITE[6]).rect(6.5, 20.5, 4, .5, WHITE[2])
    c.rows(7, 17.5, ["...a..", "..aba.", ".abba.", ".abca.", "..aa.."], {"a": RED[3], "b": ORANGE[4], "c": YELLOW[5]}, .5)
    c.rect(5.5, 14.5, 6, .5, RED[1]).rect(5.5, 22.5, 6, .5, RED[1])
    ribs(c, 7, 10, 0, 4, STEEL, 4, 1, 1.5)
    ribs(c, 13, 9.5, 0, 3, ORANGE, 3, 1, 2)
    threads(c, 16.6, 17.4, 14.6, 24.4, 2.2, 5, GUN[1])
    c.add(curve((19, 14.6), (21, 17), (17.6, 18.4), .55), STEEL, 4, round=.5)
    c.add(line(18.4, 14.6, 18, 17, .5), RED, 4, round=.5)
    c.flat(circle(18.4, 10.6, 1.6), GUN[1]).flat(circle(18.4, 10.6, 1.2), WHITE[5]).flat(line(18.4, 10.8, 19, 10, .3), RED[3])
    c.add(box(21, 8.6, 23, 12.6, .5), GUN, 4, round=.8)
    c.flat(ellipse(26.6, 15, .7, 1.1), BLUE[6])


def multitool(c):
    c.add(line(12, 5, 12, 11, 1.1), RED, 3, round=1)
    c.add(line(20, 5, 20, 11, 1.1), GUN, 3, round=1)
    c.add(box(8, 9, 24, 28, 2.5), YELLOW, 3, round=2.2)
    c.add(box(10.5, 11.5, 21.5, 18.5, .8), GUN, 1, round=0)
    c.rows(12, 12.5, ["......a.........", ".....a.a........", ".....a.a....a...", "aaaaa...a..a.aaa", "........a.a.....", ".........a......"], {"a": GREEN[5]}, .5)
    text(c, 12, 16.5, GREEN[3], 5, 3)
    c.add(circle(16, 23, 3), GUN, 3, round=2)
    c.flat(line(16, 23, 17.6, 21.4, .5), WHITE[5])
    c.dot(RED[4], (11, 21)).dot(GREEN[4], (20, 21))
    threads(c, 12, 6, 12, 8, 1, 3, RED[1])
    threads(c, 20, 6, 20, 8, 1, 3, GUN[1])
    for a in range(8):
        c.flat(turned(box(15.75, 18.6, 16.25, 19.6), 16, 23, a * 45), YELLOW[1])
    c.rect(17.5, 12, 3.5, .5, GREEN[2])
    screws(c, YELLOW, (9, 10), (22, 10), (9, 26), (22, 26))
    c.rect(8.5, 13, .5, 10, YELLOW[5])


def flashlight(c):
    c.add(line(8, 24, 18, 14, 2.6), GUN, 3, round=2.6)
    c.add(poly((15.5, 12.4), (20.4, 5.6), (26.4, 11.6), (19.6, 16.5)), GUN, 4, round=1.8)
    c.add(turned(ellipse(23.4, 8.6, 2, 4.4), 23.4, 8.6, -45), YELLOW, 6, round=1)
    c.flat(line(11.4, 18.8, 13, 17.2, .8), RED[4])
    for i in (0, 2):
        c.flat(line(7.4 + i, 22.6 - i, 9.6 + i, 24.8 - i, .45), GUN[1])
    threads(c, 9.6, 22.4, 11, 21, 2.2, 4, GUN[1])
    threads(c, 14.4, 17.6, 16, 16, 2.2, 3, GUN[1])
    c.flat(line(17, 11.6, 20.4, 7.4, .4), GUN[6], only=True)
    c.flat(turned(ellipse(23.4, 8.6, 1, 2.6), 23.4, 8.6, -45), WHITE[6])
    c.flat(circle(12.2, 18, .4), RED[6])


def extinguisher(c):
    c.add(curve((17, 9), (24.5, 8), (23.4, 19), 1.2), GUN, 3, round=1)
    c.add(line(23.4, 19, 23, 24, 1.6, 2), GUN, 2, round=1.4)
    c.add(box(9, 10, 20, 28, 4), RED, 3, round=4.5)
    c.add(box(12, 7, 17, 11, 1), STEEL, 4, round=1)
    c.add(line(11.5, 7.5, 18.5, 5, 1.1), GUN, 4, round=1)
    c.add(box(9, 16, 20, 22), WHITE, 4, round=3, sep=False)
    c.rows(12, 17, ["....a.....", "...aa..a..", "..aba.aa..", ".aabbaaba.", ".abbcbbba.", ".abccccba.", "..abcccba.", "...aaaaa.."], {"a": RED[3], "b": ORANGE[4], "c": YELLOW[5]}, .5)
    c.rect(9.5, 16.5, 10, .5, WHITE[2]).rect(9.5, 21, 10, .5, WHITE[2])
    c.rect(9.5, 24, 10, .5, RED[1]).rect(9.5, 24.5, 10, .5, RED[4])
    text(c, 11.5, 25.5, RED[5], 5, 3)
    c.flat(circle(14.5, 9, 1.4), GUN[1]).flat(circle(14.5, 9, 1), WHITE[5]).flat(line(14.5, 9.2, 15, 8.4, .25), RED[3])
    threads(c, 23.6, 14, 23.4, 18, 1.1, 4, GUN[1])
    c.add(ring(19, 6.4, 1.1, .7), YELLOW, 4, round=0)


def fire_axe(c):
    c.add(line(7.5, 25, 20, 9.5, 1.4), RED, 3, round=1.4)
    c.add(line(7.3, 25.2, 11, 20.6, 1.7), YELLOW, 3, round=1.6, sep=False)
    c.add(poly((16, 6), (20, 4.6), (22.4, 8), (19.6, 11.6), (15.8, 9.6)), RED, 2, round=1.2)
    c.add(poly((19.6, 6.6), (22.6, 3.4), (26.2, 6.4), (27.4, 11), (26, 15), (20, 11.6)), STEEL, 4, round=1.6)
    c.flat(curve((23, 4.2), (27.4, 7.6), (25.8, 14.2), .6), STEEL[6], only=True)
    threads(c, 8, 24.4, 10.4, 21.4, 1.6, 4, YELLOW[1])
    c.flat(line(11.6, 18.8, 17.4, 11.6, .35), RED[5], only=True)
    screws(c, RED, (17.5, 7), (19, 9), base=3)
    c.flat(curve((21.6, 6.8), (24.4, 9), (24, 12.6), .35), STEEL[2], only=True)


def mop(c):
    c.add(line(24.5, 5.5, 13.4, 19, 1.1), BROWN, 4, round=1)
    c.add(poly((10, 17.4), (13.4, 15.8), (16.8, 19.8), (14.4, 22.2)), BLUE, 3, round=1.4)
    for (a, b, d) in ((12, 19, 6), (13.6, 20.6, 9), (15, 22, 13)):
        c.add(curve((a, b), (a - 4, b + 3), (d, 27), 1.7), WHITE, 4, round=1.7)
    c.add(curve((10.6, 18), (6.4, 20), (5.6, 24), 1.6), WHITE, 4, round=1.6)
    threads(c, 16, 15.8, 18, 13.4, 1, 3, BROWN[2])
    c.flat(line(23.8, 5.8, 15, 16.5, .3), BROWN[5], only=True)
    for p in (((10, 20), (7, 23), (6.4, 26)), ((12, 21.6), (9.4, 24), (9.2, 26.6)), ((14, 22.4), (12, 25), (12.6, 27))):
        c.flat(curve(*p, .3), WHITE[2], only=True)
    screws(c, BLUE, (12, 17.4), (14, 19.6), base=3)


def bucket(c):
    c.add(arc(16, 11, 8.6, 1.4, 180, 360), STEEL, 4, round=.8)
    c.add(poly((6.6, 12), (25.4, 12), (22.8, 27), (9.2, 27)), BLUE, 3, round=4)
    c.add(ellipse(16, 12, 9.8, 3.2), BLUE, 5, round=.8)
    c.flat(ellipse(16, 12.4, 8, 2), TEAL[3])
    c.flat(line(12, 12.5, 17, 12.5, .5), TEAL[5])
    c.rect(8.5, 17.5, 15.5, .5, BLUE[1]).rect(8.5, 18, 15.5, .5, BLUE[4])
    c.rect(9.5, 24, 13, .5, BLUE[1]).rect(9.5, 24.5, 13, .5, BLUE[4])
    c.flat(line(9, 14.8, 10.6, 25, .4), BLUE[5], only=True)
    c.add(line(13, 2.6, 19, 2.6, .9), RED, 3, round=.9)
    for x in (7.4, 24.6):
        c.add(circle(x, 12, 1.1), STEEL, 5, round=1)
    for x, y in ((13, 12), (18, 13), (20, 11.6)):
        c.add(circle(x, y, .8), GLASS, 5, round=.6, sep=False)
    c.flat(line(17, 11.4, 21, 11.4, .25), TEAL[5])


def soap(c):
    c.add(box(6, 14, 26, 25, 4), FLESH, 4, round=3)
    c.flat(box(10, 16.4, 22, 20.4, 1.6), FLESH[3])
    c.flat(box(11, 17.4, 21, 20.4, 1), FLESH[5])
    for x, y, r in ((22.5, 11, 2.6), (17.4, 9.4, 1.8), (26, 15, 1.7)):
        c.add(circle(x, y, r), GLASS, 5, round=1)
        c.flat(circle(x + .3, y + .3, r - 1.1), GLASS[4])
    c.flat(line(9, 15.2, 21, 15.2, .35), FLESH[6], only=True)
    text(c, 13, 18.5, FLESH[2], 6)
    c.flat(circle(22, 10, .5), WHITE[6]).flat(circle(17, 8.8, .4), WHITE[6]).flat(circle(25.5, 14.4, .4), WHITE[6])
    specks(c, box(7, 21, 25, 24), 8, FLESH[5], FLESH[3])


def spray_bottle(c):
    c.add(poly((12, 11), (19, 11), (23, 17), (23, 28), (8, 28), (8, 17)), TEAL, 4, round=3)
    c.flat(both(poly((12, 11), (19, 11), (23, 17), (23, 28), (8, 28), (8, 17)), box(8.6, 20, 22.4, 27.4)), TEAL[3])
    c.rect(9, 19, 13, 1, TEAL[6])
    c.add(poly((10, 5), (21, 5), (22, 9), (14, 11.6), (14, 9), (10, 8)), WHITE, 4, round=1.2)
    c.add(curve((21, 9), (24, 10), (23, 14), 1), RED, 3, round=1)
    c.add(box(6.6, 5, 10, 7.6, .4), RED, 3, round=1)
    c.rect(9.5, 16, 1, 3, TEAL[6]).rect(9.5, 20.5, .5, 5.5, TEAL[6])
    c.add(box(11.5, 20.5, 21, 26, .5), WHITE, 5, round=.5)
    c.rect(11.5, 20.5, 9.5, 1.5, BLUE[3])
    text(c, 12.5, 23, WHITE[2], 5, 4)
    c.flat(poly((18.6, 22.6), (20, 24.6), (17.2, 24.6)), BLUE[4])
    ribs(c, 12.5, 9.5, 0, 6, WHITE, 3, 1, 1.5)
    c.flat(circle(17, 17.4, .7), TEAL[6]).flat(circle(14.4, 18, .4), TEAL[6])
    c.rect(6.5, 6, .5, 1, RED[1])


def duct_tape(c):
    c.add(cut(circle(15, 16, 10.4), circle(15, 16, 4.6)), STEEL, 4, round=2.4)
    c.flat(cut(circle(15, 16, 5.8), circle(15, 16, 4.6)), BROWN[4])
    c.flat(arc(15, 16, 5.2, 1.1, 180, 290), BROWN[2])
    c.flat(ring(15, 16, 8, .8), STEEL[3], only=True)
    c.add(poly((18, 23.6), (26, 22.6), (27, 26), (19, 26.6)), STEEL, 4, round=1)
    for r in (6.8, 9.3):
        c.flat(ring(15, 16, r, .35), STEEL[3], only=True)
    c.flat(arc(15, 16, 9.4, .5, 190, 260), STEEL[6], only=True)
    threads(c, 20, 25.2, 26, 24.4, 1.8, 6, STEEL[3])
    text(c, 12.5, 11.5, BROWN[1], 1)


def toolbox(c):
    c.add(cut(box(11, 5.5, 21, 14, 2), box(13, 7.5, 19, 14, 1)), GUN, 4, round=1)
    c.add(box(5, 10.5, 27, 16, 1.5), RED, 4, round=1.4)
    c.add(box(5, 15, 27, 27, 1), RED, 3, round=1.4)
    c.add(box(13.5, 13.5, 18.5, 18.5, .6), STEEL, 4, round=1)
    c.rect(6, 23.5, 20, .5, RED[1]).rect(6, 24, 20, .5, RED[4])
    c.rect(6, 12, 20, .5, RED[5])
    c.rect(14.5, 15.5, 3, 1.5, STEEL[2]).rect(15.5, 15.5, 1, 1, INK)
    screws(c, RED, (6, 16.5), (25, 16.5), (6, 25), (25, 25), base=3)
    c.add(box(19.5, 19, 25, 22.5, .4), WHITE, 5, round=.4)
    text(c, 20, 20, WHITE[2], 4, 3)
    threads(c, 14, 6.4, 18, 6.4, .9, 6, GUN[1])
    for x in (8, 22):
        c.add(box(x, 13.5, x + 2.5, 16.5, .4), STEEL, 4, round=.6)


def toolbelt(c):
    c.add(cut(ellipse(16, 13, 11.4, 6.4), ellipse(16, 11.4, 8.6, 3.8)), BROWN, 4, round=1.6)
    c.add(line(9, 11, 9, 17, 1.2), STEEL, 4, round=1)
    c.add(line(23, 11, 23, 17, 1.2), RED, 3, round=1)
    c.add(box(6, 16, 12.4, 26, 1.4), BROWN, 3, round=1.4)
    c.add(box(19.6, 16, 26, 26, 1.4), BROWN, 3, round=1.4)
    c.add(box(6, 16, 12.4, 19.4, 1), BROWN, 4, round=1)
    c.add(box(19.6, 16, 26, 19.4, 1), BROWN, 4, round=1)
    c.add(box(13.4, 16, 18.6, 21.4, .8), YELLOW, 3, round=1)
    c.flat(box(15, 17.6, 17, 19.6), BROWN[1])
    screws(c, YELLOW, (8.8, 19.5), (22.3, 19.5))
    for x in (6, 19.6):
        stitches(c, BROWN[5], (x + 1, 20.8), (x + 1, 24.8), (x + 5.4, 24.8), (x + 5.4, 20.8))
    stitches(c, BROWN[5], (7, 9.6), (12, 7.6), (20, 7.6), (25, 9.6))
    c.rect(16, 18.5, 1.5, .5, YELLOW[1])
    c.flat(circle(9, 11, .5), STEEL[1])
    c.add(line(25, 13, 25, 17, .7), YELLOW, 4, round=.6)


def stun_baton(c):
    c.add(line(7.6, 24.4, 13, 19, 2.3), GUN, 2, round=2.2)
    c.add(line(13, 19, 22, 10, 1.8), STEEL, 3, round=1.8)
    c.add(turned(box(9.6, 17.6, 17, 20), 13.3, 18.8, 45), YELLOW, 3, round=1)
    c.add(line(22, 10, 24.4, 7.6, 2.5), GUN, 3, round=2)
    c.add(circle(24.6, 7.4, 2), BLUE, 5, round=1.6)
    c.dot(BLUE[5], (27, 3), (28, 4), (21, 4), (28, 9), (20, 5), (28, 12))
    c.dot(WHITE[6], (24, 6))
    threads(c, 8.4, 23.6, 12, 20, 2, 5, GUN[4])
    c.flat(line(13.4, 17.4, 20.6, 10.2, .35), STEEL[6], only=True)
    c.flat(path([(22.6, 5), (24, 4), (23.6, 2.8), (25.6, 2.4)], .3), BLUE[5])
    c.flat(path([(26.8, 8), (28, 8.8), (27.6, 10), (29, 10.6)], .3), BLUE[5])
    lamp(c, 16.4, 15.6, GREEN, .7)
    c.flat(circle(24, 6.8, .8), WHITE[6])


def paper(c):
    c.add(poly((8, 5), (20, 5), (24, 9), (24, 27), (8, 27)), WHITE, 5, round=1)
    c.add(poly((20, 5), (24, 9), (20, 9)), WHITE, 3, round=.6)
    c.rect(10.5, 8, 6, 1, BLUE[3])
    text(c, 10.5, 11, WHITE[2], 11, 10, 11.5, 7, step=1.5)
    c.flat(ring(20.6, 23.4, 1.8, .6), RED[4])
    text(c, 10.5, 18, WHITE[2], 11, 11, 9, step=1.5, seed=2)
    c.flat(path([(10.6, 24.6), (12, 23.4), (12.6, 25), (14, 23.8), (15.6, 24.6)], .28), BLUE[2])
    c.rect(8, 15, 16, .5, WHITE[4])


def pen(c):
    c.add(line(9.5, 22.5, 22.6, 9.4, 1.9), BLUE, 3, round=1.8)
    c.add(line(22.4, 9.6, 24.6, 7.4, 1.7), STEEL, 5, round=1.5)
    c.add(poly((8, 22), (10.4, 24.2), (6.4, 26)), STEEL, 4, round=.8)
    c.flat(line(20.6, 13.4, 24, 10, .5), STEEL[5])
    c.flat(line(9.6, 21.2, 21.6, 9.2, .35), BLUE[6], only=True)
    threads(c, 10, 22, 12, 20, 1.7, 4, BLUE[1])
    c.flat(line(6.6, 25.8, 8, 24.4, .3), INK, only=True)
    c.flat(circle(24.6, 7.4, .5), STEEL[2])


def radio(c):
    c.add(line(11, 4, 11, 12, 1.1), GUN, 3, round=1)
    c.add(box(8, 10, 24, 28, 2), OLIVE, 3, round=2)
    c.add(box(16.6, 7.6, 21.4, 11, 1), GUN, 4, round=1)
    c.add(box(10.6, 12.6, 21.4, 17.6, .6), GREEN, 5, round=0)
    text(c, 11.5, 13.5, GREEN[1], 6, 4, 5, step=1.5)
    ribs(c, 10.5, 19.5, 7.5, 6, OLIVE, 3, 1)
    c.add(circle(20.6, 22.6, 1.4), RED, 4, round=1)
    for i in range(4):
        c.rect(18 + i * .75, 16.5 - i * .5, .5, .5 + i * .5, GREEN[1])
    threads(c, 11, 5, 11, 8, 1, 4, GUN[1])
    ribs(c, 17.5, 8.5, 0, 3, GUN, 4, 1, 1.5)
    screws(c, OLIVE, (9, 11), (22, 11), (9, 26), (22, 26))
    c.pin(RED[6], (20, 22)).rect(18, 25, 4, .5, YELLOW[4])


def data_disk(c):
    c.add(poly((6, 6), (23, 6), (26, 9), (26, 27), (6, 27)), BLUE, 2, round=1.4)
    c.add(box(11, 6, 21, 13), STEEL, 4, round=1)
    c.flat(box(17, 7.4, 19, 12), GUN[1])
    c.add(box(9, 16.6, 23, 27), WHITE, 5, round=.6)
    c.rect(9.5, 17, 13, 1.5, TEAL[3])
    text(c, 11, 20, WHITE[2], 10, 8, 9, step=1.5)
    c.rect(12, 7, 4, .5, STEEL[6]).rect(17.5, 8, .5, 3.5, INK)
    c.rect(7, 25, 1, 1, INK).rect(24, 25, 1, 1, INK)
    c.rect(7, 8, .5, 16, BLUE[4])
    c.rows(23, 14, ["a", "aa", "a"], {"a": BLUE[4]}, .5)
