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
    c.rect(15.5, 9, .5, 7, ramp[1]).rect(16, 9, .5, 7, ramp[4]).rect(15.5, 9.5, 1, 1, STEEL[5])
    c.rect(9.5, 16, 13, 2, belt[2]).rect(9.5, 16, 13, .5, belt[4]).rect(14.5, 15.5, 3, 3, YELLOW[4]).rect(15.5, 16.5, 1, 1, belt[1])
    c.rect(17.5, 11, 3.5, .5, ramp[1]).rect(17.5, 11.5, 3.5, .5, ramp[4]).rect(17.5, 14, 3.5, .5, ramp[2])
    c.rect(10, 26, 5, 1, ramp[2]).rect(17, 26, 5, 1, ramp[2])
    stitches(c, ramp[1], (11, 10), (11, 15))
    stitches(c, ramp[1], (12.4, 19.4), (12, 25.6))
    stitches(c, ramp[1], (19.6, 19.4), (20, 25.6))
    c.flat(line(4.8, 16.4, 8, 17.8, .35), ramp[1], only=True).flat(line(24, 17.8, 27.2, 16.4, .35), ramp[1], only=True)
    c.flat(curve((10.6, 21), (12, 22), (14.6, 21), .3), ramp[2], only=True).flat(curve((17.4, 21), (20, 22), (21.6, 21), .3), ramp[2], only=True)
    c.flat(line(7.4, 13.6, 9.4, 14, .3), ramp[2], only=True).flat(line(22.6, 14, 24.6, 13.6, .3), ramp[2], only=True)


def grey_jumpsuit(c):
    _jumpsuit(c, STEEL)


def engineering_jumpsuit(c):
    _jumpsuit(c, ORANGE)
    c.rect(9.5, 12.5, 13, 1.5, YELLOW[5]).rect(9.5, 13, 13, .5, WHITE[6])
    c.rect(10, 22.5, 5, 1.5, YELLOW[5]).rect(17, 22.5, 5, 1.5, YELLOW[5]).rect(10, 23, 5, .5, WHITE[6]).rect(17, 23, 5, .5, WHITE[6])
    c.flat(line(5.4, 13.6, 9, 15, .5), YELLOW[5], only=True).flat(line(23, 15, 26.6, 13.6, .5), YELLOW[5], only=True)


def cargo_jumpsuit(c):
    _jumpsuit(c, OLIVE, BROWN)
    c.add(box(10, 20, 13.6, 24, .4), OLIVE, 4, round=.8)
    c.add(box(18.4, 20, 22, 24, .4), OLIVE, 4, round=.8)
    for x in (10, 18.4):
        c.rect(x + .5, 21, 2.5, .5, OLIVE[1]).pin(YELLOW[4], (x + 1.5, 21.5))
    c.add(box(10.6, 10.4, 14, 13.6, .4), OLIVE, 4, round=.6).rect(11, 11, 2.5, .5, OLIVE[1])
    c.rect(18, 9.5, 2.5, 1, ORANGE[4])


def medical_jumpsuit(c):
    _jumpsuit(c, WHITE, TEAL)
    c.rect(18, 10.5, 3, 1, TEAL[3]).rect(19, 9.5, 1, 3, TEAL[3])
    c.rect(10, 26, 5, 1, TEAL[4]).rect(17, 26, 5, 1, TEAL[4])
    c.rect(10.5, 11, 3, .5, WHITE[2]).rect(12, 9.5, .5, 2, BLUE[3])


def raider_fatigues(c):
    _jumpsuit(c, GUN, BROWN)
    for on_side in (lambda s: s, lambda s: mirrored(s, 16)):
        c.add(on_side(poly((9.8, 18), (16, 18), (16, 20.6), (15, 28), (9.4, 28))), OLIVE, 3, round=1.6)
    for x in (10, 18.2):
        c.add(box(x, 20.6, x + 3.8, 24, .8), GUN, 3, round=1).rect(x + 1, 22, 2, .5, GUN[1])
    c.flat(line(4.6, 16.4, 8.2, 17.8, .8), RED[3], only=True).flat(line(23.8, 17.8, 27.4, 16.4, .8), RED[3], only=True)


