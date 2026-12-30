"""Draws the machine font, `assets/fonts/StarstrataPlate-Bold.ttf`, and slants
Chakra Petch into the one for remarks, `StarstrataNote-Oblique.ttf`.

    python art/font.py

Needs fontTools. Letters as if cut from plate: one heavy stroke, square but
for their top left and bottom right corners, which are cut off as a window's
are. Capitals only (small letters are the same); every figure is as wide as
any other. A letter is a list of strokes along the middle of its lines; `*`
closes one into a ring.
"""
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

FONTS = Path(__file__).parent.parent / "assets" / "fonts"
OUT = FONTS / "StarstrataPlate-Bold.ttf"
NOTE = FONTS / "StarstrataNote-Oblique.ttf"
LEAN = 0.2  # how far right for each step up
EM = 1000
THICK = 122
HALF = THICK / 2
SIDE = 42  # left free at either side
TOP = 700 - THICK  # the middle of the top line, from that of the bottom one
MID = TOP // 2
W = 350  # between the middles of a letter's upright lines
C = 135  # how much a cut corner loses


def turn(a, b):
    """The unit normal at the left of the way from `a` to `b`."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    long = (dx * dx + dy * dy) ** 0.5
    return -dy / long, dx / long


def beside(points, i, ring, side):
    """Where the edge at `side` of a stroke passes its point `i`: a mitre."""
    n = len(points)
    before = turn(points[i - 1], points[i]) if ring or i > 0 else None
    after = turn(points[i], points[(i + 1) % n]) if ring or i < n - 1 else None
    (ax, ay), (bx, by) = before or after, after or before
    reach = side * HALF / (1 + ax * bx + ay * by)
    x, y = points[i]
    return x + (ax + bx) * reach, y + (ay + by) * reach


def area(points):
    after = points[1:] + points[:1]
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, after))


def outlines(points, ring):
    """The outlines of a stroke, the outer one clockwise and a hole not."""
    n = range(len(points))
    left = [beside(points, i, ring, 1) for i in n]
    right = [beside(points, i, ring, -1) for i in n]
    if not ring:
        around = left + right[::-1]
        return [around if area(around) < 0 else around[::-1]]
    outer, inner = sorted((left, right), key=lambda p: -abs(area(p)))
    return [outer if area(outer) < 0 else outer[::-1], inner if area(inner) > 0 else inner[::-1]]


def slant(low, high, wide=150):
    """A slanted line whose ends are level."""
    (x, y), (u, v), h = low, high, wide / 2
    return ("poly", [(x - h, y), (u - h, v), (u + h, v), (x + h, y)])


def dot(x, y, size=140):
    h = size / 2
    return ("poly", [(x - h, y - h), (x - h, y + h), (x + h, y + h), (x + h, y - h)])


RING = "*"
B0, T1 = -HALF, TOP + HALF  # the very bottom and top
H = W / 2


def letters(w=W, h=W / 2):
    t, m, c = TOP, MID, C
    return {
        "A": (w, [[(0, B0), (0, t - c), (c, t), (w, t), (w, B0)], [(0, m - 105), (w, m - 105)]]),
        "B": (w, [[(0, m), (0, t), (w - 25, t), (w - 25, m), RING],
                  [(0, 0), (0, m), (w, m), (w, c), (w - c, 0), RING]]),
        "C": (w, [[(w + 50, t), (c, t), (0, t - c), (0, 0), (w + 50, 0)]]),
        "D": (w, [[(0, 0), (0, t), (w - c, t), (w, t - c), (w, c), (w - c, 0), RING]]),
        "E": (w - 30, [[(w + 20, t), (0, t), (0, 0), (w + 20, 0)], [(0, m), (w - 30, m)]]),
        "F": (w - 40, [[(w + 10, t), (0, t), (0, B0)], [(0, m - 10), (w - 40, m - 10)]]),
        "G": (w, [[(w + 50, t), (c, t), (0, t - c), (0, 0), (w - c, 0), (w, c), (w, m), (h - 10, m)]]),
        "H": (w, [[(0, B0), (0, T1)], [(w, B0), (w, T1)], [(0, m), (w, m)]]),
        "I": (0, [[(0, B0), (0, T1)]]),
        "J": (w - 40, [[(w - 40, T1), (w - 40, c), (w - 40 - c, 0), (0, 0), (0, 170)]]),
        "K": (w, [[(0, B0), (0, T1)], [(0, m), (h, m), (w, m + h), (w, T1)],
                  [(h - 30, m), (h, m), (w, m - h), (w, B0)]]),
        "L": (w - 50, [[(0, T1), (0, 0), (w, 0)]]),
        "M": (w + 130, [[(0, B0), (0, t - c), (c, t), (w + 130, t), (w + 130, B0)],
                        [(h + 65, t), (h + 65, 170)]]),
        "N": (w + 10, [[(0, B0), (0, T1)], [(w + 10, B0), (w + 10, T1)], slant((w - 5, B0), (15, T1), 170)]),
        "O": (w, [[(0, 0), (0, t - c), (c, t), (w, t), (w, c), (w - c, 0), RING]]),
        "P": (w, [[(0, B0), (0, t), (w, t), (w, m + c - 70), (w - c, m - 70), (0, m - 70)]]),
        "Q": (w, [[(0, 0), (0, t - c), (c, t), (w, t), (w, c), (w - c, 0), RING],
                  slant((w + 40, B0 - 60), (h + 40, 190), 160)]),
        "R": (w, [[(0, B0), (0, t), (w, t), (w, m - 20), (0, m - 20)],
                  [(h - 40, m - 20), (h, m - 20), (w, m - 20 - h), (w, B0)]]),
        "S": (w, [[(w + 40, t), (c, t), (0, t - c), (0, m), (w, m), (w, c), (w - c, 0), (-40, 0)]]),
        "T": (w, [[(-50, t), (w + 50, t)], [(h, t), (h, B0)]]),
        "U": (w, [[(0, T1), (0, 0), (w - 60, 0), (w, 60), (w, T1)]]),
        "V": (w + 20, [slant((h + 10, B0), (5, T1), 145), slant((h + 10, B0), (w + 15, T1), 145)]),
        "W": (w + 130, [[(0, T1), (0, 0), (w + 70, 0), (w + 130, 60), (w + 130, T1)],
                        [(h + 65, 0), (h + 65, t - 170)]]),
        "X": (w, [slant((-5, B0), (w + 5, T1), 160), slant((w + 5, B0), (-5, T1), 160)]),
        "Y": (w, [[(0, T1), (0, m), (w, m), (w, T1)], [(h, m), (h, B0)]]),
        "Z": (w - 10, [[(-30, t), (w + 20, t)], [(-30, 0), (w + 20, 0)],
                       slant((15, 0), (w - 25, t), 165)]),
    }


def figures(w=340, h=170):
    t, m, c = TOP, MID, C
    drawn = {
        "0": [[(0, 0), (0, t - c), (c, t), (w, t), (w, c), (w - c, 0), RING], dot(h, m, 110)],
        "1": [[(30, t - 20), (h + 20, t - 20)], [(h + 20, B0), (h + 20, T1)], [(-20, 0), (w + 20, 0)]],
        "2": [[(-30, t), (w, t), (w, m), (c, m), (0, m - c), (0, 0), (w + 40, 0)]],
        "3": [[(-30, t), (w, t), (w, c), (w - c, 0), (-30, 0)], [(50, m), (w, m)]],
        "4": [[(0, T1), (0, m - 70), (w + 60, m - 70)], [(w - 40, m + 110), (w - 40, B0)]],
        "5": [[(w + 30, t), (0, t), (0, m), (w, m), (w, c), (w - c, 0), (-40, 0)]],
        "6": [[(w + 20, t), (c, t), (0, t - c), (0, 0), (w - c, 0), (w, c), (w, m), (0, m)]],
        "7": [[(-40, t), (w, t), (w, m + 60), (h, m - 110), (h, B0)]],
        "8": [[(0, 0), (0, t - c), (c, t), (w, t), (w, c), (w - c, 0), RING], [(0, m), (w, m)]],
        "9": [[(-20, 0), (w - c, 0), (w, c), (w, t), (c, t), (0, t - c), (0, m), (w, m)]],
    }
    return {k: (w, v) for k, v in drawn.items()}


def signs():
    t, m = TOP, MID
    low = B0 + 70
    return {
        ".": (20, [dot(10, low)]),
        "…": (400, [dot(10, low), dot(200, low), dot(390, low)]),
        ",": (20, [slant((-15, B0 - 110), (20, 60), 120)]),
        ":": (20, [dot(10, low + 40), dot(10, t - 90)]),
        ";": (20, [slant((-15, B0 - 90), (20, 90), 120), dot(10, t - 90)]),
        "·": (20, [dot(10, m)]),
        "!": (10, [dot(5, low), [(5, 170), (5, T1)]]),
        "?": (300, [[(-30, t), (300, t), (300, m + 10), (130, m + 10), (130, 170)], dot(130, low)]),
        "-": (190, [[(0, m), (190, m)]]),
        "–": (300, [[(0, m), (300, m)]]),
        "—": (560, [[(0, m), (560, m)]]),
        "−": (300, [[(0, m), (300, m)]]),
        "_": (400, [[(-40, -90), (440, -90)]]),
        "+": (300, [[(-10, m), (310, m)], [(150, m - 160), (150, m + 160)]]),
        "×": (270, [slant((0, m - 150), (270, m + 150), 150), slant((270, m - 150), (0, m + 150), 150)]),
        "*": (240, [[(-20, t - 90), (260, t - 90)], [(120, t - 230), (120, t + 50)]]),
        "=": (300, [[(-10, m - 100), (310, m - 100)], [(-10, m + 100), (310, m + 100)]]),
        "/": (260, [slant((-10, B0), (270, T1), 135)]),
        "\\": (260, [slant((270, B0), (-10, T1), 135)]),
        "|": (0, [[(0, B0 - 80), (0, T1 + 40)]]),
        "(": (130, [[(180, t), (110, t), (0, t - 110), (0, 110), (110, 0), (180, 0)]]),
        ")": (130, [[(-50, t), (20, t), (130, t - 110), (130, 110), (20, 0), (-50, 0)]]),
        "[": (120, [[(170, t), (0, t), (0, 0), (170, 0)]]),
        "]": (120, [[(-50, t), (120, t), (120, 0), (-50, 0)]]),
        "<": (260, [[(260, m + 230), (30, m), (260, m - 230)]]),
        ">": (260, [[(0, m + 230), (230, m), (0, m - 230)]]),
        "'": (0, [[(0, t - 150), (0, T1)]]),
        "’": (0, [[(0, t - 150), (0, T1)]]),
        '"': (190, [[(0, t - 150), (0, T1)], [(190, t - 150), (190, T1)]]),
        "°": (170, [[(0, t - 150), (0, t), (170, t), (170, t - 150), RING]]),
        "#": (400, [[(90, B0), (90, T1)], [(310, B0), (310, T1)], [(-40, m - 110), (440, m - 110)],
                    [(-40, m + 110), (440, m + 110)]]),
        "%": (520, [dot(50, t - 50, 220), dot(470, 50, 220), slant((90, B0), (430, T1), 130)]),
        "&": (380, [[(300, t), (60, t), (60, m), (0, m), (0, 0), (300, 0), (300, m)], [(60, m), (420, m)]]),
    }


def glyph(strokes):
    pen = TTGlyphPen(None)
    for stroke in strokes:
        if stroke[0] == "poly":
            shape = stroke[1]
            rings = [shape if area(shape) < 0 else shape[::-1]]
        else:
            ring = stroke[-1] == RING
            rings = outlines(stroke[:-1] if ring else stroke, ring)
        for points in rings:
            # The middle of the bottom line is half a stroke up, and the
            # leftmost one half a stroke in from the free side.
            at = [(round(x + SIDE + HALF), round(y + HALF)) for x, y in points]
            pen.moveTo(at[0])
            for p in at[1:]:
                pen.lineTo(p)
            pen.closePath()
    return pen.glyph()


def main():
    drawn = {**letters(), **figures(), **signs()}
    order = [".notdef", "space"]
    glyphs = {".notdef": glyph([[(0, 0), (0, TOP), (W, TOP), (W, 0), RING]]), "space": TTGlyphPen(None).glyph()}
    wide = {".notdef": W + THICK + 2 * SIDE, "space": 300}
    cmap = {0x20: "space", 0xA0: "space"}
    for sign, (w, strokes) in drawn.items():
        name = f"uni{ord(sign):04X}"
        order.append(name)
        glyphs[name] = glyph(strokes)
        wide[name] = round(w + THICK + 2 * SIDE)
        cmap[ord(sign)] = name
        cmap[ord(sign.lower())] = name
    fb = FontBuilder(EM, isTTF=True)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap(cmap)
    fb.setupGlyf(glyphs)
    table = fb.font["glyf"]
    fb.setupHorizontalMetrics({n: (wide[n], getattr(table[n], "xMin", 0)) for n in order})
    fb.setupHorizontalHeader(ascent=900, descent=-200)
    fb.setupNameTable({"familyName": "Starstrata Plate", "styleName": "Bold"})
    fb.setupOS2(sTypoAscender=900, sTypoDescender=-200, usWinAscent=900, usWinDescent=200, usWeightClass=700)
    fb.setupPost()
    # The same font from the same code, whenever it is drawn.
    fb.updateHead(created=0, modified=0)
    fb.font.recalcTimestamp = False
    fb.save(OUT)


def slanted():
    """Every sign of `default.ttf`, leaning. Its licence (OFL) goes with it."""
    font = TTFont(FONTS / "default.ttf", recalcTimestamp=False)
    table, signs, wide = font["glyf"], font.getGlyphSet(), font["hmtx"]
    drawn = {}
    for name in font.getGlyphOrder():
        flat = DecomposingRecordingPen(signs)
        signs[name].draw(flat)
        pen = TTGlyphPen(None)
        flat.replay(TransformPen(pen, (1, 0, LEAN, 1, 0, 0)))
        drawn[name] = pen.glyph()
    for name, glyph in drawn.items():
        table[name] = glyph
        glyph.recalcBounds(table)
        wide[name] = (wide[name][0], getattr(glyph, "xMin", 0))
    # Hints are for upright letters.
    for hints in ("fpgm", "prep", "cvt ", "gasp"):
        if hints in font:
            del font[hints]
    for record in list(font["name"].names):
        if record.nameID in (1, 3, 4, 6, 16):
            told = {3: "StarstrataNote-Oblique", 6: "StarstrataNote-Oblique", 4: "Starstrata Note Oblique"}
            record.string = told.get(record.nameID, "Starstrata Note")
        elif record.nameID in (2, 17):
            record.string = "Oblique"
    font["post"].italicAngle = -11.3
    font.save(NOTE)


if __name__ == "__main__":
    main()
    slanted()
