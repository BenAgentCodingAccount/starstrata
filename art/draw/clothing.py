"""Things to wear, laid out flat and seen from the front."""
from kit import *


def _jumpsuit(c, ramp, belt=GUN):
    body = poly((11, 5.5), (21, 5.5), (23, 9), (22, 18), (22.6, 28), (17, 28), (16, 20.4), (15, 28),
                (9.4, 28), (10, 18), (9, 9))
    c.add(line(10.6, 8, 6.6, 17.6, 2.5, 2), ramp, 3, round=2)
    c.add(line(21.4, 8, 25.4, 17.6, 2.5, 2), ramp, 3, round=2)
    c.add(body, ramp, 3, round=2)
    c.flat(poly((13.4, 5), (18.6, 5), (16, 9)), ramp[1])
    c.add(poly((12, 4.6), (14, 4.4), (16, 9), (13, 8.4)), ramp, 4, round=.8)
    c.add(poly((20, 4.6), (18, 4.4), (16, 9), (19, 8.4)), ramp, 4, round=.8)
    c.rect(16, 9, 1, 7, ramp[1])
    c.rect(10, 16, 12, 2, belt[2]).rect(15, 16, 2, 2, YELLOW[4])
    c.rect(18, 11, 3, 1, ramp[1])
    c.rect(10, 26, 5, 1, ramp[2]).rect(17, 26, 5, 1, ramp[2])


def grey_jumpsuit(c):
    _jumpsuit(c, STEEL)


def engineering_jumpsuit(c):
    _jumpsuit(c, ORANGE)
    c.rect(10, 13, 12, 1, YELLOW[5])
    c.rect(10, 23, 5, 1, YELLOW[5]).rect(17, 23, 5, 1, YELLOW[5])


def cargo_jumpsuit(c):
    _jumpsuit(c, OLIVE, BROWN)
    c.add(box(10, 20, 13.6, 24, .4), OLIVE, 4, round=.8)
    c.add(box(18.4, 20, 22, 24, .4), OLIVE, 4, round=.8)


def medical_jumpsuit(c):
    _jumpsuit(c, WHITE, TEAL)
    c.rect(18, 11, 3, 1, TEAL[3]).rect(19, 10, 1, 3, TEAL[3])
    c.rect(10, 26, 5, 1, TEAL[4]).rect(17, 26, 5, 1, TEAL[4])


def armour_vest(c):
    c.add(cut(poly((8.6, 5.6), (23.4, 5.6), (25, 13), (25.6, 26), (22, 28), (10, 28), (6.4, 26), (7, 13)),
              ellipse(16, 4.6, 4, 4.4), circle(5.4, 11, 2.6), circle(26.6, 11, 2.6)), BLUE, 2, round=2.2)
    c.add(poly((10, 11.4), (22, 11.4), (22.4, 18), (9.6, 18)), GUN, 4, round=1.4)
    c.add(box(9.4, 20, 15.4, 25.6, .8), GUN, 3, round=1.2)
    c.add(box(16.6, 20, 22.6, 25.6, .8), GUN, 3, round=1.2)
    c.rect(7, 18, 18, 1, STEEL[4])
    c.rect(18, 13, 3, 2, YELLOW[4])


def insulated_gloves(c):
    for m in (0, 1):
        g = Canvas()
        g.add(line(14, 15.6, 12.4, 12, 1.4), YELLOW, 3, round=1.4)
        for x in (5.6, 8, 10.4):
            g.add(line(x, 8.6 if x == 8 else 9.4, x, 15, 1.35), YELLOW, 4, round=1.3)
        g.add(box(4.2, 13, 13, 22, 2), YELLOW, 3, round=2)
        g.add(box(3.6, 21, 13.6, 26.6, 1), RED, 3, round=1.3)
        g.rect(5, 24, 8, 1, RED[2])
        c.over(g.flipped() if m else g, 1 if m else 0)