def red_bandana(c):
    c.add(poly((5, 9), (27, 9), (16, 25)), RED, 3, round=1.6)
    c.add(poly((5.4, 8.6), (2.6, 13), (4.6, 14.4), (8, 10.4)), RED, 4, round=.8)
    c.add(poly((26.6, 8.6), (29.4, 13), (27.4, 14.4), (24, 10.4)), RED, 4, round=.8)
    c.add(line(5.4, 9, 26.6, 9, 1.3), RED, 4, round=1)
    for x, y in ((10, 12.5), (16, 12.5), (22, 12.5), (13, 16), (19, 16), (16, 19.5)):
        c.flat(circle(x, y, .8), WHITE[5]).flat(circle(x, y, .4), RED[2])
    stitches(c, RED[1], (7.4, 11.6), (15.6, 23.4))
    stitches(c, RED[1], (24.6, 11.6), (16.4, 23.4))


def spiked_harness(c):
    c.add(line(9, 10, 23, 26, 1.7), BROWN, 4, round=1.2)
    c.add(line(23, 10, 9, 26, 1.3), BROWN, 3, round=1.2)
    for i in range(5):
        x, y = 11 + i * 2.6, 12.4 + i * 2.9
        c.add(line(x - 1.1, y + 1.2, x + 1.3, y - 1.2, .9), YELLOW, 4, round=.7).pin(YELLOW[6], (x + .5, y - 1))
    c.add(box(14.2, 16.4, 17.8, 19.8, .5), STEEL, 4, round=.8)
    for x in (8, 24):
        c.add(ellipse(x, 9.6, 5, 3.8), STEEL, 3, round=2.4)
        for d in (-2.4, 0, 2.4):
            c.add(poly((x + d - .9, 7.6), (x + d, 3.4 + abs(d) * .3), (x + d + .9, 7.6)), STEEL, 5, round=.7)
        screws(c, STEEL, (x - 3.4, 9.6), (x + 2.4, 9.6))


def armour_vest(c):
    c.add(cut(poly((8.6, 5.6), (23.4, 5.6), (25, 13), (25.6, 26), (22, 28), (10, 28), (6.4, 26), (7, 13)),
              ellipse(16, 4.6, 4, 4.4), circle(5.4, 11, 2.6), circle(26.6, 11, 2.6)), BLUE, 2, round=2.2)
    c.add(poly((10, 11.4), (22, 11.4), (22.4, 18), (9.6, 18)), GUN, 4, round=1.4)
    c.add(box(9.4, 20, 15.4, 25.6, .8), GUN, 3, round=1.2)
    c.add(box(16.6, 20, 22.6, 25.6, .8), GUN, 3, round=1.2)
    c.rect(7, 18, 18, 1, GUN[3]).rect(7, 18, 18, .5, GUN[5])
    c.add(poly((17.6, 12.4), (21, 12.4), (21, 14.4), (19.3, 16), (17.6, 14.4)), YELLOW, 4, round=.6)
    text(c, 10.5, 13, GUN[6], 5, 4, 5)
    for x in (9.4, 16.6):
        c.rect(x + .5, 21.5, 5, .5, GUN[1]).rect(x + 2.5, 21, 1, 1.5, STEEL[5])
    stitches(c, BLUE[4], (8, 14), (7.4, 25), (10, 27), (22, 27), (24.6, 25), (24, 14))
    for x in (9.6, 20):
        c.add(box(x, 6.6, x + 2.4, 9.4, .4), GUN, 4, round=.6).rect(x + .5, 8, 1.5, .5, GUN[1])
    for x in (8, 11, 14, 17, 20, 23):
        c.rect(x, 18, .5, 1, GUN[1])


