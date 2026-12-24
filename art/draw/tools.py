"""Tools. Long things lie from lower left (handle) to upper right (head)."""
from kit import *


def wrench(c):
    jaw = cut(circle(22.5, 9.5, 5), turned(box(20.6, 1, 24.4, 9.6), 22.5, 9.5, 45))
    eye = cut(circle(8.5, 23.5, 3.6), circle(8.5, 23.5, 1.5))
    c.add(line(9.5, 22.5, 20, 12, 2), STEEL, 4, round=2, sep=False)
    c.add(jaw, STEEL, 4, round=1.8, sep=False)
    c.add(eye, STEEL, 4, round=1.6, sep=False)
    c.flat(line(12, 20.6, 17.6, 15, .5), STEEL[2])


def screwdriver(c):
    c.add(line(14, 18, 24.5, 7.5, 1.1), STEEL, 4, round=1.1)
    c.add(line(24, 8, 25.6, 6.4, 1.3, .8), STEEL, 5, round=1)
    c.add(line(8, 24, 14.2, 17.8, 3.1, 2.7), YELLOW, 3, round=3)
    c.flat(line(8.6, 21.6, 12.4, 17.8, .5), YELLOW[5])
    c.flat(line(9.8, 25, 14.4, 20.4, .5), YELLOW[1])
    c.add(line(14.2, 17.8, 15.2, 16.8, 2.1), GUN, 3, round=1.5)


def crowbar(c):
    c.add(line(9, 24, 21, 12, 1.7), RED, 3, round=1.7, sep=False)
    c.add(curve((21, 12), (25.5, 7.5), (21, 5.6), 1.7, 1.2), RED, 3, round=1.7, sep=False)
    c.add(curve((9, 24), (7.4, 25.6), (6, 24.4), 1.6, 1.2), STEEL, 4, round=1.6, sep=False)
    c.add(line(20.6, 5.5, 19.5, 6, 1.2, .8), STEEL, 5, round=1.2, sep=False)


def welding_tool(c):
    c.add(line(8.5, 14, 8.5, 23, 3.4), RED, 3, round=3.4)
    c.add(box(6, 9, 11, 12, 1), STEEL, 4, round=1)
    c.add(curve((8.5, 9), (9, 5.5), (14, 8.5), 1), GUN, 4, round=1)
    c.add(poly((15, 14), (20, 14), (17, 26), (12, 25)), GUN, 3, round=1.6)
    c.add(box(11, 8, 22, 14.5, 2), ORANGE, 3, round=2)
    c.add(curve((21, 10.5), (25, 9.5), (26.4, 13), 1.4, 1), STEEL, 4, round=1.4)
    c.add(circle(26.6, 15.6, 1.6), BLUE, 5, round=1.6, sep=False)
    c.rect(13, 11, 5, 1, ORANGE[1])
    c.rect(7, 16, 3, 3, WHITE[4])


def multitool(c):
    c.add(line(12, 5, 12, 11, 1.1), RED, 3, round=1)
    c.add(line(20, 5, 20, 11, 1.1), GUN, 3, round=1)
    c.add(box(8, 9, 24, 28, 2.5), YELLOW, 3, round=2.2)
    c.add(box(10.5, 11.5, 21.5, 18.5, .8), GUN, 1, round=0)
    c.rows(12, 13, ["....a...", "a..a.a..", ".aa...aa", "........"], {"a": GREEN[5]})
    c.rect(11, 17, 10, 1, GREEN[1])
    c.add(circle(16, 23, 3), GUN, 3, round=2)
    c.flat(line(16, 23, 17.6, 21.4, .5), WHITE[5])
    c.dot(RED[4], (11, 21)).dot(GREEN[4], (20, 21))


def flashlight(c):
    c.add(line(8, 24, 18, 14, 2.6), GUN, 3, round=2.6)
    c.add(poly((15.5, 12.4), (20.4, 5.6), (26.4, 11.6), (19.6, 16.5)), GUN, 4, round=1.8)
    c.add(turned(ellipse(23.4, 8.6, 2, 4.4), 23.4, 8.6, -45), YELLOW, 6, round=1)
    c.flat(line(11.4, 18.8, 13, 17.2, .8), RED[4])
    for i in (0, 2):
        c.flat(line(7.4 + i, 22.6 - i, 9.6 + i, 24.8 - i, .45), GUN[1])


