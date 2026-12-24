"""People, 32 x 48, standing on the bottom edge: the head fills rows 5 to
16, the trunk 17 to 31, the legs 32 to 47 (`hitbox.ron` has the same shape).

What someone wears is drawn over them by the same shapes in another
material, so every garment fits everybody. Facing east shows one side; west
is the mirror of it.
"""
from kit import *

ROWS = 48


def _legs(c, h, ramp, base=3):
    if h == "e":
        c.add(box(13, 30, 18.6, 45, 1), ramp, base - 1, round=1.4)
        c.add(box(12.4, 30, 17.6, 45.6, 1), ramp, base, round=1.6)
    else:
        c.add(box(10.4, 30, 16.2, 45.4, 1), ramp, base, round=1.6)
        c.add(box(15.8, 30, 21.6, 45.4, 1), ramp, base, round=1.6)


def _shoes(c, h, ramp, base=3, high=42):
    if h == "e":
        c.add(poly((13, high), (18, high), (18.4, 44), (20.4, 45), (20.4, 47), (13, 47)), ramp, base - 1, round=1.2)
        c.add(poly((12, high), (17.4, high), (17.6, 44), (20, 45), (20, 47), (12, 47)), ramp, base, round=1.2)
    else:
        c.add(box(9.8, high, 15.8, 47, 1.2), ramp, base, round=1.3)
        c.add(box(16.2, high, 22.2, 47, 1.2), ramp, base, round=1.3)


def _arm(c, h, ramp, base=3, w=2.1):
    """The arms, down at the sides. Facing east only the near one shows."""
    if h == "e":
        c.add(line(15.6, 20, 15.8, 29, w + .1, w - .2), ramp, base, round=1.8)
    else:
        c.add(line(8.8, 20, 8, 29, w, w - .2), ramp, base, round=1.8)
        c.add(line(23.2, 20, 24, 29, w, w - .2), ramp, base, round=1.8)


def _hands(c, h, ramp, base=4, r=1.8):
    if h == "e":
        c.add(circle(16, 31, r), ramp, base, round=1.4)
    else:
        c.add(circle(8, 31, r), ramp, base, round=1.4)
        c.add(circle(24, 31, r), ramp, base, round=1.4)


def _trunk(c, h, ramp, base=3):
    if h == "e":
        c.add(box(11, 17, 20.4, 32.4, 2), ramp, base, round=2)
    else:
        c.add(box(9.6, 17, 22.4, 32.4, 2), ramp, base, round=2.2)


def _head(c, h, skin, hair):
    if h == "e":
        c.add(box(14, 14, 18, 18, .6), skin, 3, round=1)
        c.add(box(11, 5.4, 21, 16.4, 3), skin, 4, round=2)
        c.dot(skin[3], (21, 12)).dot(skin[4], (21, 11))
        c.rect(18, 10, 1, 2, INK)
        c.rect(18, 14, 2, 1, skin[2])
        c.add(cut(box(10.4, 4, 21, 14, 3.4), poly((16.4, 8.4), (24, 7.6), (24, 18), (15, 18), (15, 12))), hair, 3, round=1.8)
        c.dot(skin[3], (15, 12), (15, 11))
    elif h == "n":
        c.add(box(13.4, 14, 18.6, 18, .6), skin, 3, round=1)
        c.add(box(10.6, 5.4, 21.4, 16.4, 3), skin, 4, round=2)
        c.add(box(10, 4, 22, 14.6, 3.4), hair, 3, round=2.4)
        c.flat(curve((13, 6), (13, 10), (14, 14), .5), hair[2])
        c.flat(curve((18, 6), (19, 10), (18, 14), .5), hair[2])
    else:
        c.add(box(13.4, 14, 18.6, 18, .6), skin, 2, round=1)
        c.add(box(10.6, 5.4, 21.4, 16.4, 3), skin, 4, round=2)
        c.add(cut(box(10, 4, 22, 12.4, 3.4), poly((11.8, 9.6), (13.6, 8.4), (17, 9.2), (20.4, 8.2), (20.4, 16), (11.8, 16))),
              hair, 3, round=1.8, sep=False)
        c.dot(hair[2], (12, 9), (13, 8), (16, 9), (17, 9), (15, 9), (14, 9), (18, 8), (19, 8))
        c.rect(13, 11, 1, 2, INK).rect(18, 11, 1, 2, INK)
        c.dot(WHITE[5], (12, 11), (19, 11)).dot(skin[5], (14, 13), (15, 10))
        c.dot(skin[3], (16, 13), (20, 13), (20, 14)).rect(15, 15, 2, 1, skin[2])


