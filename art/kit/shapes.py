"""Shapes as signed distances (below 0 inside), in pixels, y down.

Being formulas, not pixels, a thing drawn with them can be turned and
scaled and is still drawn crisp, so an item's icon and the same item in
somebody's hand are one drawing.
"""
from math import cos, hypot, pi, sin


def circle(x, y, r):
    return lambda px, py: hypot(px - x, py - y) - r


def ellipse(x, y, rx, ry):
    m = min(rx, ry)

    def d(px, py):
        a, b = (px - x) / rx, (py - y) / ry
        k = hypot(a, b)
        g = hypot(a / rx, b / ry)
        return (k - 1) * m if g < 1e-9 else k * (k - 1) / g
    return d


def box(x0, y0, x1, y1, r=0.0):
    """The box from (x0, y0) to (x1, y1), edges between pixels."""
    cx, cy, hw, hh = (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2 - r, (y1 - y0) / 2 - r

    def d(px, py):
        qx, qy = abs(px - cx) - hw, abs(py - cy) - hh
        return hypot(max(qx, 0), max(qy, 0)) + min(max(qx, qy), 0) - r
    return d


def line(x0, y0, x1, y1, r, r1=None):
    """A round-ended bar, `r` thick (radius) at its start and `r1` at its end."""
    r1 = r if r1 is None else r1
    dx, dy = x1 - x0, y1 - y0
    n = dx * dx + dy * dy or 1e-9

    def d(px, py):
        t = max(0, min(1, ((px - x0) * dx + (py - y0) * dy) / n))
        return hypot(px - x0 - t * dx, py - y0 - t * dy) - (r + (r1 - r) * t)
    return d


def path(points, r):
    return union(*[line(*a, *b, r) for a, b in zip(points, points[1:])])


def poly(*points):
    def d(px, py):
        best, inside = 1e9, False
        j = len(points) - 1
        for i, (xi, yi) in enumerate(points):
            xj, yj = points[j]
            ex, ey, wx, wy = xj - xi, yj - yi, px - xi, py - yi
            t = max(0, min(1, (wx * ex + wy * ey) / (ex * ex + ey * ey or 1e-9)))
            best = min(best, hypot(wx - ex * t, wy - ey * t))
            if (yi > py) != (yj > py) and px < (xj - xi) * (py - yi) / (yj - yi) + xi:
                inside = not inside
            j = i
        return -best if inside else best
    return d


def ring(x, y, r, w):
    return lambda px, py: abs(hypot(px - x, py - y) - r) - w / 2


def arc(x, y, r, w, a0, a1, n=14):
    """Part of a ring from angle `a0` to `a1` in degrees, clockwise from east."""
    pts = [(x + r * cos(a), y + r * sin(a))
           for a in ((a0 + (a1 - a0) * i / n) * pi / 180 for i in range(n + 1))]
    return path(pts, w / 2)


def curve(p0, p1, p2, r, r1=None, n=10):
    """A bar bent through a quadratic curve, tapering from `r` to `r1`."""
    r1 = r if r1 is None else r1
    at = lambda t: tuple((1 - t) ** 2 * a + 2 * t * (1 - t) * b + t * t * c
                         for a, b, c in zip(p0, p1, p2))
    out = []
    for i in range(n):
        t, u = i / n, (i + 1) / n
        out.append(line(*at(t), *at(u), r + (r1 - r) * t, r + (r1 - r) * u))
    return union(*out)


def union(*s):
    return lambda x, y: min(f(x, y) for f in s)


def cut(a, *s):
    """`a` without the rest."""
    return lambda x, y: max(a(x, y), *[-f(x, y) for f in s])


def both(*s):
    return lambda x, y: max(f(x, y) for f in s)


def grow(s, by):
    return lambda x, y: s(x, y) - by


def turned(s, x, y, degrees):
    """`s` turned clockwise about (x, y)."""
    c, n = cos(degrees * pi / 180), sin(degrees * pi / 180)
    return lambda px, py: s(x + (px - x) * c + (py - y) * n, y - (px - x) * n + (py - y) * c)


def mirrored(s, x=16):
    """`s` seen in a mirror standing at `x`."""
    return lambda px, py: s(2 * x - px, py)
