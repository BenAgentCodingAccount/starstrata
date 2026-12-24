"""Doors, airlocks and windows. Each runs with its wall: seen from the
front in a wall going east and west, from on top in one going north and
south."""
from kit import *

from .ground import E, HULL, N, S, W, floor, front, rim, roof, wall_top


def upright(mask):
    """Whether its wall runs north and south."""
    return bool(mask & (N | S)) and mask & (E | W) != (E | W)


def _caution(c, x, y, w, h):
    for i in range(w):
        for j in range(h):
            c.dot(YELLOW[3] if (x + i + y + j) // 3 % 2 else GUN[1], (x + i, y + j))


def _threshold(c):
    """The sill underfoot in a doorway."""
    c.over(floor())
    c.rect(0, 0, 32, 32, GUN[3])
    for i in range(0, 32, 4):
        c.rect(0, i, 32, 1, GUN[4]).rect(0, i + 1, 32, 1, GUN[2])


def _leaf(c, x0, x1, ramp, air, hinge):
    """One leaf of a door, from the front."""
    c.bar(x0, 13, x1, 31, ramp, 3)
    c.rect(x0, 30, x1 - x0, 1, ramp[1])
    w = x1 - x0
    if w > 8:
        c.rect(x0 + 2, 15, w - 4, 6, ramp[0]).rect(x0 + 3, 16, w - 6, 4, GLASS[3])
        c.rect(x0 + 3, 16, w - 6, 1, GLASS[5]).dot(GLASS[5], (x0 + 3, 17))
        c.rect(x0 + 2, 23, w - 4, 1, ramp[1]).rect(x0 + 2, 24, w - 4, 1, ramp[4])
        if air:
            _caution(c, x0 + 1, 26, w - 2, 3)
        else:
            c.rect(x0 + 2, 27, w - 4, 1, ramp[2])


def _door(mask, ramp, open_, air):
    c = Canvas()
    lamp = GREEN if open_ else (RED if air else YELLOW)
    if upright(mask):
        _threshold(c)
        for x in (0, 1, 2, 29, 30, 31):
            c.rect(x, 0, 1, 32, GUN[1])
        spans = ((0, 6), (26, 32)) if open_ else ((0, 16), (16, 32))
        for i, (a, b) in enumerate(spans):
            c.rect(8, a, 16, b - a, ramp[3])
            c.rect(8, a, 1, b - a, INK).rect(23, a, 1, b - a, INK)
            c.rect(9, a, 2, b - a, ramp[5]).rect(21, a, 2, b - a, ramp[2])
            c.rect(12, a, 8, b - a, ramp[4]).rect(19, a, 1, b - a, ramp[2])
            edge = b - 1 if i == 0 else a
            c.rect(8, edge, 16, 1, ramp[0])
            if not open_:
                c.rect(13, a + 5, 6, 6, ramp[1]).rect(14, a + 6, 4, 4, on(lamp[4]) if i == 0 else ramp[2])
                if air:
                    _caution(c, 12, a + 1 if i else b - 4, 8, 3)
            elif i == 0:
                c.rect(14, 1, 4, 3, on(lamp[4]))
        for y in (0, 31):
            c.rect(0, y, 32, 1, HULL[0])
        return c
    # The wall's cap goes on over it, then the leaves, below.
    c.over(wall_top(mask | N | S))
    c.rect(0, 0, 32, 1, HULL[0]).rect(0, 1, 32, 2, HULL[5]).rect(0, 3, 32, 1, HULL[2])
    c.rect(0, 9, 32, 2, HULL[4]).rect(0, 8, 32, 1, HULL[2]).rect(0, 11, 32, 1, INK)
    c.rect(11, 5, 10, 3, ramp[2]).rect(11, 5, 10, 1, ramp[4])
    c.rect(15, 6, 2, 1, on(lamp[4]))
    for x in (0, 29):
        c.bar(x, 12, x + 3, 32, HULL, 3)
    c.rect(0, 31, 32, 1, HULL[0])
    if open_:
        f = Canvas()
        _threshold(f)
        for (x, y), v in f.px.items():
            if 3 <= x < 29 and y >= 12:
                c.dot(v, (x, y))
        c.rect(3, 12, 26, 3, GUN[1])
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
        c.rect(6, 0, 20, 32, HULL[1]).rect(6, 0, 1, 32, HULL[2]).rect(25, 0, 1, 32, HULL[5])
        if not mask & S:
            front(c, mask)
        for y in (0, 15, 30):
            c.rect(6, y, 20, 2, STEEL[3]).rect(6, y, 20, 1, STEEL[5])
    else:
        c.over(wall_top(mask | N | S))
        c.rect(0, 0, 32, 1, HULL[0]).rect(0, 1, 32, 2, HULL[5]).rect(0, 3, 32, 1, HULL[2])
        c.rect(0, 6, 32, 1, HULL[4]).rect(0, 7, 32, 21, HULL[1])
        for x in (0, 15, 30):
            c.rect(x, 7, 2, 21, STEEL[3]).rect(x, 7, 1, 21, STEEL[5])
        c.rect(0, 27, 32, 1, STEEL[5]).rect(0, 28, 32, 2, STEEL[3]).rect(0, 30, 32, 1, STEEL[1])
        c.rect(0, 31, 32, 1, HULL[0])
    return c


def window(mask):
    c = _frame(mask)
    up = upright(mask)
    for x0, y0, x1, y1 in panes(up):
        c.rect(x0, y0, x1 - x0, y1 - y0, GLASS[2])
        for y in range(y0, y1):
            for x in range(x0, x1):
                if not up and y > y0 + 9 or up and x > x0 + 8:
                    c.dot(GLASS[1], (x, y))
        c.rect(x0, y0, x1 - x0, 1, GLASS[0]).rect(x0, y0, 1, y1 - y0, GLASS[0])
    return c


def window_broken(mask):
    c = _frame(mask)
    up = upright(mask)
    for x0, y0, x1, y1 in panes(up):
        c.rect(x0, y0, x1 - x0, y1 - y0, GUN[1])
        c.rect(x0, y0, x1 - x0, 1, GUN[0])
        c.dot(GLASS[4], (x0 + 3, y1 - 2), (x0 + 7, y1 - 3), (x0 + 5, y1 - 4))
    c.dot(HULL[0], (4, 5), (5, 4), (25, 5), (26, 29)) if not up else c.dot(HULL[0], (4, 5), (27, 20))
    return c


def window_glass(up):
    """What a window's glass adds, light: its material tints it."""
    c = Canvas()
    for x0, y0, x1, y1 in panes(up):
        w, h = x1 - x0, y1 - y0
        for y in range(h):
            for x in range(w):
                k = x + y if not up else x + y + 2
                c.dot(WHITE[6] if k in (5, 6, 7, 9) else WHITE[3], (x0 + x, y0 + y))
        c.rect(x0, y0, w, 1, WHITE[2])
    return c


def window_broken_glass(up):
    c = Canvas()
    for x0, y0, x1, y1 in panes(up):
        w, h = x1 - x0, y1 - y0
        teeth = (4, 6, 3, 1, 2, 5, 7, 4, 1, 0, 2, 5, 6, 3, 5, 2, 1, 4)
        for i in range(w):
            k = teeth[i % 18]
            c.rect(x0 + i, y1 - k, 1, k, WHITE[4]).dot(WHITE[6], (x0 + i, y1 - k)) if k else None
            k = teeth[(i + 7) % 18] - 2
            if k > 0:
                c.rect(x0 + i, y0, 1, k, WHITE[3])
        for j in range(h):
            k = teeth[(j + 3) % 18] // 2
            if k:
                c.rect(x0, y0 + j, k, 1, WHITE[4])
                c.rect(x1 - k, y0 + j, k, 1, WHITE[3])
    return c


# -- seen from a level above ------------------------------------------------

def roof_window(mask):
    """A window under a roof's rim, from above: its glass leans out, lit from
    inside."""
    c = roof(mask)
    def pane(x0, y0, x1, y1, down):
        c.rect(x0, y0, x1 - x0, y1 - y0, STEEL[5])
        c.rect(x0, y1 - 1, x1 - x0, 1, STEEL[2]).rect(x1 - 1, y0, 1, y1 - y0, STEEL[2])
        for y in range(y0 + 1, y1 - 1):
            for x in range(x0 + 1, x1 - 1):
                k = (x - x0 + y - y0) % 13
                c.dot(on(GLASS[5] if k in (4, 5, 7) else GLASS[4]), (x, y))
        if down:
            mid = (x0 + x1) // 2
            c.rect(mid - 1, y0, 2, y1 - y0, STEEL[4])
        else:
            mid = (y0 + y1) // 2
            c.rect(x0, mid - 1, x1 - x0, 2, STEEL[4])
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
        c.bar(x0, y0, x1, y1, ramp, 4)
        c.rect(x0, y0, x1 - x0, 1, INK).rect(x0, y1 - 1, x1 - x0, 1, INK)
        c.rect(x0, y0, 1, y1 - y0, INK).rect(x1 - 1, y0, 1, y1 - y0, INK)
        if stripes:
            if x1 - x0 > y1 - y0:
                _caution(c, x0 + 1, y0 + 6 if y0 < 9 else y0 + 2, x1 - x0 - 2, 3)
            else:
                _caution(c, x0 + 6 if x0 < 9 else x0 + 2, y0 + 1, 3, y1 - y0 - 2)
        c.rect((x0 + x1) // 2 - 1, (y0 + y1) // 2 - 1, 2, 2, on(ramp[6]))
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