def _collar(c, h, ramp):
    if h == "s":
        c.rect(14, 17, 4, 1, ramp[1]).rect(15, 18, 2, 1, ramp[1])
        c.rect(16, 19, 1, 8, ramp[2])
    elif h == "n":
        c.rect(13, 17, 6, 1, ramp[2])


def _belt(c, h, ramp, buckle=YELLOW):
    x0, x1 = (11, 20) if h == "e" else (10, 22)
    c.rect(x0, 29, x1 - x0, 2, ramp[2]).rect(x0, 29, x1 - x0, 1, ramp[3])
    if h == "s":
        c.rect(15, 29, 2, 2, buckle[4])
    # The arm hangs in front of it.


def suit(c, h, top, legs=None, cuffs=None, belt=GUN):
    """Trunk, arms and legs in one material: overalls."""
    legs = legs or top
    _legs(c, h, legs)
    _trunk(c, h, top)
    _collar(c, h, top)
    _belt(c, h, belt)
    _arm(c, h, top)
    if cuffs:
        for x in ((14, 5),) if h == "e" else ((6, 4), (22, 4)):
            c.rect(x[0], 27, x[1], 1, cuffs)
    return c


def person(h, top, legs, shoes, hair=BROWN, skin=SKIN, extra=None, cap=None, sleeves=None):
    c = Canvas(32, ROWS)
    if h != "e":
        _hands(c, h, skin)
    _legs(c, h, legs)
    _shoes(c, h, shoes)
    _trunk(c, h, top)
    _collar(c, h, top)
    _belt(c, h, GUN)
    _head(c, h, skin, hair)
    if h == "e":
        _hands(c, h, skin)
    if extra:
        extra(c, h)
    _arm(c, h, sleeves or top)
    if cap:
        _cap(c, h, cap)
    return c.outline()


def _cap(c, h, ramp):
    c.add(both(box(9.6, 3, 22.4, 14, 4), box(0, 0, 32, 8.4)) if h != "e" else both(box(10, 3, 21.4, 14, 4), box(0, 0, 32, 8.4)),
          ramp, 3, round=2)
    if h == "s":
        c.add(box(10, 7.6, 22, 9.6, .8), ramp, 2, round=.8)
        c.rect(15, 5, 2, 2, WHITE[5])
    elif h == "e":
        c.add(box(18, 7.6, 25, 9.4, .8), ramp, 2, round=.8)


def crew(h):
    return person(h, BLUE, GUN, GUN)


def crew_assistant(h):
    def extra(c, h):
        if h == "s":
            c.rect(18, 21, 3, 1, STEEL[1])
    return person(h, STEEL, STEEL, BROWN, hair=ORANGE, extra=extra)


def crew_engineer(h):
    def extra(c, h):
        w = (11, 9) if h == "e" else (10, 12)
        c.rect(w[0], 24, w[1], 2, YELLOW[5])
        if h == "s":
            c.rect(12, 18, 2, 6, YELLOW[5]).rect(18, 18, 2, 6, YELLOW[5])
        elif h == "n":
            c.rect(12, 18, 2, 6, YELLOW[5]).rect(18, 18, 2, 6, YELLOW[5])
    return person(h, ORANGE, BLUE, BROWN, hair=BROWN, extra=extra, cap=BLUE)


