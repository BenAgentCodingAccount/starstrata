"""Medicine, dressings, kits and surgical tools."""
from kit import *


def _cross(c, x, y, colour):
    """A cross with its middle at (x, y)."""
    c.rect(x - 1, y - 4, 3, 9, colour).rect(x - 4, y - 1, 9, 3, colour)


def _case(c, ramp, base=3):
    c.add(cut(box(11, 5, 21, 13, 2), box(13, 7, 19, 13, 1)), GUN, 4, round=1)
    c.add(box(5, 10, 27, 15, 2), ramp, base + 1, round=1.4)
    c.add(box(5, 13.6, 27, 27, 2), ramp, base, round=1.6)
    c.dot(STEEL[5], (8, 14), (9, 14), (22, 14), (23, 14))


def medkit(c):
    _case(c, TEAL)
    c.add(circle(16, 20.4, 5.4), WHITE, 5, round=0)
    c.rect(15, 17, 2, 7, RED[3]).rect(13, 19, 6, 3, RED[3])


def first_aid_kit(c):
    _case(c, WHITE, 4)
    _cross(c, 15, 20, RED[3])


def brute_kit(c):
    _case(c, RED)
    c.add(turned(box(11, 17.4, 21, 22.4, 2.4), 16, 20, -35), SAND, 5, round=1.4)
    c.add(turned(box(14, 17.4, 18, 22.4), 16, 20, -35), SAND, 4, round=0, sep=False)


def burn_kit(c):
    _case(c, ORANGE)
    c.add(poly((16, 14.6), (19, 18), (20.6, 21), (19, 25), (13, 25), (11.4, 21.4), (13.4, 18.6), (14.4, 20)),
          WHITE, 5, round=1)
    c.flat(ellipse(16, 23, 1.9, 2.2), YELLOW[4])


def toxin_kit(c):
    _case(c, GREEN, 2)
    c.add(circle(16, 18.6, 4), WHITE, 5, round=1.4)
    c.add(box(13.6, 21, 18.4, 25, .8), WHITE, 5, round=1)
    c.rect(13, 18, 2, 2, GREEN[1]).rect(17, 18, 2, 2, GREEN[1])
    c.dot(GREEN[1], (15, 24), (16, 21), (17, 24))


def oxygen_kit(c):
    _case(c, BLUE)
    c.rows(9, 16, [".aaa......", "a...a.....", "a...a.....", "a...a.aaa.", "a...a...a.", "a...a..a..", ".aaa..aaaa"],
           {"a": WHITE[5]})
    c.dot(WHITE[5], (15, 22))


def advanced_kit(c):
    _case(c, GUN)
    _cross(c, 15, 20, TEAL[4])
    c.rect(6, 12, 20, 1, TEAL[4])


def emergency_pouch(c):
    c.add(box(5, 9, 27, 26, 4), RED, 3, round=2.4)
    c.add(poly((5.6, 11), (9, 8), (23, 8), (26.4, 11), (25, 16), (7, 16)), RED, 4, round=1.6)
    c.add(box(14, 14, 18, 17.6, .8), GUN, 4, round=1)
    c.rect(15, 18, 2, 6, WHITE[5]).rect(13, 20, 6, 2, WHITE[5])


def surgical_kit(c):
    c.add(poly((8, 8), (24, 8), (27, 15), (5, 15)), STEEL, 3, round=1)
    c.flat(poly((9, 9.4), (23, 9.4), (25, 14), (7, 14)), GLASS[2])
    c.add(line(11, 13, 14, 9.4, .7), STEEL, 6, round=0)
    c.add(line(15.6, 13, 17, 9.4, .7), STEEL, 6, round=0)
    c.add(line(20, 13, 20.6, 9.4, .7), RED, 4, round=0)
    c.add(box(5, 15, 27, 26, 1.4), STEEL, 4, round=1.6)
    c.rect(15, 17, 2, 7, TEAL[3]).rect(13, 19, 6, 3, TEAL[3])


