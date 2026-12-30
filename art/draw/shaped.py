"""Walls, windows and roofs that fill only part of their tile: a slant, half
of a gentler slope, a rounded corner, a hollow one, a notch.

One drawing does for every shape. Each dot of a column knows how far it is
from the foot of the wall below it: the lowest are its front, the rest its
top. A top that ends in a slant would end above its own tile, so a picture is
half a tile taller than one, and what is up there is laid over the wall
behind (`gpu/batch/shapes.rs`).

`src/game/world/tile_shape.rs` has the same shapes, for all else: change them
together.
"""
from math import hypot

from kit import *

from random import Random

from .ground import E, FACE, HULL, N, S, W, stone, wall, roof

SIZE = 32
ABOVE = 16  # How much of the tile behind is in the picture.
D = 2  # Dots to a unit.

# What of the tile is solid, by the middle of a dot in units, y down, before
# it is turned: always the lower left corner.
FORMS = {
    "slant": lambda x, y: y > x,
    "low": lambda x, y: y > 32 - x / 2,
    "high": lambda x, y: y > 16 - x / 2,
    "round": lambda x, y: hypot(x, 32 - y) < 32,
    "hollow": lambda x, y: hypot(32 - x, y) > 32,
    "notch": lambda x, y: x < 16 or y > 16,
}


def shapes():
    """Every shape: its name and whether it is solid at a point, in the order
    of `TileShape::ALL`."""
    for form, solid in FORMS.items():
        for flipped in (False, True) if form in ("low", "high") else (False,):
            for turn in range(4):
                def at(x, y, solid=solid, flipped=flipped, turn=turn):
                    for _ in range(turn):
                        x, y = y, 32 - x
                    return solid(32 - x if flipped else x, y)
                yield f"{form}_{turn}{'f' if flipped else ''}", at


def ends(solid):
    """The sets of sides N and S it may run on to: those it is solid along."""
    dots = [(i + .5) / D for i in range(SIZE * D)]
    north = any(solid(x, .01) for x in dots[2:-2])
    south = any(solid(x, 31.99) for x in dots[2:-2])
    return [m for m in (0, N, S, N | S) if (north or not m & N) and (south or not m & S)]


class Body:
    """Which dots of a picture are top and which are front."""

    def __init__(self, solid, mask, face=FACE):
        n = SIZE * D
        self.n = n
        inside = [[solid((x + .5) / D, (y + .5) / D) for x in range(n)] for y in range(n)]

        def at(x, y):
            """Solid here, the wall it runs on to counted."""
            x = max(0, min(n - 1, x))
            if y < 0:
                return bool(mask & N) and inside[0][x]
            if y >= n:
                return bool(mask & S) and inside[n - 1][x]
            return inside[y][x]
        self.at = at
        # By dot: how far above its foot, and how high the front is there.
        self.front = {}
        self.top = set()
        tall = int(face * D)
        for x in range(n):
            for y in range(n - 1, -1, -1):
                if not at(x, y) or at(x, y + 1):
                    continue
                deep = 0
                while deep < 3 * n and at(x, y - deep):
                    deep += 1
                # A thin end keeps some of its top in sight.
                h = min(tall, round(deep * .6)) if tall else 0
                for up in range(h):
                    self.front[x, y - up] = (up, h)
        for y in range(-ABOVE * D, n):
            for x in range(n):
                if at(x, y) and (x, y) not in self.front and y >= 0:
                    self.top.add((x, y))
        self.front = {p: v for p, v in self.front.items() if p[1] >= -ABOVE * D}
        # Where its top ends, seen from each dot of it: how far, and which way.
        self.rim = {}
        reach = 14

        def is_top(x, y):
            return at(x, y) and (x, y) not in self.front
        for x, y in self.top:
            best = None
            for dy in range(-reach, reach + 1):
                for dx in range(-reach, reach + 1):
                    d = dx * dx + dy * dy
                    if (best is None or d < best[0]) and not is_top(x + dx, y + dy):
                        best = d, dx, dy
            if best:
                d = hypot(best[1], best[2])
                self.rim[x, y] = ((d - .5) / D, best[1] / d, best[2] / d, (x + best[1], y + best[2]) in self.front)

    def lean(self, x, y):
        """Which way the front looks at dot (x, y): below 0 to the west."""
        foot = {}
        for i in (-3, 3):
            for (px, py), (up, _) in ((p, v) for p, v in self.front.items() if p[0] == x + i and v[0] == 0):
                if (px, abs(py - y)) not in foot and (i not in foot or abs(py - y) < abs(foot[i] - y)):
                    foot[i] = py
        return foot[-3] - foot[3] if len(foot) == 2 else 0


