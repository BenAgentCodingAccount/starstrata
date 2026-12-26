"""Small parts that many things have, half a unit fine."""
from random import Random

from .canvas import on
from .palette import INK
from .shapes import circle, line


def screws(c, ramp, *points, base=4):
    """Screw heads, a unit wide, lit like all else."""
    for x, y in points:
        c.rect(x, y, 1, 1, ramp[max(0, base - 2)])
        c.pin(ramp[min(6, base + 1)], (x, y)).pin(ramp[0], (x + .5, y + .5))
    return c


def text(c, x, y, colour, *widths, step=1, seed=1):
    """Lines of print too small to read, each of its width, words apart."""
    r = Random(seed)
    for j, w in enumerate(widths):
        at = 0
        while at < w:
            word = min(r.choice((1, 1.5, 2, 2.5)), w - at)
            c.rect(x + at, y + j * step, word, .5, colour)
            at += word + .5
    return c


def ribs(c, x, y, w, n, ramp, base=3, step=1, h=None):
    """Slots across (or, with `h`, up and down), each with a lit lip."""
    for i in range(n):
        if h is None:
            c.rect(x, y + i * step, w, .5, ramp[max(0, base - 2)]).rect(x, y + i * step + .5, w, .5, ramp[base + 1])
        else:
            c.rect(x + i * step, y, .5, h, ramp[max(0, base - 2)]).rect(x + i * step + .5, y, .5, h, ramp[base + 1])
    return c


def stitches(c, colour, *points, gap=1.5):
    """A seam from point to point: short marks with gaps between."""
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        n = max(1, int(max(abs(x1 - x0), abs(y1 - y0)) / gap))
        for i in range(n + 1):
            x, y = x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n
            c.flat(circle(x, y, .36), colour, only=True)
    return c


def specks(c, shape, n, *colours, seed=1, size=.5):
    """`n` marks strewn inside `shape`, on what is drawn there."""
    r = Random(seed)
    f = [p for p in sorted(c.px) if shape(*c._inv(*c._mid(*p))) < 0]
    for _ in range(n if f else 0):
        x, y = c._inv(*c._mid(*r.choice(f)))
        c.flat(circle(x, y, size * .75), r.choice(colours), only=True)
    return c


def threads(c, x0, y0, x1, y1, r, n, colour):
    """`n` fine lines across a bar from (x0, y0) to (x1, y1): grips, threads."""
    dx, dy = x1 - x0, y1 - y0
    k = (dx * dx + dy * dy) ** .5 or 1
    for i in range(n):
        t = i / max(1, n - 1)
        x, y = x0 + dx * t, y0 + dy * t
        c.flat(line(x - dy / k * r, y + dx / k * r, x + dy / k * r, y - dx / k * r, .3), colour, only=True)
    return c


def lamp(c, x, y, ramp, r=1, lit=False):
    """A little round light in a dark ring. `lit` ones shine in the dark."""
    shine = on if lit else lambda colour: colour
    c.flat(circle(x, y, r + .3), INK).flat(circle(x, y, r - .1), shine(ramp[4]))
    return c.pin(shine(ramp[6]), (x - .5, y - .5))