def _pair(c, draw):
    """Both of a pair: `draw` is given what turns a shape into the left or the
    right one."""
    draw(c, lambda s: s)
    draw(c, lambda s: mirrored(s, 16.5))


def insulated_gloves(c):
    def glove(c, on_side):
        c.add(on_side(line(14, 15.6, 12.4, 12, 1.4)), YELLOW, 3, round=1.4)
        for x in (5.6, 8, 10.4):
            c.add(on_side(line(x, 8.6 if x == 8 else 9.4, x, 15, 1.35)), YELLOW, 4, round=1.3)
            c.flat(on_side(box(x - .8, 11.5, x + .8, 12)), YELLOW[2])
        c.add(on_side(box(4.2, 13, 13, 22, 2)), YELLOW, 3, round=2)
        c.flat(on_side(box(5.6, 15.5, 11.4, 19.5, 1)), YELLOW[4]).flat(on_side(box(5.6, 19, 11.4, 19.5)), YELLOW[2])
        c.add(on_side(box(3.6, 21, 13.6, 26.6, 1)), RED, 3, round=1.3)
        c.flat(on_side(box(4.5, 24, 13, 24.5)), RED[1]).flat(on_side(box(4.5, 22, 13, 22.5)), RED[5])
        c.flat(on_side(poly((9.4, 15.6), (7.4, 18), (8.8, 18), (8, 19.4), (10, 17), (8.8, 17))), GUN[1])
    _pair(c, glove)


def meson_goggles(c):
    c.add(cut(ellipse(16, 13.6, 11.6, 6.6), ellipse(16, 12, 9.4, 4.4)), GUN, 2, round=1.4)
    c.add(box(5.4, 13, 26.6, 21.6, 3), GUN, 3, round=1.6)
    for x in (10.6, 21.4):
        c.add(circle(x, 17.4, 4.6), GUN, 4, round=1)
        c.add(circle(x, 17.4, 3.5), GREEN, 4, round=3, sep=False)
        c.flat(line(x - 2.4, 16.8, x - .8, 15, .5), GREEN[6]).flat(ring(x, 17.4, 2.2, .4), GREEN[2]).pin(GREEN[6], (x + 1, 19))
    screws(c, GUN, (5.6, 17), (25.4, 17))
    c.rect(14.5, 16, 3, .5, GUN[5]).rect(14.5, 18.5, 3, .5, GUN[1])
    stitches(c, GUN[5], (6, 11), (10, 8.4), (22, 8.4), (26, 11))


def headset(c):
    c.add(arc(16, 16, 9.4, 2.2, 180, 360), GUN, 4, round=1)
    c.add(box(4, 14.4, 10, 23, 2.4), GUN, 3, round=2)
    c.add(box(22, 14.4, 28, 23, 2.4), GUN, 3, round=2)
    c.add(box(8.6, 15.6, 11.6, 22, 1.2), RED, 3, round=1)
    c.add(box(20.4, 15.6, 23.4, 22, 1.2), RED, 3, round=1)
    c.add(curve((7, 23), (8, 27.4), (15, 26.6), .8), STEEL, 4, round=.8)
    c.add(line(15, 26.6, 17, 26.4, 1.5), GUN, 4, round=1.4)
    ribs(c, 5, 16, 3, 6, GUN, 3)
    ribs(c, 24, 16, 3, 6, GUN, 3)
    c.flat(arc(16, 16, 9.8, .5, 200, 290), GUN[6], only=True)
    c.add(arc(16, 16, 8.6, 1.4, 245, 295), RED, 3, round=.6)
    c.flat(circle(16, 26.4, .8), GUN[1]).pin(GREEN[5], (17, 26))