def health_analyzer(c):
    c.add(box(8, 5, 24, 28, 3), WHITE, 4, round=2.4)
    c.add(box(10, 8, 22, 17, 1), GUN, 1, round=0)
    c.rows(11, 10, ["...a......", "..a.a.....", "aa...a.aaa", "......a..."], {"a": GREEN[5]})
    c.rect(11, 15, 7, 1, RED[4])
    c.add(circle(12.6, 21.4, 1.9), RED, 3, round=1.4)
    c.add(circle(19.4, 21.4, 1.9), TEAL, 3, round=1.4)
    c.rect(12, 25, 8, 1, WHITE[2])
    c.add(box(13, 3, 19, 6, 1), TEAL, 4, round=1)


def beaker(c):
    body = poly((12, 7), (20, 7), (20, 13), (25.4, 24), (24, 27.4), (8, 27.4), (6.6, 24), (12, 13))
    c.add(body, GLASS, 5, round=1.4)
    c.flat(both(grow(body, -1.2), box(0, 18, 32, 32)), TEAL[3])
    c.flat(both(grow(body, -1.2), box(0, 18, 32, 19)), TEAL[5])
    c.add(box(10.6, 5, 21.4, 7.6, 1), GLASS, 5, round=1)
    c.dot(TEAL[5], (13, 23), (17, 21), (19, 24), (15, 25))
    c.flat(line(12.4, 15.4, 9, 23, .5), GLASS[6])


def _bottle(c):
    c.add(box(12, 4, 20, 9, 1), WHITE, 4, round=1.4)
    for x in (13, 15, 17):
        c.rect(x, 5, 1, 4, WHITE[3])
    c.add(poly((13, 8.6), (19, 8.6), (23, 13), (23, 28), (9, 28), (9, 13)), GLASS, 4, round=2.6)


def bottle(c):
    _bottle(c)
    c.rect(9, 15, 14, 9, WHITE[4])


def bottle_label(c):
    _label(c, 9, 15, 14, 9)
    c.rect(11, 17, 7, 1, WHITE[2]).rect(11, 19, 10, 1, WHITE[2]).rect(11, 21, 5, 1, WHITE[2])


def _label(c, x, y, w, h):
    """A label's mask: white where the loader puts the medicine's colour."""
    c.rect(x, y, w, h, WHITE[5]).rect(x + w - 2, y, 2, h, WHITE[3]).rect(x, y, w, 1, WHITE[6])


def pill_bottle(c):
    c.add(box(9, 9.6, 23, 28, 2.4), ORANGE, 3, round=3.4)
    c.add(box(7.6, 4.6, 24.4, 11, 1.4), WHITE, 5, round=1.6)
    for x in range(9, 24, 2):
        c.rect(x, 7, 1, 3, WHITE[3])
    c.rect(9, 14, 14, 9, WHITE[4])


def pill_bottle_label(c):
    _label(c, 9, 14, 14, 9)
    c.rect(11, 16, 6, 1, WHITE[2]).rect(11, 18, 9, 1, WHITE[2])
    c.rect(11, 20, 4, 1, WHITE[2])


def _medipen(c):
    c.add(line(8.6, 23.4, 21, 11, 3), WHITE, 4, round=2.8)
    c.add(line(21, 11, 23, 9, 2.4), GUN, 4, round=1.8)
    c.add(line(23, 9, 26.4, 5.6, .7), STEEL, 5, round=.6)
    c.add(line(7.4, 24.6, 9, 23, 2.9), RED, 3, round=2.4)


def medipen(c):
    _medipen(c)


def medipen_label(c):
    s = both(line(8.6, 23.4, 21, 11, 2.9), turned(box(11, 10, 18.6, 25), 14.8, 17.2, 45))
    c.flat(s, WHITE[5])
    c.flat(both(s, line(13, 23.6, 21, 15.6, 1.8)), WHITE[3])