def extinguisher(c):
    c.add(curve((17, 9), (24.5, 8), (23.4, 19), 1.2), GUN, 3, round=1)
    c.add(line(23.4, 19, 23, 24, 1.6, 2), GUN, 2, round=1.4)
    c.add(box(9, 10, 20, 28, 4), RED, 3, round=4.5)
    c.add(box(12, 7, 17, 11, 1), STEEL, 4, round=1)
    c.add(line(11.5, 7.5, 18.5, 5, 1.1), GUN, 4, round=1)
    c.add(box(9, 16, 20, 22), WHITE, 4, round=3, sep=False)
    c.rows(12, 17, ["..a..", ".aba.", "abbba", ".aaa."], {"a": RED[3], "b": ORANGE[4]})


def fire_axe(c):
    c.add(line(7.5, 25, 20, 9.5, 1.4), RED, 3, round=1.4)
    c.add(line(7.3, 25.2, 11, 20.6, 1.7), YELLOW, 3, round=1.6, sep=False)
    c.add(poly((16, 6), (20, 4.6), (22.4, 8), (19.6, 11.6), (15.8, 9.6)), RED, 2, round=1.2)
    c.add(poly((19.6, 6.6), (22.6, 3.4), (26.2, 6.4), (27.4, 11), (26, 15), (20, 11.6)), STEEL, 4, round=1.6)
    c.flat(curve((23, 4.2), (27.4, 7.6), (25.8, 14.2), .6), STEEL[6], only=True)


def mop(c):
    c.add(line(24.5, 5.5, 13.4, 19, 1.1), BROWN, 4, round=1)
    c.add(poly((10, 17.4), (13.4, 15.8), (16.8, 19.8), (14.4, 22.2)), BLUE, 3, round=1.4)
    for (a, b, d) in ((12, 19, 6), (13.6, 20.6, 9), (15, 22, 13)):
        c.add(curve((a, b), (a - 4, b + 3), (d, 27), 1.7), WHITE, 4, round=1.7)
    c.add(curve((10.6, 18), (6.4, 20), (5.6, 24), 1.6), WHITE, 4, round=1.6)


def bucket(c):
    c.add(arc(16, 11, 8.6, 1.4, 180, 360), STEEL, 4, round=.8)
    c.add(poly((6.6, 12), (25.4, 12), (22.8, 27), (9.2, 27)), BLUE, 3, round=4)
    c.add(ellipse(16, 12, 9.8, 3.2), BLUE, 5, round=.8)
    c.flat(ellipse(16, 12.4, 8, 2), TEAL[3])
    c.flat(line(12, 12.5, 17, 12.5, .5), TEAL[5])
    c.rect(9, 18, 14, 1, BLUE[2])


def soap(c):
    c.add(box(6, 14, 26, 25, 4), FLESH, 4, round=3)
    c.flat(box(10, 16.4, 22, 20.4, 1.6), FLESH[3])
    c.flat(box(11, 17.4, 21, 20.4, 1), FLESH[5])
    for x, y, r in ((22.5, 11, 2.6), (17.4, 9.4, 1.8), (26, 15, 1.7)):
        c.add(circle(x, y, r), GLASS, 5, round=1)
        c.flat(circle(x + .3, y + .3, r - 1.1), GLASS[4])


def spray_bottle(c):
    c.add(poly((12, 11), (19, 11), (23, 17), (23, 28), (8, 28), (8, 17)), TEAL, 4, round=3)
    c.flat(both(poly((12, 11), (19, 11), (23, 17), (23, 28), (8, 28), (8, 17)), box(8.6, 20, 22.4, 27.4)), TEAL[3])
    c.rect(9, 19, 13, 1, TEAL[6])
    c.add(poly((10, 5), (21, 5), (22, 9), (14, 11.6), (14, 9), (10, 8)), WHITE, 4, round=1.2)
    c.add(curve((21, 9), (24, 10), (23, 14), 1), RED, 3, round=1)
    c.add(box(6.6, 5, 10, 7.6, .4), RED, 3, round=1)
    c.rect(10, 16, 1, 10, TEAL[6])


