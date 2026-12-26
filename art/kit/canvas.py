"""A picture being drawn: parts laid over one another, all lit alike."""
from math import cos, hypot, pi, sin, sqrt

from PIL import Image

from .palette import INK, RAMPS
from .shapes import box

# The one light: from the upper left, and from above.
LIGHT = (-0.46, -0.62, 0.635)

_RAMP_OF = {c: (r, i) for r in RAMPS.values() for i, c in enumerate(r)}


def on(colour):
    """`colour` given off as light: it goes in the picture's glow mask too."""
    return (*colour[:3], 1)


def halves(n):
    """0, 0.5, 1, … up to `n`: where the dots of a `fine` canvas are."""
    return [i / 2 for i in range(int(n * 2))]


class fine:
    """`with fine(2):` canvases made inside have 2 dots to a unit each way, so
    shapes come out twice as finely drawn by the same code."""
    now = 1

    def __init__(self, dots):
        self.dots = dots

    def __enter__(self):
        self.was, fine.now = fine.now, self.dots

    def __exit__(self, *_):
        fine.now = self.was


class Canvas:
    """`w` by `h` units, 32 to a tile. Shapes, and the points and sizes given
    to the methods, are in units. `px` holds dots: `fine` to a unit each way."""

    def __init__(self, w=32, h=32):
        self.fine = fine.now
        self.w, self.h = w * self.fine, h * self.fine
        self.px = {}
        self._to = (1.0, 0.0, 0.0, 0.0)

    # -- placing ---------------------------------------------------------
    def view(self, x=0.0, y=0.0, scale=1.0, turn=0.0, about=(16, 16)):
        """Draw from now on `scale`d and `turn`ed about `about`, which goes to
        `about + (x, y)`."""
        c, s = cos(turn * pi / 180), sin(turn * pi / 180)
        ax, ay = about

        def inv(px, py):
            dx, dy = (px - ax - x) / scale, (py - ay - y) / scale
            return ax + dx * c + dy * s, ay - dx * s + dy * c
        self._inv, self._scale = inv, scale
        self._fwd = lambda px, py: (ax + x + ((px - ax) * c - (py - ay) * s) * scale,
                                    ay + y + ((px - ax) * s + (py - ay) * c) * scale)
        self._plain = scale == 1 and not turn and not x and not y
        return self

    _plain = True

    _inv = staticmethod(lambda x, y: (x, y))
    _scale = 1.0

    def _field(self, shape):
        inv, k = self._inv, self._scale
        return lambda x, y: shape(*inv(x, y)) * k

    def _mid(self, x, y):
        """The middle of the dot `(x, y)`, in units."""
        return (x + 0.5) / self.fine, (y + 0.5) / self.fine

    # -- drawing ---------------------------------------------------------
    def add(self, shape, ramp, base=3, round=1.6, sep=True, lo=1, hi=6, only=None,
            light=1.0):
        """Fill `shape` in `ramp`, its edges rounded over `round` pixels.

        `base` is the step of its flat face. With `sep` a line in its own
        darkest colour parts it from what it lies on. `only` keeps it inside
        what is already drawn. `light` scales how strongly it is shaded.
        """
        f = self._field(shape)
        r = max(round * self._scale, 0.01)
        new = {}
        edge = set()
        for y in range(self.h):
            for x in range(self.w):
                cx, cy = self._mid(x, y)
                d = f(cx, cy)
                if d >= 0:
                    if sep and d < 1 / self.fine and (x, y) in self.px:
                        edge.add((x, y))
                    continue
                if only and (x, y) not in self.px:
                    continue
                step = base
                t = -d / r
                if t < 1 and round:
                    gx = f(cx + 0.35, cy) - f(cx - 0.35, cy)
                    gy = f(cx, cy + 0.35) - f(cx, cy - 0.35)
                    g = hypot(gx, gy) or 1
                    tilt = 1 - t
                    v = (gx / g * LIGHT[0] + gy / g * LIGHT[1]) * tilt \
                        + LIGHT[2] * sqrt(max(0, 1 - tilt * tilt))
                    v = (v - LIGHT[2]) * light
                    step += v * 6.0 if v > 0 else v * 2.3
                step = int(max(lo, min(hi, step)) + 0.5)
                new[x, y] = ramp[step]
        for p in edge:
            self.px[p] = ramp[0]
        self.px.update(new)
        return self

    def flat(self, shape, colour, only=False):
        """Fill `shape` in one colour, unlit."""
        f = self._field(shape)
        for y in range(self.h):
            for x in range(self.w):
                if f(*self._mid(x, y)) < 0 and not (only and (x, y) not in self.px):
                    self.px[x, y] = colour
        return self

    def dot(self, colour, *points):
        """Single squares of a unit. In a [`view`] they only mark what is drawn
        there."""
        k = self.fine
        if self._plain:
            for x, y in points:
                self._square(colour, int(x * k), int(y * k), k)
            return self
        size = max(1, round(k * self._scale))
        for x, y in points:
            x, y = self._fwd(x + 0.5, y + 0.5)
            corner = (size - 1) / 2
            self._square(colour, int(x * k - corner), int(y * k - corner), size, only=True)
        return self

    def _square(self, colour, x, y, size, only=False):
        """`size` by `size` dots in one colour, from the dot `(x, y)`."""
        for p in ((i, j) for j in range(y, y + size) for i in range(x, x + size)):
            if 0 <= p[0] < self.w and 0 <= p[1] < self.h and not (only and p not in self.px):
                self.px[p] = colour

    def rect(self, x, y, w, h, colour):
        """A flat block. A dot is half a unit where the canvas is `fine`."""
        if not self._plain:
            return self.flat(box(x, y, x + w, y + h), colour, only=True)
        k = self.fine
        for j in range(max(0, round(y * k)), min(self.h, round((y + h) * k))):
            for i in range(max(0, round(x * k)), min(self.w, round((x + w) * k))):
                self.px[i, j] = colour
        return self

    def pin(self, colour, *points):
        """Marks of half a unit: the finest there is."""
        for x, y in points:
            self.rect(x, y, .5, .5, colour)
        return self

    def rows(self, x, y, rows, key, size=1):
        """Squares of `size` units drawn as text: each letter a colour of `key`,
        `.` none."""
        for j, row in enumerate(rows):
            for i, ch in enumerate(row):
                if ch not in ". ":
                    self.rect(x + i * size, y + j * size, size, size, key[ch])
        return self

    def bar(self, x0, y0, x1, y1, ramp, base=3, light=1, dark=1):
        """A flat plate from pixel (x0, y0) up to (x1, y1), with a lit upper
        left edge and a shaded lower right one."""
        self.rect(x0, y0, x1 - x0, y1 - y0, ramp[base])
        self.rect(x0, y0, x1 - x0, 1, ramp[min(6, base + light)])
        self.rect(x0, y0, 1, y1 - y0, ramp[min(6, base + light)])
        self.rect(x0, y1 - 1, x1 - x0, 1, ramp[max(0, base - dark)])
        self.rect(x1 - 1, y0, 1, y1 - y0, ramp[max(0, base - dark)])
        return self

    def erase(self, shape):
        f = self._field(shape)
        for p in [p for p in self.px if f(*self._mid(*p)) < 0]:
            del self.px[p]
        return self

    def shift(self, shape, by, only_ramp=None):
        """Make what is drawn inside `shape` `by` steps lighter or darker."""
        f = self._field(shape)
        for (x, y), c in list(self.px.items()):
            if c in _RAMP_OF and f(*self._mid(x, y)) < 0:
                ramp, i = _RAMP_OF[c]
                if only_ramp is None or ramp is only_ramp:
                    self.px[x, y] = ramp[max(0, min(6, i + by))]
        return self

    def outline(self):
        """The line round the whole thing: its own darkest colour on the lit
        side, near black on the side in shadow."""
        out = {}
        for (x, y), c in self.px.items():
            for dx, dy in ((0, -1), (-1, 0), (1, 0), (0, 1)):
                p = (x + dx, y + dy)
                if p in self.px or not (0 <= p[0] < self.w and 0 <= p[1] < self.h):
                    continue
                own = _RAMP_OF[c][0][0] if c in _RAMP_OF else INK
                lit = dx < 0 or dy < 0
                if p not in out or not lit:
                    out[p] = own if lit else INK
        for p, c in out.items():
            self.px[p] = c
        return self

    # -- putting together ------------------------------------------------
    def over(self, other, dx=0, dy=0):
        """Lay `other`, as finely drawn, on top. In a [`view`] it only marks what
        is drawn there."""
        for (x, y), c in other.px.items():
            x, y = x + dx * self.fine, y + dy * self.fine
            if not self._plain:
                x, y = (int(v * self.fine) for v in self._fwd(*self._mid(x, y)))
            self._square(c, x, y, 1, only=not self._plain)
        return self

    def under(self, other):
        """Slide `other` underneath."""
        for p, c in other.px.items():
            self.px.setdefault(p, c)
        return self

    def copy(self):
        c = self._blank()
        c.px = dict(self.px)
        return c

    def _blank(self):
        with fine(self.fine):
            return Canvas(self.w // self.fine, self.h // self.fine)

    def flipped(self):
        c = self._blank()
        c.px = {(self.w - 1 - x, y): v for (x, y), v in self.px.items()}
        return c

    def quarter(self, turns=1):
        """Turned `turns` quarter turns clockwise (square canvases)."""
        c = self.copy()
        for _ in range(turns % 4):
            c.px = {(self.w - 1 - y, x): v for (x, y), v in c.px.items()}
        return c

    def glow(self):
        """Only what gives off light ([`on`]), or `None`."""
        c = self._blank()
        c.px = {p: v for p, v in self.px.items() if len(v) == 4}
        return c if c.px else None

    def bounds(self):
        xs, ys = [p[0] for p in self.px], [p[1] for p in self.px]
        return min(xs), min(ys), max(xs), max(ys)

    def image(self):
        im = Image.new("RGBA", (self.w, self.h), (0, 0, 0, 0))
        for p, c in self.px.items():
            im.putpixel(p, tuple(c[:3]) + (255,))
        return im