def crew_quartermaster(h):
    def extra(c, h):
        if h != "e":
            c.flat(both(line(11, 18, 21, 28, 1), box(10, 17, 22, 29)), ORANGE[4] if h == "s" else ORANGE[3])
        else:
            c.rect(12, 18, 2, 11, ORANGE[4])
        if h == "s":
            c.add(box(18, 21, 23.4, 28, .6), WHITE, 5, round=.8)
            c.rect(19, 23, 3, 1, WHITE[2]).rect(19, 25, 3, 1, WHITE[2])
    return person(h, OLIVE, BROWN, BROWN, hair=BROWN, extra=extra, cap=OLIVE)


def crew_medic(h):
    def extra(c, h):
        x = {"s": 18, "n": 15, "e": 17}[h]
        if h == "e":
            c.rect(17, 19, 3, 1, TEAL[3]).rect(18, 18, 1, 3, TEAL[3])
        else:
            c.rect(x, 21, 3, 1, TEAL[3]).rect(x + 1, 20, 1, 3, TEAL[3])
        c.add(box(9.6, 30, 22.4, 36, 1) if h != "e" else box(11, 30, 20, 36, 1), WHITE, 4, round=1.6)
        if h == "s":
            c.rect(16, 30, 1, 6, WHITE[2])
    return person(h, WHITE, TEAL, WHITE, hair=YELLOW, extra=extra)


def player(h):
    """The first one played: dark blues with teal piping."""
    def extra(c, h):
        if h == "e":
            c.rect(12, 18, 1, 11, TEAL[4])
        else:
            c.rect(11, 19, 1, 10, TEAL[4]).rect(20, 19, 1, 10, TEAL[4])
        if h == "s":
            c.rect(17, 21, 3, 2, TEAL[4]).dot(TEAL[6], (17, 21))
    return person(h, HULL, GUN, GUN, hair=ROCK, extra=extra)


def raider(h):
    def extra(c, h):
        if h == "e":
            c.add(box(11.4, 12.4, 21.6, 16.8, 1.4), RED, 3, round=1)
            c.rect(11, 7, 10, 1, RED[3])
        elif h == "s":
            c.add(poly((10.6, 12.6), (21.4, 12.6), (20, 17), (16, 19), (12, 17)), RED, 3, round=1)
            c.flat(line(12, 18.6, 20, 28, .9), BROWN[4])
        else:
            c.add(box(10.6, 12, 21.4, 14.6, .8), RED, 3, round=.8)
            c.flat(line(20, 18.6, 12, 28, .9), BROWN[4])
        if h != "e":
            c.add(ellipse(8.4, 19.4, 3, 2.4), STEEL, 3, round=1.6)
            c.add(ellipse(23.6, 19.4, 3, 2.4), STEEL, 3, round=1.6)
    return person(h, GUN, OLIVE, GUN, hair=BROWN, extra=extra)


# -- machines that walk ------------------------------------------------------

def cyborg(h):
    c = Canvas(32, ROWS)
    if h != "e":
        for x in (8, 24):
            c.add(circle(x, 31, 2), GUN, 4, round=1.4)
    _legs(c, h, GUN)
    _shoes(c, h, STEEL)
    _trunk(c, h, STEEL, 4)
    if h == "s":
        c.add(box(12.4, 20, 19.6, 26, 1), GUN, 2, round=.8)
        c.rect(14, 22, 4, 2, on(YELLOW[4]))
    elif h == "n":
        for y in (20, 23, 26):
            c.rect(13, y, 6, 1, STEEL[1])
    _belt(c, h, GUN, YELLOW)
    x0, x1 = (11, 21) if h == "e" else (10.4, 21.6)
    c.add(box(x0, 4.6, x1, 16.8, 2.6), STEEL, 4, round=2)
    if h == "s":
        c.add(box(12, 9, 20, 13, 1), GUN, 1, round=0)
        c.rect(13, 10, 6, 2, on(YELLOW[4])).rect(13, 10, 2, 1, on(YELLOW[6]))
    elif h == "e":
        c.add(box(16, 9, 21.4, 13, .8), GUN, 1, round=0)
        c.rect(18, 10, 3, 2, on(YELLOW[4]))
        c.add(circle(13.4, 11, 1.6), GUN, 4, round=1)
    else:
        c.rect(14, 8, 4, 1, STEEL[2]).rect(14, 10, 4, 1, STEEL[2]).rect(14, 12, 4, 1, STEEL[2])
    if h == "e":
        c.add(circle(16, 31, 2), GUN, 4, round=1.4)
    _arm(c, h, GUN, 4)
    return c.outline()