def meson_goggles(c):
    c.add(cut(ellipse(16, 13.6, 11.6, 6.6), ellipse(16, 12, 9.4, 4.4)), GUN, 2, round=1.4)
    c.add(box(5.4, 13, 26.6, 21.6, 3), GUN, 3, round=1.6)
    for x in (10.6, 21.4):
        c.add(circle(x, 17.4, 4.6), GUN, 4, round=1)
        c.add(circle(x, 17.4, 3.5), GREEN, 4, round=3, sep=False)
        c.dot(GREEN[6], (int(x) - 1, 15), (int(x) - 2, 16))


def headset(c):
    c.add(arc(16, 16, 9.4, 2.2, 180, 360), GUN, 4, round=1)
    c.add(box(4, 14.4, 10, 23, 2.4), GUN, 3, round=2)
    c.add(box(22, 14.4, 28, 23, 2.4), GUN, 3, round=2)
    c.add(box(8.6, 15.6, 11.6, 22, 1.2), RED, 3, round=1)
    c.add(box(20.4, 15.6, 23.4, 22, 1.2), RED, 3, round=1)
    c.add(curve((7, 23), (8, 27.4), (15, 26.6), .8), STEEL, 4, round=.8)
    c.add(line(15, 26.6, 17, 26.4, 1.5), GUN, 4, round=1.4)


def gas_mask(c):
    c.add(poly((8, 7), (24, 7), (26, 14), (23, 22), (19, 25), (13, 25), (9, 22), (6, 14)), GUN, 3, round=3)
    for x in (11.6, 20.4):
        c.add(ellipse(x, 13, 3.9, 3.7), GUN, 5, round=.8)
        c.add(ellipse(x, 13, 2.9, 2.7), ORANGE, 4, round=2, sep=False)
        c.dot(ORANGE[6], (int(x) - 1, 11))
    c.add(circle(16, 23, 4.6), STEEL, 4, round=1.4)
    c.add(circle(16, 23, 2.8), GUN, 2, round=1)
    c.dot(STEEL[4], (14, 23), (16, 23), (18, 23), (15, 21), (17, 21), (15, 25), (17, 25))


def hard_hat(c):
    c.add(both(ellipse(16, 20, 10, 13), box(0, 0, 32, 20.6)), YELLOW, 3, round=6)
    c.add(both(ellipse(16, 20, 2.6, 14.4), box(0, 0, 32, 20)), YELLOW, 4, round=1.6)
    c.add(box(4, 19, 28, 23.4, 2), YELLOW, 4, round=1.6)
    c.add(box(13, 14.6, 19, 18.6, 1), WHITE, 5, round=1)
    c.rect(15, 16, 2, 2, TEAL[3])


def _boots(c, ramp, sole, base=3):
    for m in (0, 1):
        g = Canvas()
        g.add(poly((5, 7), (13, 7), (13, 19), (14, 24), (14, 26), (3.4, 26), (3.4, 21), (5, 18)), ramp, base, round=2.2)
        g.add(box(3, 24.4, 14.4, 27.4, 1), sole, 3, round=1)
        g.add(box(4.6, 6, 13.4, 9.4, 1), ramp, min(base + 1, 5), round=1)
        for y in (12, 14, 16):
            g.rect(6, y, 4, 1, SAND[5])
        c.over(g.flipped() if m else g, 1 if m else 0)


def work_boots(c):
    _boots(c, BROWN, GUN)


def magboots(c):
    _boots(c, STEEL, RED)
    c.rect(6, 12, 4, 5, BLUE[3]).rect(23, 12, 4, 5, BLUE[3])
    c.rect(6, 12, 4, 1, BLUE[5]).rect(23, 12, 4, 1, BLUE[5])


def tie(c):
    c.add(poly((14, 10), (18, 10), (20.4, 22), (16, 28), (11.6, 22)), RED, 3, round=1.6)
    c.add(poly((12.4, 5), (19.6, 5), (18, 10.4), (14, 10.4)), RED, 4, round=1.4)
    for y in (13, 17, 21):
        c.flat(poly((12, y + 2), (20.4, y - 2), (20.6, y - .4), (12, y + 3.6)), YELLOW[4], only=True)