def gas_mask(c):
    c.add(poly((8, 7), (24, 7), (26, 14), (23, 22), (19, 25), (13, 25), (9, 22), (6, 14)), GUN, 3, round=3)
    for x in (11.6, 20.4):
        c.add(ellipse(x, 13, 3.9, 3.7), GUN, 5, round=.8)
        c.add(ellipse(x, 13, 2.9, 2.7), ORANGE, 4, round=2, sep=False)
        c.flat(line(x - 1.8, 12.6, x - .4, 11, .5), ORANGE[6]).flat(line(x + .8, 15, x + 1.8, 13.8, .3), ORANGE[5])
    c.add(circle(16, 23, 4.6), STEEL, 4, round=1.4)
    c.add(circle(16, 23, 2.8), GUN, 2, round=1)
    for i in range(-2, 3):
        c.rect(15.75 + i, 21, .5, 4 - abs(i) * .5, STEEL[4])
    threads(c, 12, 23, 20, 23, .1, 1, STEEL[1])
    c.flat(line(16, 7.6, 16, 11, .3), GUN[1]).flat(curve((9, 20), (12, 18), (16, 18), .3), GUN[1], only=True).flat(curve((16, 18), (20, 18), (23, 20), .3), GUN[1], only=True)
    for x in (6.6, 23.4):
        c.add(box(x, 11, x + 2, 13, .4), STEEL, 4, round=.6)
    for a in range(0, 360, 45):
        c.flat(turned(circle(16, 19.3, .4), 16, 23, a), STEEL[1])


def hard_hat(c):
    c.add(both(ellipse(16, 20, 10, 13), box(0, 0, 32, 20.6)), YELLOW, 3, round=6)
    c.add(both(ellipse(16, 20, 2.6, 14.4), box(0, 0, 32, 20)), YELLOW, 4, round=1.6)
    c.add(box(4, 19, 28, 23.4, 2), YELLOW, 4, round=1.6)
    c.add(box(13, 14.6, 19, 18.6, 1), WHITE, 5, round=1)
    c.add(circle(16, 16.6, 1.5), YELLOW, 6, round=.6)
    c.flat(circle(15.6, 16.2, .6), WHITE[6])
    c.flat(curve((8, 18), (9, 11), (12, 9), .4), YELLOW[6], only=True)
    ribs(c, 9.5, 11, 0, 3, YELLOW, 3, 1, 2)
    ribs(c, 20, 11, 0, 3, YELLOW, 3, 1, 2)
    c.rect(5.5, 22, 21, .5, YELLOW[1]).rect(5.5, 20, 21, .5, YELLOW[6])


def _boots(c, ramp, sole, base=3):
    def boot(c, on_side):
        c.add(on_side(poly((5, 7), (13, 7), (13, 19), (14, 24), (14, 26), (3.4, 26), (3.4, 21), (5, 18))), ramp, base, round=2.2)
        c.flat(on_side(curve((4.4, 21.4), (8, 19.6), (13, 21), .3)), ramp[1], only=True)
        c.add(on_side(box(3, 24.4, 14.4, 27.4, 1)), sole, 3, round=1)
        for x in range(4, 14, 2):
            c.flat(on_side(box(x, 26.5, x + .5, 27.5)), sole[0])
        c.add(on_side(box(4.6, 6, 13.4, 9.4, 1)), ramp, min(base + 1, 5), round=1)
        for y in (11.5, 13.5, 15.5, 17.5):
            c.flat(on_side(line(6.4, y, 10, y + .8, .3)), SAND[5]).flat(on_side(line(6.4, y + .8, 10, y, .3)), SAND[4])
            c.flat(on_side(circle(5.9, y + .4, .4)), STEEL[5]).flat(on_side(circle(10.5, y + .4, .4)), STEEL[5])
        for x in range(6, 13, 2):
            c.flat(on_side(box(x, 8, x + 1, 8.5)), ramp[1])
    _pair(c, boot)


def work_boots(c):
    _boots(c, BROWN, GUN)


def combat_boots(c):
    _boots(c, GUN, STEEL)


def magboots(c):
    _boots(c, STEEL, RED)
    for x in (5.5, 23.5):
        c.add(box(x, 11.5, x + 4, 17.5, .6), BLUE, 3, round=.8).rect(x + 1, 12.5, 2, 1, TEAL[5]).rect(x + 1, 14.5, 2, .5, BLUE[1]).rect(x + 1, 15.5, 2, .5, BLUE[1])
    c.rect(4, 25, 9, .5, RED[5]).rect(20, 25, 9, .5, RED[5])