def _top(c, body, ramp=HULL, base=3):
    """The cap: a rim where it ends, a plate let in."""
    n = SIZE * D
    plate = set()
    for (x, y) in body.top:
        d, dx, dy, over_front = body.rim.get((x, y), (99, 0, 0, False))
        light = -(dx * -.46 + dy * -.62) * -1
        step = base
        if over_front and d < 2.5:
            step = base + 2 if 1.5 <= d < 2 else base + 1 if d < 2 else base - 1
        elif d < 3.5:
            bright = light > .3
            level = light > -.12
            if d < .5:
                step = 0
            elif d < 1:
                step = base + 3 if bright else base + 2 if level else base - 1
            elif d < 3:
                step = base + 2 if level else base + 1
            else:
                step = base - 2
        c.px[x, y + ABOVE * D] = ramp[step]
        joined = min(x, n - 1 - x, y, n - 1 - y) / D
        if d >= 5 and joined >= 1.5:
            plate.add((x, y))
    for x, y in plate:
        if (x - 1, y) not in plate or (x, y - 1) not in plate:
            c.px[x, y + ABOVE * D] = ramp[base - 1]
        elif (x + 1, y) not in plate or (x, y + 1) not in plate:
            c.px[x, y + ABOVE * D] = ramp[base + 1]
    for x, y in _corners(plate):
        for i, j, step in ((0, 0, 5), (1, 0, 2), (0, 1, 2), (1, 1, 0)):
            c.px[x + i, y + j + ABOVE * D] = ramp[step]


def _corners(plate):
    """Where the screws of a plate go: near each of its corners."""
    room = {(x, y) for x, y in plate
            if all((x + i, y + j) in plate for i in range(-3, 5) for j in range(-3, 5) if abs(i) + abs(j) < 7)}
    found = []
    for kx, ky in ((-1, -1), (1, -1), (-1, 1), (1, 1)):
        if room:
            p = max(room, key=lambda p: (p[0] * kx + p[1] * ky, p))
            if all(hypot(p[0] - q[0], p[1] - q[1]) > 9 for q in found):
                found.append(p)
    return found


def _front(c, body, skin):
    """The front, `skin` (a straight wall's picture) wrapped round it: darker
    where it looks away from the light."""
    leans = {}
    steps = {colour: (ramp, i) for ramp in (HULL, STEEL, GLASS, GUN) for i, colour in enumerate(ramp)}
    for (x, y), (up, h) in body.front.items():
        foot = y + up
        if (x, foot) not in leans:
            leans[x, foot] = body.lean(x, foot)
        lean = leans[x, foot]
        row = FACE * D - 1 - int(up * FACE * D / h)
        colour = skin[x % (SIZE * D), (32 - FACE) * D + row]
        if colour in steps and 0 < row < FACE * D - 1 and abs(lean) >= 2:
            ramp, i = steps[colour]
            colour = ramp[max(0, min(6, i + (1 if lean < 0 else -1)))]
        side = (x - 1, y), (x + 1, y)
        if any(0 <= p[0] < SIZE * D and p not in body.front and not body.at(*p) for p in side):
            colour = HULL[0]
        c.px[x, y + ABOVE * D] = colour


def _picture():
    return Canvas(SIZE, SIZE + ABOVE)


def shaped_wall(solid, mask):
    c = _picture()
    body = Body(solid, mask)
    _top(c, body)
    _front(c, body, wall(E | W).px)
    return c


def _glazed(body):
    """The dots of a window that are glass: `top` and `front`, each with how
    far it is from the frame round it."""
    # On top it runs on into the next tile's.
    top = {p for p in body.top if body.rim.get(p, (99,))[0] >= 4}
    front = {}
    for (x, y), (up, h) in body.front.items():
        row = (FACE - (up + .5) / h * FACE)
        if 2.5 <= row < 9.5 and 1 <= (x / D) % 16 < 15 and 1 <= x / D < 31:
            front[x, y] = row
    return top, front


def _edge(p, inside):
    """Whether dot `p` has an end of what is `inside` over or left of it, and
    under or right of it. The end of the tile is none."""
    x, y = p
    n = SIZE * D
    inside = inside | {q for q in ((x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)) if not (0 <= q[0] < n and -ABOVE * D <= q[1] < n)}
    return ((x, y - 1) not in inside or (x - 1, y) not in inside), ((x, y + 1) not in inside or (x + 1, y) not in inside)