def _card(c, band, photo=SKIN):
    c.add(line(16, 3.4, 16, 8, .9), GUN, 4, round=.8)
    c.add(box(12, 5.6, 20, 9, .8), STEEL, 4, round=1)
    c.add(box(6, 8, 26, 26, 1.6), WHITE, 5, round=1.2)
    c.flat(box(7, 9, 25, 13), band[3])
    c.rect(9, 10, 8, 1, band[5])
    c.add(box(8.4, 14.4, 15.4, 23.6, .4), BLUE, 2, round=0)
    c.add(circle(12, 18, 2), photo, 4, round=1, sep=False)
    c.flat(both(ellipse(12, 24, 3.4, 3.8), box(9, 0, 15, 23)), band[3])
    c.rect(17, 15, 7, 1, WHITE[2]).rect(17, 17, 5, 1, WHITE[2])
    c.add(box(17, 19.6, 21, 23), YELLOW, 4, round=.8)


def id_card(c):
    _card(c, TEAL)


def id_card_engineer(c):
    _card(c, ORANGE)


def id_card_cargo(c):
    _card(c, OLIVE)


def id_card_assistant(c):
    _card(c, STEEL)


def id_card_medic(c):
    _card(c, BLUE)


def keycard(c):
    c.add(box(5, 9, 27, 24, 1.6), PURPLE, 3, round=1.4)
    c.rect(6, 12, 20, 2, GUN[1])
    c.add(box(8, 16.4, 13, 21, .6), YELLOW, 4, round=1)
    c.rect(10, 17, 1, 3, YELLOW[2])
    c.rect(16, 17, 8, 1, PURPLE[5]).rect(16, 20, 5, 1, PURPLE[5])


def backpack(c):
    c.add(cut(box(12, 3.6, 20, 10, 2.4), box(14, 5.4, 18, 10, 1)), OLIVE, 2, round=1)
    c.add(box(4.6, 15, 9, 25.6, 2), OLIVE, 2, round=1.6)
    c.add(box(23, 15, 27.4, 25.6, 2), OLIVE, 2, round=1.6)
    c.add(box(7, 6, 25, 28, 4.4), OLIVE, 3, round=3)
    c.add(box(9.4, 17, 22.6, 26, 1.6), OLIVE, 4, round=1.4)
    c.rect(10, 19, 12, 1, OLIVE[1])
    for x in (11, 19):
        c.add(box(x, 7, x + 2.4, 17, .4), BROWN, 4, round=.8)
        c.rect(x, 13, 2, 2, YELLOW[4])


def _cuffs(c, r, chain):
    c.add(path(chain, 1), STEEL, 3, round=1)
    for x, y in ((10, 13), (22, 19)):
        c.add(cut(circle(x, y, r), circle(x, y, r - 2.4)), STEEL, 4, round=1.3)
    c.add(box(9.4, 13 + r - 3, 14, 13 + r + .6, .8), GUN, 4, round=1)
    c.add(box(18, 18.6 - r, 22.4, 22.2 - r, .8), GUN, 4, round=1)


def handcuffs(c):
    _cuffs(c, 5.4, [(12, 17), (16, 16), (20, 14.6)])


def leg_cuffs(c):
    c.add(curve((9, 16), (16, 1), (23, 16), .9), STEEL, 3, round=.9)
    for i in range(1, 10, 2):
        t = i / 10
        x, y = (1 - t) ** 2 * 9 + 2 * t * (1 - t) * 16 + t * t * 23, (1 - t) ** 2 * 16 + 2 * t * (1 - t) + t * t * 16
        c.flat(circle(x, y, .8), STEEL[5])
    for x in (9.6, 22.4):
        c.add(cut(ellipse(x, 21, 5.6, 5.4), ellipse(x, 21, 2.9, 2.8)), STEEL, 4, round=1.6)
        c.add(box(x - 1.9, 14.6, x + 1.9, 18, .8), GUN, 4, round=1)