def syringe(c):
    c.add(line(22, 10, 27, 5, .7), STEEL, 5, round=.6)
    c.add(line(11.4, 20.6, 20, 12, 2.7), GLASS, 5, round=2)
    c.flat(line(14, 18, 19.4, 12.6, 1.5), TEAL[4])
    c.flat(line(13.4, 17, 18.4, 12, .5), GLASS[6])
    c.add(line(20.4, 11.6, 22, 10, 1.8), WHITE, 4, round=1.4)
    c.add(line(7, 25, 11, 21, 1), STEEL, 4, round=1)
    c.add(turned(box(4.4, 23.6, 9.6, 26, .6), 7, 25, 45), WHITE, 4, round=1)
    c.add(turned(box(7.6, 19.4, 14.4, 21.6, .6), 11, 20.6, 45), WHITE, 4, round=1)


def blood_bag(c):
    c.add(box(13, 3.6, 19, 7, 1), WHITE, 3, round=1)
    c.add(box(8, 5.6, 24, 24, 3.6), GLASS, 5, round=1.6)
    c.add(box(9.6, 10, 22.4, 22.6, 2.4), RED, 3, round=2.6, sep=False)
    c.rect(10, 10, 12, 1, RED[4])
    c.add(box(11.6, 12.4, 20.4, 18.4, .6), WHITE, 5, round=0)
    c.rect(15, 13, 2, 5, RED[3]).rect(14, 14, 4, 2, RED[3])
    c.add(line(13, 24, 13, 27.4, .9), RED, 3, round=.8)
    c.add(line(19, 24, 19, 26.4, .9), WHITE, 4, round=.8)


def bandage(c):
    c.add(turned(box(5, 11, 27, 20, 4), 16, 15.6, -35), SAND, 5, round=2)
    c.add(turned(box(12, 11, 20, 20), 16, 15.6, -35), WHITE, 5, round=1, sep=False)
    c.dot(SAND[3], (9, 19), (10, 21), (8, 21), (22, 10), (23, 12), (24, 10))
    c.rect(15, 13, 2, 5, RED[3]).rect(14, 14, 4, 3, RED[3])


def bruise_pack(c):
    c.add(poly((6, 9), (26, 9), (26, 26), (6, 26)), WHITE, 4, round=1.8)
    c.rect(7, 8, 18, 1, WHITE[5])
    c.add(box(6, 14, 26, 21), BLUE, 3, round=1, sep=False)
    c.rect(15, 15, 2, 5, WHITE[5]).rect(13, 17, 6, 1, WHITE[5])
    for x in range(6, 26, 2):
        c.rect(x, 9, 1, 2, WHITE[2]).rect(x, 24, 1, 2, WHITE[2])


def suture(c):
    c.add(box(6, 8, 26, 26, 1.6), WHITE, 4, round=1.4)
    c.add(box(8, 10, 24, 21, 1), TEAL, 1, round=0)
    c.flat(arc(13.4, 14.4, 4.2, 1.5, 20, 200), WHITE[6])
    c.flat(curve((9.4, 13), (10, 9.6), (15, 12), .6), RED[4])
    c.flat(curve((15, 12), (20, 14.6), (22, 11), .6), RED[4])
    c.flat(curve((22, 11), (23, 15), (19, 19), .6), RED[4])
    c.rect(9, 23, 8, 1, WHITE[2]).rect(20, 23, 3, 1, RED[3])


def ointment(c):
    c.add(poly((6.4, 20), (12, 25.6), (22.4, 15.6), (16.4, 9.6)), WHITE, 5, round=2.2)
    c.add(poly((5, 20.6), (11.4, 27), (13, 25.4), (6.6, 19)), STEEL, 4, round=1)
    c.add(turned(box(16.8, 9.4, 23, 15.6, .8), 20, 12, 45), ORANGE, 3, round=1)
    c.add(line(22, 10, 24.4, 7.6, 2), ORANGE, 4, round=1.6)
    c.flat(line(11.6, 20.4, 16.6, 15.4, 1.2), ORANGE[3])
    c.flat(line(13.6, 22, 18, 17.6, .5), WHITE[2])


