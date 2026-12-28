"""People, 32 x 48, standing on the bottom edge: the head fills rows 5 to
16, the trunk 17 to 31, the legs 32 to 47 (`hitbox.ron` has the same shape).

A person's own picture is only the person, in underclothes: what they wear is
laid over them in the game, one picture for each worn thing (`worn.py`), so
clothes are never drawn here. Garments use the same shapes in another
material, so every one fits everybody. Facing east shows one side; west is
the mirror of it.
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


def boots(c, h, ramp, sole, base=3, high=40):
    """Laced boots, on the shape of `_shoes`."""
    _shoes(c, h, ramp, base, high)
    for x, w in (((12, 8.5),) if h == "e" else ((9.8, 6), (16.2, 6))):
        c.rect(x, 46, w, 1, sole[1]).rect(x, 46, w, .5, sole[4])
        top = 5.5 if h == "e" else w - .5
        c.rect(x + .5, high + .5, top - .5, .5, ramp[min(6, base + 2)]).rect(x + .5, high + 1, top - .5, .5, ramp[1])
        if h == "s":
            for y in (42, 43, 44):
                c.rect(x + 2, y, 2, .5, SAND[4]).pin(STEEL[5], (x + 1.5, y), (x + 4, y))
            c.flat(curve((x + .6, 45.6), (x + 3, 44.4), (x + 5.4, 45.6), .28), ramp[1])
        elif h == "e":
            c.flat(line(17, 42.6, 17.4, 44, .3), SAND[4]).flat(line(16, 45.8, 18.4, 44.6, .28), ramp[1])
        else:
            c.rect(x + 2.75, high + 1, .5, 5, ramp[1])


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
    for x in ((16,) if h == "e" else (8, 24)):
        for d in (-1, 0, 1):
            c.rect(x + d - .25, 31.5, .5, 1, ramp[2])


def _trunk(c, h, ramp, base=3):
    if h == "e":
        c.add(box(11, 17, 20.4, 32.4, 2), ramp, base, round=2)
    else:
        c.add(box(9.6, 17, 22.4, 32.4, 2), ramp, base, round=2.2)


def _head(c, h, skin, hair, style="short"):
    if h == "e":
        c.add(box(14, 14, 18, 18, .6), skin, 3, round=1)
        c.add(box(11, 5.4, 21, 16.4, 3), skin, 4, round=2)
        c.add(poly((20.4, 10.6), (22.2, 12.8), (20.4, 13.4)), skin, 4, round=.8, sep=False)
        c.rect(18, 10.5, 2, 1.5, WHITE[5]).rect(19, 10.5, 1, 1.5, BLUE[2]).pin(INK, (19.5, 11)).rect(18, 10, 2.5, .5, skin[1])
        c.rect(18, 9, 2.5, .5, hair[1])
        c.rect(18.5, 14.5, 2, .5, skin[1]).rect(18.5, 15, 1.5, .5, skin[3])
    elif h == "n":
        c.add(box(13.4, 14, 18.6, 18, .6), skin, 3, round=1)
        c.add(box(10.6, 5.4, 21.4, 16.4, 3), skin, 4, round=2)
    else:
        c.add(box(13.4, 14, 18.6, 18, .6), skin, 2, round=1)
        c.add(box(10.6, 5.4, 21.4, 16.4, 3), skin, 4, round=2)
        for x in (12.5, 17.5):
            c.rect(x, 10.5, 2, 1.5, WHITE[5]).rect(x + .5, 10.5, 1, 1.5, BLUE[2]).pin(INK, (x + .5, 11), (x + 1, 11))
            c.rect(x, 10, 2, .5, skin[1]).rect(x - .5, 9, 2.5, .5, hair[1])
        c.rect(15.5, 12, 1, 1, skin[5]).rect(15.5, 13, 1.5, .5, skin[2])
        c.rect(14.5, 14.5, 3, .5, skin[1]).rect(15, 15, 2, .5, skin[3])
        c.rect(11.5, 13, 1.5, 1, skin[3]).rect(19, 13, 1.5, 1, skin[3])
    _hair(c, h, hair, style)
    # The ears, before the hair that hangs over them.
    if h == "e":
        if style != "long":
            c.add(ellipse(14.6, 11.8, 1.1, 1.6), skin, 4, round=.8).pin(skin[2], (14.5, 11.5), (14.5, 12))
    elif style != "long":
        for x in (10.4, 21.6):
            c.add(ellipse(x, 11.8, .9, 1.5), skin, 3, round=.8)


def _strands(c, hair, *curves):
    for p in curves:
        c.flat(curve(*p, .28), hair[1], only=True)


def _hair(c, h, hair, style):
    """Hair as they wear it: `short`, `messy`, `long` or `crop`."""
    low = {"short": 14, "messy": 14.6, "long": 18.4, "crop": 11.6}[style]
    if h == "e":
        c.add(cut(box(10.4, 4, 21, low, 3.4), poly((16.4, 8.4), (24, 7.6), (24, 20), (15.6, 20), (15.6, 12))), hair, 3, round=1.8)
        _strands(c, hair, ((12, 6), (11.4, 9), (12.4, low - 1.4)), ((14.6, 5.4), (13.6, 9), (14.4, low - 2)), ((17, 5), (15.6, 7), (16, 8)))
        c.flat(curve((13, 5.4), (15.4, 4.6), (18, 5.4), .3), hair[5], only=True)
        if style == "messy":
            c.add(union(poly((17, 5), (22.6, 5.6), (19, 8.4)), poly((9.4, 8), (12, 6), (12, 10))), hair, 3, round=1)
        elif style == "long":
            c.add(curve((11, 12), (9.6, 16), (11.6, 20), 1.9, .8), hair, 3, round=1.4)
            c.rect(10, 14, 2.5, 1, TEAL[4])
    elif h == "n":
        c.add(box(10, 4, 22, low + .6, 3.4), hair, 3, round=2.4)
        _strands(c, hair, ((13, 6), (12.4, 10), (13.4, low - .6)), ((16, 5), (16.4, 9), (15.6, low - .4)), ((19, 6), (19.8, 10), (18.8, low - .6)))
        c.flat(curve((12.6, 6), (14.6, 4.8), (17.4, 5), .35), hair[5], only=True)
        if style == "crop":
            c.rect(12, 12, 8, .5, hair[2])
        elif style == "messy":
            c.add(union(poly((9, 7), (12, 5), (12, 9)), poly((20, 4), (23, 6.4), (20, 8)), poly((14, 3), (17, 5), (13, 6))), hair, 3, round=1)
        elif style == "long":
            c.add(poly((14, 13), (18, 13), (18.6, 20), (16, 22.4), (13.4, 20)), hair, 4, round=1.4)
            c.rect(14, 13.5, 4, 1, TEAL[4])
    else:
        fringe = {"short": ((11.8, 10), (12, 8.4), (17, 9), (20.4, 7.8), (20.4, 16), (11.8, 16)),
                  "messy": ((11.6, 11), (12.4, 8.6), (14, 10), (15.6, 8.4), (17.4, 9.6), (18.6, 8), (20.4, 10), (20.4, 18), (11.6, 18)),
                  "long": ((11.4, 11), (13, 8.4), (16, 7.4), (19, 8.4), (20.6, 11), (20.6, 20), (11.4, 20)),
                  "crop": ((11.4, 8.4), (13, 7.4), (19, 7.4), (20.6, 8.4), (20.6, 16), (11.4, 16))}[style]
        c.add(cut(box(10, 4, 22, low - 1.6 if style != "long" else 17, 3.4), poly(*fringe)), hair, 3, round=1.8, sep=False)
        _strands(c, hair, ((13, 5.4), (12, 7), (12.4, 8.6)), ((16.4, 5), (15.4, 6.4), (16, 8)), ((19, 5.4), (19.6, 7), (19, 8)))
        c.flat(curve((12.4, 6), (14, 4.8), (16.6, 4.8), .35), hair[5], only=True)
        if style == "messy":
            c.add(union(poly((9, 7), (12, 5), (12, 9)), poly((20, 4), (23, 6.4), (20, 8)), poly((14, 3), (18, 5), (13, 6))), hair, 3, round=1)


def _collar(c, h, ramp):
    if h == "s":
        c.flat(poly((13.4, 17), (18.6, 17), (16, 20)), ramp[0])
        c.add(poly((12.4, 17), (14, 16.6), (16, 19.6), (14.6, 21), (12, 19)), ramp, 4, round=.8)
        c.add(poly((19.6, 17), (18, 16.6), (16, 19.6), (17.4, 21), (20, 19)), ramp, 4, round=.8)
        c.rect(15.5, 20, .5, 9, ramp[1]).rect(16, 20, .5, 9, ramp[4]).rect(15.5, 21, 1, 1, STEEL[5])
    elif h == "n":
        c.rect(12.5, 17, 7, 1, ramp[4]).rect(12.5, 18, 7, .5, ramp[1])
        c.flat(curve((10.6, 20), (16, 22), (21.4, 20), .28), ramp[1])
    else:
        c.rect(14, 17, 5, 1, ramp[4]).rect(14, 18, 5, .5, ramp[1])


def _belt(c, h, ramp, buckle=YELLOW):
    x0, x1 = (11, 20.5) if h == "e" else (9.5, 22.5)
    c.rect(x0, 29, x1 - x0, 2, ramp[2]).rect(x0, 29, x1 - x0, .5, ramp[4]).rect(x0, 30.5, x1 - x0, .5, ramp[0])
    for x in ((12, 18) if h == "e" else (11.5, 20)):
        c.rect(x, 28.5, .5, 3, ramp[1])
    if h == "s":
        c.rect(14.5, 28.5, 3, 3, buckle[2]).rect(14.5, 28.5, 3, .5, buckle[5]).rect(15.5, 29.5, 1, 1, ramp[1])


def _creases(c, h, ramp):
    """The folds and seams of overalls."""
    for p in ((((13.4, 36), (15, 37), (17, 36.4)), ((14, 40.6), (15.4, 41), (17, 40.4))) if h == "e" else
              (((11, 36), (12.6, 37), (14.6, 36.2)), ((17.4, 36.2), (19.4, 37), (21, 36)),
               ((11, 40.6), (13, 41), (15, 40.4)), ((17, 40.4), (19, 41), (21, 40.6)))):
        c.flat(curve(*p, .3), ramp[2], only=True)
    if h == "e":
        c.flat(line(15, 32, 14.8, 45, .28), ramp[1], only=True)


def _sleeves(c, h, ramp, cuffs=None):
    """Elbows, cuffs and shoulder seams, on the arms."""
    if h == "e":
        c.flat(curve((14, 24), (15.4, 25), (17.4, 24.4), .3), ramp[1], only=True).flat(curve((13.6, 19.6), (15.6, 21), (17.8, 19.6), .28), ramp[1], only=True)
        c.rect(14, 28, 4, 1, cuffs or ramp[4]).rect(14, 27.5, 4, .5, ramp[1])
        return
    for x, m in ((8.4, 1), (23.6, -1)):
        c.flat(curve((x - 1.8, 24), (x, 25), (x + 1.6, 24.4), .3), ramp[1], only=True)
        c.flat(line(x + 1.4 * m, 18.6, x + 2 * m, 22, .28), ramp[1], only=True)
        c.rect(x - 2.4, 28, 4.5, 1, cuffs or ramp[4]).rect(x - 2.4, 27.5, 4.5, .5, ramp[1])


def suit(c, h, top, legs=None, cuffs=None, belt=GUN, extra=None):
    """Trunk, arms and legs in one material: overalls."""
    legs = legs or top
    _legs(c, h, legs)
    _creases(c, h, legs)
    _trunk(c, h, top)
    _collar(c, h, top)
    if h == "s":
        c.rect(11, 22, 3.5, .5, top[1]).rect(11, 22.5, 3.5, .5, top[4]).rect(11, 25, 3.5, .5, top[2])
    if extra:
        extra(c, h)
    _belt(c, h, belt)
    _arm(c, h, top)
    _sleeves(c, h, top, cuffs)
    return c


def _feet(c, h, skin):
    if h == "e":
        c.add(poly((12.6, 43), (17, 43), (17.4, 44.6), (19.6, 45.6), (19.6, 46.8), (12.6, 46.8)), skin, 4, round=1.1)
    else:
        for x in (10.6, 16.6):
            c.add(box(x, 43.4, x + 4.8, 46.8, 1.2), skin, 4, round=1.1)
            if h == "s":
                for i in range(4):
                    c.rect(x + 1 + i, 46, .5, 1, skin[2])


def body(h, hair=BROWN, skin=SKIN, style="short", beard=False, limbs=True):
    """Somebody in underclothes: a vest and shorts. Without `limbs`, what is
    left of them once those are drawn apart (`limb`)."""
    c = Canvas(32, ROWS)
    if limbs:
        if h != "e":
            _hands(c, h, skin)
        _legs(c, h, skin, 4)
        for x in ((15,) if h == "e" else (13.2, 18.8)):
            c.flat(curve((x - 1.4, 38.6), (x, 39.4), (x + 1.4, 38.6), .3), skin[2], only=True)
        _feet(c, h, skin)
    _trunk(c, h, WHITE, 3)
    c.flat(both(box(9, 29, 23, 32.6), lambda x, y: -1), GUN[3], only=True)
    legs = box(12.4, 30, 18.6, 35, .6) if h == "e" else union(box(10.4, 30, 16, 35, .6), box(16, 30, 21.6, 35, .6))
    c.add(legs, GUN, 4, round=1.2)
    c.rect(11 if h == "e" else 10, 29.5, 9 if h == "e" else 12, 1, GUN[5])
    if h != "e":
        c.rect(15.75, 31, .5, 4, GUN[1])
        c.flat(poly((12.6, 17), (19.4, 17), (18, 19.6), (16, 20.4), (14, 19.6)), skin[4])
        c.flat(curve((12.6, 17.4), (16, 23.2), (19.4, 17.4), .28), WHITE[1])
        c.flat(curve((10.6, 27), (13, 28), (15, 27.4), .3), WHITE[2])
    _head(c, h, skin, hair, style)
    if beard and h != "n":
        if h == "s":
            c.add(cut(box(11, 12.6, 21, 16.8, 2.6), poly((11, 12), (21, 12), (19.4, 13.6), (12.6, 13.6)), box(14, 13.4, 18, 15, .5)),
                  hair, 2, round=1, sep=False)
            c.rect(14, 13.5, 4, .5, hair[2])
        else:
            c.add(cut(box(14.6, 12.4, 21.2, 16.8, 2), box(17.6, 12, 22, 14), box(18.6, 14, 22, 15)), hair, 2, round=1, sep=False)
    if not limbs:
        return c.outline()
    if h == "e":
        _hands(c, h, skin)
    _arm(c, h, skin, 4)
    # The vest's shoulder straps, and the elbows.
    for x in ((15.6,) if h == "e" else (8.4, 23.6)):
        c.flat(curve((x - 1.6, 24.4), (x, 25), (x + 1.4, 24.4), .3), skin[2], only=True)
    return c.outline()


def crew(h, limbs=True):
    return body(h, limbs=limbs, hair=BROWN)


def crew_assistant(h, limbs=True):
    return body(h, limbs=limbs, hair=ORANGE, style="messy")


def crew_engineer(h, limbs=True):
    return body(h, limbs=limbs, hair=BROWN, style="crop", beard=True)


def crew_quartermaster(h, limbs=True):
    return body(h, limbs=limbs, hair=GUN, style="short", beard=True)


def crew_medic(h, limbs=True):
    return body(h, limbs=limbs, hair=YELLOW, style="long")


def player(h, limbs=True):
    """The first one played."""
    return body(h, limbs=limbs, hair=ROCK)


def raider(h, limbs=True):
    return body(h, limbs=limbs, hair=BROWN, style="messy")


PEOPLE = (crew, crew_assistant, crew_engineer, crew_quartermaster, crew_medic, player, raider)


def limb(kind, right, h):
    """One arm or leg of `kind` (`arm`, `salvage_leg`), laid on a body drawn
    without. East shows the right side: of a left limb just what shows past
    the other."""
    c = Canvas(32, ROWS)
    leg = kind.endswith("leg")
    made = kind.split("_")[0] if "_" in kind else ""
    ramp, base = {"": (SKIN, 4), "salvage": (STEEL, 2), "bionic": (WHITE, 4)}[made]
    joint, light = (BROWN, ORANGE[3]) if made == "salvage" else (GUN, BLUE[4])
    near = right or h != "e"
    # Seen from the front a person's right is on the left.
    side = {"s": -1 if right else 1, "n": 1 if right else -1, "e": 0}[h]
    if leg:
        x = 16 + side * 2.85 if side else (15 if near else 16)
        x0, x1 = x - 2.8, x + 2.8
        if h == "e":
            c.add(box(x0, 30, x1, 45, 1), ramp, base - (not near), round=1.5)
            foot = poly((x0, 43), (x1 - .4, 43), (x1, 44.6), (x1 + 2.2, 45.6), (x1 + 2.2, 46.8), (x0, 46.8))
        else:
            c.add(box(x0, 30, x1, 45.4, 1), ramp, base, round=1.6)
            foot = box(x - 2.5, 43.4, x + 2.5, 46.8, 1.2)
        c.add(foot, ramp, base, round=1.1)
        if made:
            c.add(circle(x, 38.6, 2), joint, 3, round=1.2)
            c.flat(circle(x, 38.6, .8), light)
            c.rect(x - 1.5, 42.5, 3, .5, joint[2])
        else:
            c.flat(curve((x - 1.4, 38.6), (x, 39.4), (x + 1.4, 38.6), .3), ramp[2], only=True)
    elif near:
        x = 16 + side * 7.2 if side else 15.6
        hx = 16 + side * 8 if side else 16
        c.add(circle(hx, 31, 1.8), joint if made == "bionic" else ramp, base if made != "bionic" else 3, round=1.4)
        c.add(line(x, 20, hx if side else 15.8, 29, 2.1, 1.9), ramp, base, round=1.8)
        for d in (-1, 0, 1):
            c.rect(hx + d - .25, 31.5, .5, 1, ramp[2] if made != "bionic" else GUN[1])
        if made:
            c.add(circle((x + hx) / 2, 24.8, 1.8), joint, 3, round=1.2)
            c.flat(circle((x + hx) / 2, 24.8, .7), light)
        else:
            c.flat(curve((x - 1.6, 24.4), (x, 25), (x + 1.4, 24.4), .3), ramp[2], only=True)
    return c.outline()


LIMBS = tuple(made + kind for made in ("", "salvage_", "bionic_") for kind in ("arm", "leg"))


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
    if h == "s":
        text(c, 13.5, 24.5, STEEL[5], 5)
        screws(c, STEEL, (10.5, 18.5), (20.5, 18.5), (10.5, 26.5), (20.5, 26.5))
        c.rect(14, 22, 4, .5, on(YELLOW[6]))
    for x in ((15,) if h == "e" else (13.2, 18.8)):
        c.add(box(x - 2, 36, x + 2, 39, .8), STEEL, 4, round=.8).rect(x - 1, 37.5, 2, .5, STEEL[1])
        c.rect(x - .25, 40, .5, 2, GUN[5])
        c.rect(x - 2, 44.5, 4, .5, STEEL[1])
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
    for x in ((15.8,) if h == "e" else (8.4, 23.6)):
        c.add(circle(x, 24.8, 1.6), STEEL, 4, round=.8).pin(INK, (x - .25, 24.5))
        c.rect(x - 1.5, 27.5, 3, .5, STEEL[5]).rect(x - .5, 20, .5, 3, GUN[6])
    c.rect(x0 + 2.5, 5.5, x1 - x0 - 5, .5, STEEL[6]).rect(x0 + 1.5, 14.5, x1 - x0 - 3, .5, STEEL[1])
    if h != "e":
        c.add(line(21.4, 7, 22.6, 2.6, .5), STEEL, 4, round=.4).pin(on(RED[4]), (22.5, 2))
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
    threads(c, s, 26, s + (3 if h == "e" else 0), 31, 1.4, 4, STEEL[1])
    screws(c, YELLOW, (7, 22.5), (24, 22.5), (7, 31), (24, 31), base=3)
    c.rect(7, 32, 18, .5, YELLOW[1]).rect(12, 14, 8, .5, STEEL[6]).add(line(18.6, 13, 19.4, 8.6, .5), STEEL, 4, round=.4)
    c.pin(on(RED[4]), (19, 8))
    for x in ((9, 16, 23) if h == "e" else (9, 23)):
        c.flat(circle(x, 41.6, 1.2), STEEL[1]).pin(STEEL[6], (x - .5, 41))
    return c.outline()


def cyborg_drone(h):
    """A hovering eye."""
    c = Canvas(32, ROWS)
    for x in ((8, 24) if h != "e" else (10, 22)):
        c.add(line(16, 20, x, 13, 1.2), GUN, 4, round=1)
        c.add(ellipse(x, 12, 5, 1.6), STEEL, 5, round=1)
        c.add(circle(x, 12, 1.2), RED, 4, round=1)
        c.flat(line(x - 4.4, 11.6, x + 4.4, 11.6, .28), STEEL[6], only=True)
    c.add(circle(16, 22, 7), WHITE, 4, round=4)
    c.flat(curve((9.4, 24), (16, 28.6), (22.6, 24), .28), WHITE[1], only=True).flat(line(16, 15.4, 16, 18, .28), WHITE[1], only=True)
    screws(c, WHITE, (11, 19), (20, 19))
    if h == "s":
        c.add(circle(16, 22.6, 3.8), GUN, 1, round=0)
        c.flat(circle(16, 22.6, 2.3), on(TEAL[4]))
        c.flat(ring(16, 22.6, 1.6, .4), on(TEAL[2])).flat(circle(15.2, 21.6, .7), on(TEAL[6]))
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