def _frame(solid, mask, fill):
    c = _picture()
    body = Body(solid, mask)
    _top(c, body)
    _front(c, body, wall(E | W).px)
    top, front = _glazed(body)
    for part in (top, set(front)):
        # A steel frame round each pane.
        for x, y in list(part):
            for i, j in ((-1, 0), (0, -1), (1, 0), (0, 1), (-2, 0), (0, -2), (2, 0), (0, 2)):
                p = x + i, y + j
                if p not in part and (p in body.top or p in body.front):
                    c.px[p[0], p[1] + ABOVE * D] = STEEL[5 if i + j < 0 else 2 if part is top else 3]
        for p in part:
            c.px[p[0], p[1] + ABOVE * D] = fill(p, *_edge(p, part))
    return c


def shaped_window(solid, mask):
    return _frame(solid, mask, lambda p, lit, dark: GLASS[0] if lit else GLASS[3] if dark else GLASS[2])


def shaped_window_broken(solid, mask):
    return _frame(solid, mask, lambda p, lit, dark: GUN[0] if lit else GUN[1])


def shaped_glass(solid, mask):
    c = _picture()
    top, front = _glazed(Body(solid, mask))
    for part in (top, set(front)):
        for x, y in part:
            k = (x + y) / D % 24
            shine = WHITE[6] if 5 <= k < 7.5 or 9 <= k < 10 else WHITE[4] if 20 <= k < 21 else WHITE[3]
            c.px[x, y + ABOVE * D] = shine
    return c


def shaped_broken_glass(solid, mask):
    """What is left in the frame: teeth along its edge."""
    c = _picture()
    teeth = (4, 6, 3, 1, 2, 5, 7, 4, 1, 0, 2, 5, 6, 3, 5, 2, 1, 4)
    for part in _glazed(Body(solid, mask)):
        for x, y in part:
            near = min((abs(i) + abs(j), i, j) for i in range(-9, 10) for j in range(-9, 10)
                       if (x + i, y + j) not in part) if any(
                (x + i, y + j) not in part for i in range(-9, 10) for j in range(-9, 10)) else (99, 0, 0)
            tooth = teeth[((x if near[2] else y) // 3) % 18]
            if near[0] <= tooth:
                c.px[x, y + ABOVE * D] = WHITE[6] if near[0] == tooth else WHITE[4]
    return c


def _roof(solid, glass):
    c = _picture()
    body = Body(solid, 15, 0)
    plates = roof(15).px
    for p in body.top:
        d, dx, dy, _ = body.rim.get(p, (99, 0, 0, False))
        light = dx * -.46 + dy * -.62
        colour = plates[p]
        if d < .5:
            colour = HULL[0]
        elif d < 4.5:
            lit = light > -.12
            colour = HULL[1] if d >= 4 else HULL[(6 if lit else 3) if d < 1.5 else (5 if lit else 4)]
        elif glass and 5 <= d < 11:
            k = (p[0] + p[1]) / D % 13
            colour = on(GLASS[6] if 4 <= k < 4.5 else GLASS[5] if 4 <= k < 6 or 7 <= k < 8 else GLASS[4])
        elif glass and d < 11.5:
            colour = STEEL[2]
        elif glass and d < 5:
            colour = STEEL[5]
        c.px[p[0], p[1] + ABOVE * D] = colour
    return c


def shaped_roof(solid):
    return _roof(solid, False)


def shaped_roof_window(solid):
    return _roof(solid, True)


def shaped_rock(solid, mask):
    """An asteroid's edge: as broken as that of its whole tiles."""
    c = _picture()
    body = Body(solid, mask, 7)
    skin = stone().px
    r = Random(mask + 5)
    jag = [r.choice((0, 0, .5, 1, 1, 1.5, 2)) for _ in range(256)]
    for x, y in body.top:
        d, dx, dy, over_front = body.rim.get((x, y), (99, 0, 0, False))
        lit = dx * .46 + dy * .62 < 0
        h = jag[(x // 3 + y // 5) % 256]
        colour = skin[x, y]
        if over_front and d < 1:
            colour = ROCK[5 if d < .5 else 4]
        elif not over_front and d < .5:
            colour = ROCK[0]
        elif not over_front and d < 1.5 + h:
            colour = ROCK[4 if lit else 1]
        elif not over_front and d < 2 + h:
            colour = ROCK[5 if lit and x % 7 else 3]
        c.px[x, y + ABOVE * D] = colour
    for (x, y), (up, h) in body.front.items():
        k = jag[200 + x // 5 % 40]
        crack = x % 5 == 0 and 2 + k < up < 5 + 2 * k
        c.px[x, y + ABOVE * D] = ROCK[0 if up < 1 else (2 if x // 5 % 2 else 0) if crack else 1]
    return c


FACED = {"wall": shaped_wall, "window": shaped_window, "window_broken": shaped_window_broken,
         "glass": shaped_glass, "broken_glass": shaped_broken_glass}
ROOFS = {"roof": shaped_roof, "roof_window": shaped_roof_window}