def cyborg_utility(h):
    """A tracked hauler with a claw."""
    c = Canvas(32, ROWS)
    c.add(box(5, 36, 27, 47, 4), GUN, 2, round=2)
    for x in ((9, 16, 23) if h == "e" else (9, 23)):
        c.add(circle(x, 41.6, 2.8), STEEL, 3, round=1.4)
    if h != "e":
        for y in range(37, 47, 2):
            c.rect(6, y, 5, 1, GUN[0]).rect(21, y, 5, 1, GUN[0])
        c.add(box(12, 37, 20, 45, .6), GUN, 3, round=1)
    c.add(box(6, 21, 26, 37.4, 2.4), YELLOW, 3, round=2.2)
    for x in range(8, 25, 5):
        c.flat(poly((x + 1.6, 33), (x + 4, 33), (x + 2, 36.4), (x - .4, 36.4)), GUN[1])
    if h == "n":
        for y in (24, 26, 28):
            c.rect(11, y, 10, 1, YELLOW[1])
    else:
        c.add(box(10, 23.6, 22, 30, 1), GUN, 3, round=1)
        c.rect(12, 25, 3, 1, on(GREEN[5])).rect(12, 27, 6, 1, STEEL[4])
    c.add(box(11, 13, 21, 22, 2), STEEL, 4, round=1.8)
    if h == "s":
        c.rect(13, 16, 6, 3, GUN[1]).rect(14, 17, 4, 1, on(TEAL[5]))
    elif h == "e":
        c.rect(17, 16, 4, 3, GUN[1]).rect(18, 17, 3, 1, on(TEAL[5]))
    s = {"s": 25.6, "n": 6.4, "e": 24}[h]
    c.add(line(s, 25, s + (3 if h == "e" else 0), 32, 1.6), STEEL, 4, round=1.4)
    c.add(cut(circle(s + (3 if h == "e" else 0), 34, 2.6), circle(s + (3 if h == "e" else 0), 35.4, 1.2)), GUN, 4, round=1)
    return c.outline()


def cyborg_drone(h):
    """A hovering eye."""
    c = Canvas(32, ROWS)
    for x in ((8, 24) if h != "e" else (10, 22)):
        c.add(line(16, 20, x, 13, 1.2), GUN, 4, round=1)
        c.add(ellipse(x, 12, 5, 1.6), STEEL, 5, round=1)
        c.add(circle(x, 12, 1.2), RED, 4, round=1)
    c.add(circle(16, 22, 7), WHITE, 4, round=4)
    if h == "s":
        c.add(circle(16, 22.6, 3.8), GUN, 1, round=0)
        c.flat(circle(16, 22.6, 2.3), on(TEAL[4]))
        c.dot(on(TEAL[6]), (15, 21))
    elif h == "e":
        c.add(ellipse(21, 22.6, 2.2, 3.8), GUN, 1, round=0)
        c.flat(ellipse(21.4, 22.6, 1.2, 2.3), on(TEAL[4]))
    else:
        for y in (20, 22, 24):
            c.rect(13, y, 7, 1, WHITE[2])
    c.add(line(16, 29, 16, 32, 1.4), GUN, 4, round=1)
    c.add(line(16, 32, 12.6, 35, .9), STEEL, 4, round=.8)
    c.add(line(16, 32, 19.4, 35, .9), STEEL, 4, round=.8)
    c.outline()
    # The shadow of something not on the floor.
    c.flat(ellipse(16, 45.6, 6, 1.6), GUN[0])
    return c


ALL = [player, crew, crew_assistant, crew_engineer, crew_quartermaster, crew_medic, raider, cyborg,
       cyborg_utility, cyborg_drone]
