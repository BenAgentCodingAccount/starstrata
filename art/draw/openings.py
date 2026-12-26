"""Doors, airlocks and windows. Each runs with its wall: seen from the
front in a wall going east and west, from on top in one going north and
south."""
from kit import *

from .ground import E, HULL, N, S, W, floor, front, rim, roof, wall_top


def upright(mask):
    """Whether its wall runs north and south."""
    return bool(mask & (N | S)) and mask & (E | W) != (E | W)


def _caution(c, x, y, w, h):
    """Slanted stripes, yellow and black."""
    for i in halves(w):
        for j in halves(h):
            c.pin(YELLOW[3] if (x + i + y + j) // 3 % 2 else GUN[1], (x + i, y + j))


def _threshold(c):
    """The sill underfoot in a doorway."""
    c.over(floor())
    c.rect(0, 0, 32, 32, GUN[3])
    for i in range(0, 32, 2):
        c.rect(0, i, 32, .5, GUN[4]).rect(0, i + .5, 32, .5, GUN[2])


def _leaf(c, x0, x1, ramp, air, hinge):
    """One leaf of a door, from the front."""
    w = x1 - x0
    c.rect(x0, 13, w, 18, ramp[3]).rect(x0, 13, w, .5, ramp[5]).rect(x0, 13, .5, 18, ramp[4])
    c.rect(x1 - .5, 13, .5, 18, ramp[1]).rect(x0, 30, w, 1, ramp[1])
    if w > 8:
        c.rect(x0 + 2, 15, w - 4, 6, ramp[0]).rect(x0 + 2.5, 15.5, w - 5, 5, GLASS[3])
        c.rect(x0 + 2.5, 15.5, w - 5, .5, GLASS[1]).rect(x0 + 2.5, 19, w - 5, 1.5, GLASS[2])
        c.flat(line(x0 + 4, 19, x0 + 6.5, 16.5, .4), GLASS[5]).pin(GLASS[5], (x0 + 7.5, 17), (x0 + 7, 17.5))
        c.rect(x0 + 2, 21, w - 4, .5, ramp[5])
        c.rect(x0 + 2, 23, w - 4, .5, ramp[1]).rect(x0 + 2, 23.5, w - 4, .5, ramp[5])
        screws(c, ramp, (x0 + 1, 14), (x1 - 2, 14))
        # The grip, by the edge that opens.
        c.rect(x1 - 2.5 if hinge == 0 else x0 + 1.5, 22, 1, 3.5, STEEL[5]).rect(x1 - 2 if hinge == 0 else x0 + 2, 22.5, .5, 3, STEEL[2])
        if air:
            _caution(c, x0 + 1, 26, w - 2, 3)
        else:
            ribs(c, x0 + 3, 26, w - 6, 3, ramp, 3)


def _door(mask, ramp, open_, air):
    c = Canvas()
    lamp = GREEN if open_ else (RED if air else YELLOW)
    if upright(mask):
        _threshold(c)
        for x in (0, 1, 2, 29, 30, 31):
            c.rect(x, 0, 1, 32, GUN[1])
        c.rect(3, 0, .5, 32, INK).rect(28.5, 0, .5, 32, INK)
        spans = ((0, 6), (26, 32)) if open_ else ((0, 16), (16, 32))
        for i, (a, b) in enumerate(spans):
            c.rect(8, a, 16, b - a, ramp[3])
            c.rect(8, a, .5, b - a, INK).rect(23.5, a, .5, b - a, INK)
            c.rect(8.5, a, 2.5, b - a, ramp[5]).rect(8.5, a, .5, b - a, ramp[6]).rect(21, a, 2.5, b - a, ramp[2])
            c.rect(12, a, 8, b - a, ramp[4]).rect(19.5, a, .5, b - a, ramp[2]).rect(11.5, a, .5, b - a, ramp[2])
            edge = b - 1 if i == 0 else a
            c.rect(8, edge, 16, 1, ramp[0]).rect(8.5, edge - .5 if i == 0 else edge + 1, 15, .5, ramp[5 if i else 2])
            if not open_:
                c.rect(13, a + 5, 6, 6, ramp[1]).rect(13.5, a + 5.5, 5, 5, GUN[1])
                c.flat(circle(16, a + 8, 2), on(lamp[4]) if i == 0 else ramp[2])
                if i == 0:
                    c.flat(ellipse(15.4, a + 7.2, .9, .6), on(lamp[6]))
                screws(c, ramp, (13, a + 2.5), (18, a + 2.5), (13, a + 12.5), (18, a + 12.5))
                if air:
                    _caution(c, 12, a + 1 if i else b - 4, 8, 3)
            elif i == 0:
                c.rect(13.5, .5, 5, 4, ramp[1]).rect(14, 1, 4, 3, on(lamp[4])).rect(14, 1, 2, .5, on(lamp[6]))
        for y in (0, 31.5):
            c.rect(0, y, 32, .5, HULL[0])
        return c
    # The wall's cap goes on over it, then the leaves, below.
    c.over(wall_top(mask | N | S))
    c.rect(0, 0, 32, .5, HULL[0]).rect(0, .5, 32, 2.5, HULL[5]).rect(0, .5, 32, .5, HULL[6]).rect(0, 3, 32, .5, HULL[1])
    c.rect(0, 8, 32, .5, HULL[1]).rect(0, 8.5, 32, 2.5, HULL[4]).rect(0, 8.5, 32, .5, HULL[5]).rect(0, 11, 32, 1, INK)
    screws(c, HULL, (2, 5.5), (7, 5.5), (24, 5.5), (29, 5.5))
    c.rect(10.5, 4.5, 11, 4, HULL[1]).rect(11, 5, 10, 3, ramp[2]).rect(11, 5, 10, .5, ramp[5]).rect(11, 7.5, 10, .5, ramp[1])
    c.rect(14.5, 5.5, 3, 2, INK).rect(15, 6, 2, 1, on(lamp[4])).pin(on(lamp[6]), (15, 6))
    for x in (0, 29):
        c.rect(x, 12, 3, 20, HULL[3]).rect(x, 12, .5, 20, HULL[5]).rect(x + 2.5, 12, .5, 20, HULL[1])
        screws(c, HULL, (x + 1, 14), (x + 1, 21), (x + 1, 28))
    c.rect(0, 31.5, 32, .5, HULL[0])
    if open_:
        f = Canvas()
        _threshold(f)
        f.erase(box(-1, -1, 33, 12)).erase(box(-1, -1, 3, 33)).erase(box(29, -1, 33, 33))
        c.over(f)
        c.rect(3, 12, 26, 3, GUN[1]).rect(3, 12, 26, 1, INK).rect(3, 15, 26, .5, GUN[2])
        _leaf(c, 3, 6, ramp, air, 0)
        _leaf(c, 26, 29, ramp, air, 1)
    else:
        c.rect(3, 12, 26, 20, INK)
        _leaf(c, 3, 16, ramp, air, 0)
        _leaf(c, 16, 29, ramp, air, 1)
    return c


def door_closed(mask):
    return _door(mask, ORANGE, False, False)


def door_open(mask):
    return _door(mask, ORANGE, True, False)


def airlock_sealed(mask):
    return _door(mask, RED, False, True)


def airlock_open(mask):
    return _door(mask, RED, True, True)


def panes(up):
    """The glass of a window, as boxes."""
    if up:
        return [(8, 2, 24, 15), (8, 17, 24, 30)]
    return [(2, 9, 15, 26), (17, 9, 30, 26)]


def _frame(mask):
    up = upright(mask)
    c = Canvas()
    if up:
        c.over(wall_top(mask | N | S))
        c.rect(6, 0, 20, 32, HULL[1]).rect(6, 0, .5, 32, HULL[0]).rect(25.5, 0, .5, 32, HULL[5])
        if not mask & S:
            front(c, mask)
        for y in (0, 15, 30):
            c.rect(6, y, 20, 2, STEEL[3]).rect(6, y, 20, .5, STEEL[6]).rect(6, y + 1.5, 20, .5, STEEL[1])
            screws(c, STEEL, (6.5, y + .5), (24.5, y + .5))
    else:
        c.over(wall_top(mask | N | S))
        c.rect(0, 0, 32, .5, HULL[0]).rect(0, .5, 32, 2.5, HULL[5]).rect(0, .5, 32, .5, HULL[6]).rect(0, 3, 32, .5, HULL[1])
        c.rect(0, 6, 32, 1, HULL[4]).rect(0, 6, 32, .5, HULL[5]).rect(0, 7, 32, 21, HULL[1])
        screws(c, HULL, (3, 4.2), (12, 4.2), (19, 4.2), (28, 4.2))
        for x in (0, 15, 30):
            c.rect(x, 7, 2, 21, STEEL[3]).rect(x, 7, .5, 21, STEEL[6]).rect(x + 1.5, 7, .5, 21, STEEL[1])
            screws(c, STEEL, (x + .5, 8), (x + .5, 25.5))
        c.rect(0, 27, 32, 1, STEEL[5]).rect(0, 27, 32, .5, STEEL[6]).rect(0, 28, 32, 2, STEEL[3]).rect(0, 30, 32, 1.5, STEEL[1])
        c.rect(0, 29.5, 32, .5, STEEL[2]).rect(0, 31.5, 32, .5, HULL[0])
    return c


def window(mask):
    c = _frame(mask)
    up = upright(mask)
    for x0, y0, x1, y1 in panes(up):
        c.rect(x0, y0, x1 - x0, y1 - y0, GLASS[2])
        if up:
            c.rect(x0 + 9, y0, x1 - x0 - 9, y1 - y0, GLASS[1])
        else:
            c.rect(x0, y0 + 10, x1 - x0, y1 - y0 - 10, GLASS[1])
        c.rect(x0, y0, x1 - x0, .5, INK).rect(x0, y0, .5, y1 - y0, INK)
        c.rect(x0 + .5, y0 + .5, x1 - x0 - .5, .5, GLASS[0]).rect(x0 + .5, y0 + .5, .5, y1 - y0 - .5, GLASS[0])
        c.rect(x0 + .5, y1 - .5, x1 - x0 - .5, .5, GLASS[3])
    return c


def window_broken(mask):
    c = _frame(mask)
    up = upright(mask)
    for x0, y0, x1, y1 in panes(up):
        c.rect(x0, y0, x1 - x0, y1 - y0, GUN[1])
        c.rect(x0, y0, x1 - x0, 1, GUN[0])
        for x, y in ((3, 2), (7, 3), (5, 4.5), (9.5, 1.5)):
            c.flat(poly((x0 + x, y1 - y + .8), (x0 + x + .8, y1 - y - .8), (x0 + x + 1.4, y1 - y + .6)), GLASS[4])
            c.pin(GLASS[6], (x0 + x + .5, y1 - y))
    for x, y in ((4, 5), (5, 4), (25, 5), (26, 29)) if not up else ((4, 5), (27, 20)):
        c.pin(HULL[0], (x, y), (x + .5, y + .5), (x + 1, y + .5))
    return c


def window_glass(up):
    """What a window's glass adds, light: its material tints it."""
    c = Canvas()
    for x0, y0, x1, y1 in panes(up):
        for y in halves(y1 - y0):
            for x in halves(x1 - x0):
                k = x + y + (2 if up else 0)
                c.pin(WHITE[6] if 5 <= k < 7.5 or 9 <= k < 10 else WHITE[4] if 20 <= k < 21 else WHITE[3], (x0 + x, y0 + y))
        c.rect(x0, y0, x1 - x0, .5, WHITE[2]).rect(x0, y1 - .5, x1 - x0, .5, WHITE[4])
    return c


def window_broken_glass(up):
    c = Canvas()
    teeth = (4, 6, 3, 1, 2, 5, 7, 4, 1, 0, 2, 5, 6, 3, 5, 2, 1, 4)

    def tooth(i, at):
        """How far the glass still reaches, `i` along, by straight lines."""
        n, t = int(i), i % 1
        return round((teeth[(n + at) % 18] * (1 - t) + teeth[(n + at + 1) % 18] * t) * 2) / 2
    for x0, y0, x1, y1 in panes(up):
        for i in halves(x1 - x0):
            k = tooth(i, 0)
            if k:
                c.rect(x0 + i, y1 - k, .5, k, WHITE[4]).pin(WHITE[6], (x0 + i, y1 - k))
            k = tooth(i, 7) - 2
            if k > 0:
                c.rect(x0 + i, y0, .5, k, WHITE[3]).pin(WHITE[6], (x0 + i, y0 + k - .5))
        for j in halves(y1 - y0):
            k = tooth(j, 3) // 1 / 2
            if k:
                c.rect(x0, y0 + j, k, .5, WHITE[4]).rect(x1 - k, y0 + j, k, .5, WHITE[3])
                c.pin(WHITE[6], (x0 + k - .5, y0 + j))
    return c


# -- seen from a level above ------------------------------------------------

def roof_window(mask):
    """A window under a roof's rim, from above: its glass leans out, lit from
    inside."""
    c = roof(mask)

    def pane(x0, y0, x1, y1, down):
        w, h = x1 - x0, y1 - y0
        c.rect(x0, y0, w, h, STEEL[4]).rect(x0, y0, w, .5, STEEL[6]).rect(x0, y0, .5, h, STEEL[6])
        c.rect(x0, y1 - .5, w, .5, STEEL[1]).rect(x1 - .5, y0, .5, h, STEEL[1])
        for y in halves(h - 2):
            for x in halves(w - 2):
                k = (x + y) % 13
                c.pin(on(GLASS[6] if 4 <= k < 4.5 else GLASS[5] if 4 <= k < 6 or 7 <= k < 8 else GLASS[4]), (x0 + 1 + x, y0 + 1 + y))
        if down:
            mid = (x0 + x1) / 2
            c.rect(mid - 1, y0, 2, h, STEEL[4]).rect(mid - 1, y0, .5, h, STEEL[6]).rect(mid + .5, y0, .5, h, STEEL[2])
        else:
            mid = (y0 + y1) / 2
            c.rect(x0, mid - 1, w, 2, STEEL[4]).rect(x0, mid - 1, w, .5, STEEL[6]).rect(x0, mid + .5, w, .5, STEEL[2])
    if not mask & N:
        pane(1, 1, 31, 11, True)
    if not mask & S:
        pane(1, 21, 31, 31, True)
    t, b = (12 if not mask & N else 1), (20 if not mask & S else 31)
    if not mask & W:
        pane(1, t, 11, b, False)
    if not mask & E:
        pane(21, t, 31, b, False)
    return c


def _roof_hatch(mask, ramp, stripes):
    """A door or airlock in the rim, from above: its hood sticks out."""
    c = roof(mask)

    def hood(x0, y0, x1, y1):
        w, h = x1 - x0, y1 - y0
        c.rect(x0, y0, w, h, INK).rect(x0 + .5, y0 + .5, w - 1, h - 1, ramp[4])
        c.rect(x0 + .5, y0 + .5, w - 1, .5, ramp[6]).rect(x0 + .5, y0 + .5, .5, h - 1, ramp[5])
        c.rect(x0 + .5, y1 - 1, w - 1, .5, ramp[1]).rect(x1 - 1, y0 + .5, .5, h - 1, ramp[2])
        screws(c, ramp, *((x, y) for x in (x0 + 2, x1 - 3) for y in (y0 + 2, y1 - 3)))
        if w > h:
            ribs(c, x0 + 5, y0 + 2.5, 0, 6, ramp, 3, 1, h - 5)
            ribs(c, x1 - 11, y0 + 2.5, 0, 6, ramp, 3, 1, h - 5)
        else:
            ribs(c, x0 + 2.5, y0 + 5, w - 5, 6, ramp)
            ribs(c, x0 + 2.5, y1 - 11, w - 5, 6, ramp)
        if stripes:
            if w > h:
                _caution(c, x0 + 1, y0 + 6 if y0 < 9 else y0 + 2, w - 2, 3)
            else:
                _caution(c, x0 + 6 if x0 < 9 else x0 + 2, y0 + 1, 3, h - 2)
        x, y = (x0 + x1) / 2, (y0 + y1) / 2
        c.flat(circle(x, y, 1.6), INK).flat(circle(x, y, 1.1), on(ramp[6]))
    if not mask & N:
        hood(4, 0, 28, 11)
    elif not mask & S:
        hood(4, 21, 28, 32)
    elif not mask & W:
        hood(0, 4, 11, 28)
    elif not mask & E:
        hood(21, 4, 32, 28)
    return c


def roof_door(mask):
    return _roof_hatch(mask, ORANGE, False)


def roof_airlock(mask):
    return _roof_hatch(mask, RED, True)