def tie(c):
    c.add(poly((14, 10), (18, 10), (20.4, 22), (16, 28), (11.6, 22)), RED, 3, round=1.6)
    c.add(poly((12.4, 5), (19.6, 5), (18, 10.4), (14, 10.4)), RED, 4, round=1.4)
    for y in (13, 17, 21):
        c.flat(poly((12, y + 2), (20.4, y - 2), (20.6, y - .4), (12, y + 3.6)), YELLOW[4], only=True)
    c.flat(line(13, 11.4, 12, 21.4, .3), RED[5], only=True)
    c.flat(poly((14.6, 10.4), (17.4, 10.4), (16, 12)), RED[1], only=True)
    c.flat(line(13.6, 6, 15, 9.6, .3), RED[5], only=True).flat(line(18.4, 6, 17.4, 9.6, .3), RED[2], only=True)
    c.add(box(13, 15, 19, 16.2, .3), STEEL, 5, round=.4)


def _card(c, band, photo=SKIN):
    c.add(line(16, 3.4, 16, 8, .9), GUN, 4, round=.8)
    c.add(box(12, 5.6, 20, 9, .8), STEEL, 4, round=1)
    c.add(box(6, 8, 26, 26, 1.6), WHITE, 5, round=1.2)
    c.flat(box(7, 9, 25, 13), band[3])
    text(c, 8.5, 10, band[5], 9, 6)
    c.add(box(8.4, 14.4, 15.4, 23.6, .4), BLUE, 2, round=0)
    c.add(circle(12, 18, 2), photo, 4, round=1, sep=False)
    c.flat(both(ellipse(12, 24, 3.4, 3.8), box(9, 0, 15, 23)), band[3])
    c.rect(16.5, 14.5, 7, 1, WHITE[1])
    c.add(box(17, 19.6, 21, 23), YELLOW, 4, round=.8)
    text(c, 16.5, 16.5, WHITE[2], 8, 6)
    c.rect(17.5, 21, 3, .5, YELLOW[1]).rect(18.5, 20, .5, 2.5, YELLOW[1])
    c.flat(both(ellipse(12, 16.6, 2.2, 1.6), box(9, 14, 15, 17)), BROWN[2]).pin(INK, (11, 18), (12.5, 18))
    for i in range(3):
        c.rect(22 + i, 20, .5, 3, WHITE[1])
    c.rect(7, 24.5, 18, .5, band[3])
    c.rect(13.5, 6.5, 5, .5, STEEL[6])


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
    c.rect(10, 16.5, .5, 4.5, YELLOW[1]).rect(8, 18, 5, .5, YELLOW[1]).rect(8, 19.5, 2, .5, YELLOW[1])
    text(c, 15.5, 16.5, PURPLE[5], 9, 7, 9, step=1.5)
    c.rect(6, 12, 20, .5, GUN[3]).rect(6, 10, 20, .5, PURPLE[5])
    c.flat(poly((23.4, 20.6), (25.4, 20.6), (24.4, 22.4)), PURPLE[6])