def duct_tape(c):
    c.add(cut(circle(15, 16, 10.4), circle(15, 16, 4.6)), STEEL, 4, round=2.4)
    c.flat(cut(circle(15, 16, 5.8), circle(15, 16, 4.6)), BROWN[4])
    c.flat(arc(15, 16, 5.2, 1.1, 180, 290), BROWN[2])
    c.flat(ring(15, 16, 8, .8), STEEL[3], only=True)
    c.add(poly((18, 23.6), (26, 22.6), (27, 26), (19, 26.6)), STEEL, 4, round=1)


def toolbox(c):
    c.add(cut(box(11, 5.5, 21, 14, 2), box(13, 7.5, 19, 14, 1)), GUN, 4, round=1)
    c.add(box(5, 10.5, 27, 16, 1.5), RED, 4, round=1.4)
    c.add(box(5, 15, 27, 27, 1), RED, 3, round=1.4)
    c.add(box(13.5, 13.5, 18.5, 18.5, .6), STEEL, 4, round=1)
    c.rect(7, 24, 18, 1, RED[2])
    c.dot(RED[5], (7, 17), (24, 17))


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
    c.dot(YELLOW[5], (9, 20), (22, 20))


def stun_baton(c):
    c.add(line(7.6, 24.4, 13, 19, 2.3), GUN, 2, round=2.2)
    c.add(line(13, 19, 22, 10, 1.8), STEEL, 3, round=1.8)
    c.add(turned(box(9.6, 17.6, 17, 20), 13.3, 18.8, 45), YELLOW, 3, round=1)
    c.add(line(22, 10, 24.4, 7.6, 2.5), GUN, 3, round=2)
    c.add(circle(24.6, 7.4, 2), BLUE, 5, round=1.6)
    c.dot(BLUE[5], (27, 3), (28, 4), (21, 4), (28, 9), (20, 5), (28, 12))
    c.dot(WHITE[6], (24, 6))


def paper(c):
    c.add(poly((8, 5), (20, 5), (24, 9), (24, 27), (8, 27)), WHITE, 5, round=1)
    c.add(poly((20, 5), (24, 9), (20, 9)), WHITE, 3, round=.6)
    c.rect(11, 9, 6, 1, BLUE[3])
    for y, w in ((12, 10), (14, 9), (16, 10), (18, 7), (21, 10)):
        c.rect(11, y, w, 1, WHITE[2])
    c.rect(18, 24, 3, 1, RED[3])


def pen(c):
    c.add(line(9.5, 22.5, 22.6, 9.4, 1.9), BLUE, 3, round=1.8)
    c.add(line(22.4, 9.6, 24.6, 7.4, 1.7), STEEL, 5, round=1.5)
    c.add(poly((8, 22), (10.4, 24.2), (6.4, 26)), STEEL, 4, round=.8)
    c.flat(line(20.6, 13.4, 24, 10, .5), STEEL[5])


def radio(c):
    c.add(line(11, 4, 11, 12, 1.1), GUN, 3, round=1)
    c.add(box(8, 10, 24, 28, 2), OLIVE, 3, round=2)
    c.add(box(16.6, 7.6, 21.4, 11, 1), GUN, 4, round=1)
    c.add(box(10.6, 12.6, 21.4, 17.6, .6), GREEN, 5, round=0)
    c.rect(12, 14, 5, 1, GREEN[2]).rect(12, 16, 3, 1, GREEN[2])
    for y in (20, 22, 24):
        c.rect(11, y, 7, 1, OLIVE[1])
    c.add(circle(20.6, 22.6, 1.4), RED, 4, round=1)


def data_disk(c):
    c.add(poly((6, 6), (23, 6), (26, 9), (26, 27), (6, 27)), BLUE, 2, round=1.4)
    c.add(box(11, 6, 21, 13), STEEL, 4, round=1)
    c.flat(box(17, 7.4, 19, 12), GUN[1])
    c.add(box(9, 16.6, 23, 27), WHITE, 5, round=.6)
    c.rect(11, 19, 10, 1, TEAL[3]).rect(11, 21, 7, 1, WHITE[2]).rect(11, 23, 9, 1, WHITE[2])