def burn_mesh(c):
    c.add(poly((7, 7), (25, 7), (25, 25), (7, 25)), TEAL, 5, round=1.6)
    for i in range(9, 25, 3):
        c.rect(i, 8, 1, 16, TEAL[4]).rect(8, i, 16, 1, TEAL[4])
    c.add(poly((17, 25.6), (25.6, 17), (25.6, 25.6)), TEAL, 3, round=1)
    c.add(poly((17, 25.6), (25.6, 17), (17.6, 17.6)), TEAL, 6, round=1)


def gauze(c):
    c.add(poly((14, 19), (27, 20), (27, 26), (14, 25.6)), WHITE, 4, round=1.4)
    c.add(box(6, 9.6, 20, 26, 1), WHITE, 5, round=4)
    c.add(ellipse(13, 10, 7, 3.6), WHITE, 5, round=1)
    c.flat(cut(ellipse(13, 10, 4.8, 2.2), ellipse(13, 10, 3.6, 1.4)), WHITE[3])
    c.flat(ellipse(13, 10, 1.8, .8), WHITE[1])
    c.dot(WHITE[3], (22, 22), (24, 23), (20, 24), (25, 21), (9, 17), (12, 20), (9, 22), (15, 18))


def scalpel(c):
    c.add(line(7, 25, 17.6, 14.4, 1.5), STEEL, 3, round=1.4)
    c.add(poly((16.4, 13), (25.6, 4.6), (26, 8), (19, 16)), STEEL, 5, round=1)
    c.flat(line(9.6, 22.4, 13, 19, .5), TEAL[3])


def hemostat(c):
    c.add(line(9.6, 18, 25, 8.6, 1.3, 1), STEEL, 4, round=1.2)
    c.add(line(13, 21.8, 25.4, 6.4, 1.3, 1), STEEL, 5, round=1.2)
    c.add(ring(8, 19.4, 3, 1.9), STEEL, 4, round=1)
    c.add(ring(12, 24.2, 3, 1.9), STEEL, 4, round=1)
    c.add(circle(17.6, 14.6, 1.5), GUN, 5, round=1)


def retractor(c):
    c.add(line(16, 14, 9, 23.4, 1.3), STEEL, 4, round=1.2)
    c.add(line(16, 14, 23, 23.4, 1.3), STEEL, 4, round=1.2)
    c.add(path([(16, 14), (11, 9), (8, 9), (7, 12)], 1.3), STEEL, 5, round=1.2)
    c.add(path([(16, 14), (21, 9), (24, 9), (25, 12)], 1.3), STEEL, 5, round=1.2)
    c.add(ring(8.4, 24.4, 2.8, 1.8), STEEL, 4, round=1)
    c.add(ring(23.6, 24.4, 2.8, 1.8), STEEL, 4, round=1)
    c.add(circle(16, 14, 2), GUN, 5, round=1.4)


def circular_saw(c):
    from .materials import gear
    c.add(line(8, 25, 15, 18, 2.7), TEAL, 3, round=2.4)
    c.add(line(13.4, 19.6, 17, 16, 3.4), WHITE, 4, round=2.6)
    c.add(cut(gear(20.6, 11.6, 7.4, 11), circle(20.6, 11.6, 1.4)), STEEL, 4, round=1.8)
    c.flat(arc(20.6, 11.6, 4, .8, 160, 300), STEEL[6])
    c.add(arc(20.6, 11.6, 6.4, 2, 70, 190), WHITE, 4, round=1)


def cautery(c):
    c.add(line(8, 24, 18, 14, 2.3), WHITE, 4, round=2.2)
    c.add(line(7.4, 24.6, 9.4, 22.6, 2.4), TEAL, 3, round=2)
    c.add(line(18, 14, 21.4, 10.6, 1.5), GUN, 4, round=1.2)
    c.add(line(21.4, 10.6, 24.4, 7.6, 1), ORANGE, 4, round=.8)
    c.dot(YELLOW[5], (24, 7), (25, 6)).dot(ORANGE[3], (26, 4), (27, 7), (23, 4))
    c.rect(13, 18, 2, 2, RED[3])