def backpack(c):
    c.add(cut(box(12, 3.6, 20, 10, 2.4), box(14, 5.4, 18, 10, 1)), OLIVE, 2, round=1)
    c.add(box(4.6, 15, 9, 25.6, 2), OLIVE, 2, round=1.6)
    c.add(box(23, 15, 27.4, 25.6, 2), OLIVE, 2, round=1.6)
    c.add(box(7, 6, 25, 28, 4.4), OLIVE, 3, round=3)
    c.add(box(9.4, 17, 22.6, 26, 1.6), OLIVE, 4, round=1.4)
    c.rect(9.5, 19, 13, .5, OLIVE[0]).rect(9.5, 19.5, 13, .5, OLIVE[5])
    for x in (11, 19):
        c.add(box(x, 7, x + 2.4, 17, .4), BROWN, 4, round=.8)
        c.rect(x, 12.5, 2.5, 2.5, YELLOW[4]).rect(x + .5, 13, 1.5, 1, BROWN[1])
    stitches(c, OLIVE[1], (10.4, 21), (10.4, 25), (21.6, 25), (21.6, 21))
    stitches(c, OLIVE[1], (9, 9), (9, 15))
    stitches(c, OLIVE[1], (23, 9), (23, 15))
    c.rect(15.5, 19, 1, 2.5, STEEL[5]).rect(5, 18, 3.5, .5, OLIVE[4]).rect(23.5, 18, 3.5, .5, OLIVE[4])
    c.add(box(14, 9, 18, 12, .4), ORANGE, 3, round=.4).rect(14.5, 10, 3, .5, ORANGE[5])


def _cuffs(c, r, chain):
    c.add(path(chain, 1), STEEL, 3, round=1)
    for x, y in ((10, 13), (22, 19)):
        c.add(cut(circle(x, y, r), circle(x, y, r - 2.4)), STEEL, 4, round=1.3)
    c.add(box(9.4, 13 + r - 3, 14, 13 + r + .6, .8), GUN, 4, round=1)
    c.add(box(18, 18.6 - r, 22.4, 22.2 - r, .8), GUN, 4, round=1)
    for x, y in ((10, 13), (22, 19)):
        c.flat(arc(x, y, r - .7, .5, 180, 270), STEEL[6], only=True)
        threads(c, x - r + 2, y + r - 2.4, x - r + 3.4, y + r - 1, 1, 3, STEEL[1])
    c.flat(circle(11.8, 13 + r - 1.2, .5), INK).flat(circle(20.2, 20.4 - r, .5), INK)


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
    for x in (9.6, 22.4):
        c.flat(arc(x, 21, 4.6, .5, 180, 270), STEEL[6], only=True)
        c.flat(circle(x, 16.4, .5), INK)


def oxygen_tank(c):
    c.add(line(11.6, 7, 20.4, 7, 1.3), GUN, 4, round=1)
    c.add(box(14, 5, 18, 11, .6), STEEL, 4, round=1)
    c.add(box(9.6, 9.4, 22.4, 28, 5), BLUE, 3, round=5)
    c.rect(10, 15, 12, 5, WHITE[4])
    c.rect(10, 15, 2, 5, WHITE[5]).rect(10, 15, 12, .5, WHITE[6]).rect(10, 19.5, 12, .5, WHITE[2])
    c.rect(20, 15, 2, 5, WHITE[3])
    c.flat(cut(ellipse(14.4, 17.4, 1.8, 1.9), ellipse(14.4, 17.4, .9, 1)), BLUE[2]).flat(path([(17, 17.6), (18, 17), (18.8, 17.8), (17, 19), (19, 19)], .3), BLUE[2])
    c.add(circle(16, 8, 1.9), WHITE, 5, round=.6).flat(line(16, 8.2, 16.8, 7.2, .3), RED[3])
    c.flat(line(11.4, 12.4, 12.6, 10.8, .5), BLUE[6], only=True).rect(10, 23.5, 12, .5, BLUE[1]).rect(10, 24, 12, .5, BLUE[4])
    threads(c, 12, 7, 20, 7, 1.2, 1, GUN[4])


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
    c.rect(12.5, 13.5, 3.5, 2, TEAL[2]).rect(13, 14.5, .5, .5, TEAL[5]).rect(13.5, 14, .5, 1, TEAL[5]).rect(14.5, 14.5, 1, .5, TEAL[5]).rect(12.5, 16.5, 3.5, .5, STEEL[4])
    c.flat(line(5.6, 15, 9.6, 16.4, .6), ORANGE[3], only=True).flat(line(22.4, 16.4, 26.4, 15, .6), ORANGE[3], only=True)
    for x, r in ((17.6, RED), (19.2, YELLOW)):
        c.flat(circle(x, 14.4, .6), r[4])
    c.rect(17, 16.5, 2.5, .5, GREEN[4])
    stitches(c, WHITE[2], (10.4, 10), (10.4, 20.6), (21.6, 20.6), (21.6, 10))
    for x in (10, 17):
        c.rect(x, 23.5, 5, .5, WHITE[2]).rect(x, 24.5, 5, .5, WHITE[2])
    c.add(curve((20.4, 17), (24, 19), (21, 9), .6), GUN, 4, round=.5)
    c.rect(9.5, 27, 5.5, .5, GUN[1]).rect(17, 27, 5.5, .5, GUN[1])