def oxygen_tank(c):
    c.add(line(11.6, 7, 20.4, 7, 1.3), GUN, 4, round=1)
    c.add(box(14, 5, 18, 11, .6), STEEL, 4, round=1)
    c.add(box(9.6, 9.4, 22.4, 28, 5), BLUE, 3, round=5)
    c.rect(10, 15, 12, 5, WHITE[4])
    c.dot(WHITE[5], (10, 15), (11, 15), (10, 16), (11, 16), (12, 15))
    c.rect(20, 15, 2, 5, WHITE[3])
    c.rect(10, 17, 12, 1, BLUE[2])


def eva_suit(c):
    c.add(line(9.4, 11, 6, 20, 3, 2.4), WHITE, 4, round=2.6)
    c.add(line(22.6, 11, 26, 20, 3, 2.4), WHITE, 4, round=2.6)
    c.add(line(5.8, 20.6, 5.4, 22.4, 2.2), GUN, 4, round=1.6)
    c.add(line(26.2, 20.6, 26.6, 22.4, 2.2), GUN, 4, round=1.6)
    c.add(box(9.4, 20, 15.8, 27.4, 1.4), WHITE, 4, round=2)
    c.add(box(16.2, 20, 22.6, 27.4, 1.4), WHITE, 4, round=2)
    c.add(box(8.8, 25.6, 16, 28.8, 1.2), GUN, 4, round=1)
    c.add(box(16, 25.6, 23.2, 28.8, 1.2), GUN, 4, round=1)
    c.add(box(8.6, 7, 23.4, 22, 3), WHITE, 5, round=3)
    c.add(ellipse(16, 7.4, 5.4, 2.4), STEEL, 4, round=1)
    c.flat(ellipse(16, 7.6, 3.4, 1.2), GUN[1])
    c.add(box(11.6, 12.4, 20.4, 18, 1), GUN, 4, round=1)
    c.rect(13, 14, 3, 1, TEAL[4]).dot(RED[4], (18, 14)).dot(YELLOW[4], (18, 16)).rect(13, 16, 3, 1, STEEL[4])
    c.rect(6, 15, 4, 1, ORANGE[3]).rect(23, 15, 4, 1, ORANGE[3])


def eva_helmet(c):
    c.add(box(7.4, 21, 24.6, 27.4, 2), STEEL, 4, round=1.6)
    c.add(ellipse(16, 14.4, 11, 10.8), WHITE, 5, round=5)
    c.add(box(7.6, 9.6, 24.4, 20, 4.6), GUN, 3, round=1)
    c.add(box(8.8, 10.8, 23.2, 18.8, 3.6), YELLOW, 3, round=2.6, sep=False)
    c.flat(poly((11, 11.4), (15, 11.4), (12, 17.6), (10, 16)), YELLOW[5])
    c.add(box(3.4, 12, 6.6, 18.4, 1.2), ORANGE, 3, round=1.2)
    c.add(box(25.4, 12, 28.6, 18.4, 1.2), ORANGE, 3, round=1.2)


def security_helmet(c):
    c.add(box(6, 12, 10.6, 25, 2), BLUE, 1, round=1.6, lo=0)
    c.add(box(21.4, 12, 26, 25, 2), BLUE, 1, round=1.6, lo=0)
    c.add(both(ellipse(16, 17, 11, 12.4), box(0, 0, 32, 17.6)), BLUE, 2, round=6)
    c.add(box(7, 13.6, 25, 22.4, 2.4), GLASS, 3, round=1.6)
    c.flat(poly((11, 15), (15, 15), (12.4, 21), (9.4, 21)), GLASS[5])
    c.flat(poly((17, 15), (18.4, 15), (15.8, 21), (14.4, 21)), GLASS[4])
    c.rect(6, 11, 20, 2, RED[3]).rect(6, 11, 5, 1, RED[4])
    c.add(poly((14, 5.6), (18, 5.6), (18, 8.4), (16, 10), (14, 8.4)), YELLOW, 4, round=.8)