def eva_helmet(c):
    c.add(box(7.4, 21, 24.6, 27.4, 2), STEEL, 4, round=1.6)
    c.add(ellipse(16, 14.4, 11, 10.8), WHITE, 5, round=5)
    c.add(box(7.6, 9.6, 24.4, 20, 4.6), GUN, 3, round=1)
    c.add(box(8.8, 10.8, 23.2, 18.8, 3.6), YELLOW, 3, round=2.6, sep=False)
    c.flat(poly((11, 11.4), (15, 11.4), (12, 17.6), (10, 16)), YELLOW[5])
    c.add(box(3.4, 12, 6.6, 18.4, 1.2), ORANGE, 3, round=1.2)
    c.add(box(25.4, 12, 28.6, 18.4, 1.2), ORANGE, 3, round=1.2)
    c.flat(poly((17, 11.4), (18.4, 11.4), (15.6, 18), (14, 18)), YELLOW[5]).flat(curve((20, 18), (22.6, 17.6), (22.6, 14), .4), YELLOW[1])
    c.flat(curve((8.6, 10), (11, 5.6), (16, 4.8), .5), WHITE[6], only=True)
    c.flat(line(16, 4, 16, 9, .3), WHITE[2], only=True)
    screws(c, STEEL, (9, 24), (13, 24.5), (18, 24.5), (22, 24))
    c.rect(8.5, 23, 15, .5, STEEL[1])
    c.rect(4.5, 14, 1, 2.5, ORANGE[1]).rect(26.5, 14, 1, 2.5, ORANGE[1])
    c.flat(circle(22, 7.6, .9), GUN[1]).flat(circle(22, 7.6, .5), WHITE[6])


def security_helmet(c):
    c.add(box(6, 12, 10.6, 25, 2), BLUE, 1, round=1.6, lo=0)
    c.add(box(21.4, 12, 26, 25, 2), BLUE, 1, round=1.6, lo=0)
    c.add(both(ellipse(16, 17, 11, 12.4), box(0, 0, 32, 17.6)), BLUE, 2, round=6)
    c.add(box(7, 13.6, 25, 22.4, 2.4), GLASS, 3, round=1.6)
    c.flat(poly((11, 15), (15, 15), (12.4, 21), (9.4, 21)), GLASS[5])
    c.flat(poly((17, 15), (18.4, 15), (15.8, 21), (14.4, 21)), GLASS[4])
    c.rect(6, 11, 20, 2, RED[3]).rect(6, 11, 5, 1, RED[4])
    c.add(poly((14, 5.6), (18, 5.6), (18, 8.4), (16, 10), (14, 8.4)), YELLOW, 4, round=.8)
    c.rect(6.5, 13, 19, .5, RED[1]).rect(7, 22, 18, .5, GLASS[1])
    c.flat(poly((16, 6.4), (16.6, 7.6), (16, 8.8), (15.4, 7.6)), YELLOW[1])
    c.flat(curve((8, 10), (10, 6.4), (13, 5.6), .4), BLUE[5], only=True)
    ribs(c, 20, 7, 0, 3, BLUE, 2, 1, 2)
    stitches(c, BLUE[4], (7.6, 15), (7.6, 23))
    stitches(c, BLUE[4], (24.6, 15), (24.6, 23))
    screws(c, GUN, (7, 14), (24, 14))
