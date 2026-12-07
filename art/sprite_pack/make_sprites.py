"""Generate the Starstrata sprite pack (tiles, characters, items, reactor),
plus preview.png and PALETTE.txt.

All art is hand-placed pixel grids or simple geometric construction using a
single shared palette. Run:  python make_sprites.py  (needs Pillow).
Output goes next to this script: sprites/, preview.png, PALETTE.txt.
"""
from __future__ import annotations

import math
import os

from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "sprites")

# --------------------------------------------------------------------------
# Palette (one character per colour; '.' = transparent)
# --------------------------------------------------------------------------
PAL = {
    "k": ("outline / near-black", "0c0c14"),
    "1": ("slate 1 (deep shade)", "1e1e2e"),
    "2": ("slate 2 (wall base)", "28283c"),
    "3": ("slate 3", "3a3a54"),
    "4": ("slate 4 (highlight)", "55557a"),
    "a": ("deck 1 (seam / shadow)", "9c9686"),
    "b": ("deck 2", "c4bead"),
    "c": ("deck 3 (floor base)", "dcd7c8"),
    "d": ("deck 4 (highlight / paper)", "efebdf"),
    "o": ("door orange dark", "7a4212"),
    "O": ("door orange (base)", "b5651d"),
    "q": ("quartermaster orange / amber light", "ffb43c"),
    "t": ("open-door tan", "e8c9a0"),
    "r": ("airlock red dark", "7a2219"),
    "R": ("airlock red (base)", "c0392b"),
    "p": ("airlock pale red", "f1948a"),
    "Y": ("hazard / cable yellow", "f1c40f"),
    "y": ("yellow dark", "a68a12"),
    "n": ("machine blue dark", "1b4f72"),
    "N": ("machine blue (base)", "2e86c1"),
    "E": ("engineer blue / screen glow", "50c8ff"),
    "l": ("olive dark", "4e4006"),
    "L": ("olive (storage base)", "7d6608"),
    "m": ("olive light", "b0952a"),
    "C": ("player cyan / core glow", "3eecd6"),
    "w": ("core white-cyan", "c8fff6"),
    "s": ("skin", "e6b08a"),
    "S": ("skin shade", "b97a55"),
    "h": ("hair", "4a2e1c"),
    "j": ("jumpsuit grey-blue", "5c6378"),
    "J": ("jumpsuit light / metal", "828aa0"),
    "g": ("ration green dark", "2f7a3a"),
    "G": ("ration green", "5cbf4e"),
}
RGB = {k: tuple(int(v[1][i:i + 2], 16) for i in (0, 2, 4)) for k, v in PAL.items()}


def grid_to_img(rows: list[str], w: int, h: int, opaque: bool) -> Image.Image:
    assert len(rows) == h, f"expected {h} rows, got {len(rows)}"
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    px = img.load()
    for y, row in enumerate(rows):
        assert len(row) == w, f"row {y} has {len(row)} px: {row!r}"
        for x, ch in enumerate(row):
            if ch == ".":
                assert not opaque, f"transparent pixel in opaque tile at {x},{y}"
                continue
            px[x, y] = RGB[ch] + (255,)
    return img


def overlay(base: list[str], top: list[str]) -> list[str]:
    """Characters in `top` other than '.' replace `base`."""
    out = []
    for b, t in zip(base, top):
        out.append("".join(tc if tc != "." else bc for bc, tc in zip(b, t)))
    return out


def place(rows: list[str], x: int, y: int, patch: list[str]) -> list[str]:
    rows = [list(r) for r in rows]
    for dy, pr in enumerate(patch):
        for dx, ch in enumerate(pr):
            if ch != ".":
                rows[y + dy][x + dx] = ch
    return ["".join(r) for r in rows]


# --------------------------------------------------------------------------
# Tiles
# --------------------------------------------------------------------------
FLOOR = [
    "dddddddddddddddb",
    "dccccccccccccccb",
    "dcbcccccccccbccb",
    "dccccccccccccccb",
    "dccccccccccccccb",
    "dccccccccccccccb",
    "dccccccccccccccb",
    "dccccccccccccccb",
    "dccccccccccccccb",
    "dccccccccccccccb",
    "dccccccccccccccb",
    "dccccccccccccccb",
    "dccccccccccccccb",
    "dcbcccccccccbccb",
    "dccccccccccccccb",
    "bbbbbbbbbbbbbbbb",
]

WALL = [
    "4333333333333332",
    "3222222222222221",
    "3242222222222421",
    "3212222222222121",
    "3222222222222221",
    "3221111111111221",
    "3221222222223221",
    "3221211111123221",
    "3221222222223221",
    "3221211111123221",
    "3221222222223221",
    "3223333333333221",
    "3222222222222221",
    "3242222222222421",
    "3212222222222121",
    "2111111111111111",
]


def framed(inner12: list[str]) -> list[str]:
    """Doorway frame shared by doors and airlocks: wall bevel + dark jamb."""
    rows = ["4333333333333332", "3kkkkkkkkkkkkkk1"]
    rows += ["3k" + r + "k1" for r in inner12]
    rows += ["3kkkkkkkkkkkkkk1", "2111111111111111"]
    return rows


DOOR_Q = ["qqqqO", "qOOOo", "qOOOo", "qOOOo", "Ooooo"]
DOOR_CLOSED = framed(
    [q + "kk" + q for q in DOOR_Q]
    + ["kkkkkqqkkkkk", "kkkkkqqkkkkk"]
    + [q + "kk" + q for q in DOOR_Q]
)

DOOR_OPEN = framed(
    ["qOOOOOOOOOOo"]
    + ["Oa" + "tttttttttt"[:9] + "o" for _ in range(1)]
    + ["O" + "a" + "tttttttt" + "to" for _ in range(9)]
    + ["oooooooooooo"]
)


def airlock(sealed: bool) -> list[str]:
    g = [["k"] * 16 for _ in range(16)]
    for y in range(16):
        for x in range(16):
            edge = min(x, y, 15 - x, 15 - y)
            if edge == 0:
                g[y][x] = "k"
            elif edge == 1:
                g[y][x] = "Y" if ((x + y) // 2) % 2 == 0 else "k"
            else:
                if sealed:
                    if x == 2 or y == 2:
                        c = "p"
                    elif x == 13 or y == 13:
                        c = "r"
                    else:
                        c = "R"
                    dx, dy = x - 7.5, y - 7.5
                    d = math.hypot(dx, dy)
                    if 3.0 <= d < 4.2:
                        c = "p" if (dx + dy) < -1 else "r"
                    elif d < 1.2:
                        c = "k"
                    elif d < 3.0 and (abs(dx) < 1 or abs(dy) < 1):
                        c = "r"
                    if (x, y) in ((3, 3), (12, 3), (3, 12), (12, 12)):
                        c = "k"
                    g[y][x] = c
                else:
                    if edge == 2:
                        c = "r" if (x == 13 or y == 13) else "R"
                    elif edge == 3 and (x == 3 or y == 3):
                        c = "R"  # shadow cast by the retracted hatch
                    else:
                        c = "p"
                        if x % 4 == 1 and y % 4 == 1 and edge >= 4:
                            c = "R"
                    g[y][x] = c
    return ["".join(r) for r in g]


def with_drop_shadow(base: list[str], top: list[str], shade: str = "a") -> list[str]:
    """Overlay `top` on `base`, adding a 1px down-right shadow on the floor."""
    rows = [list(r) for r in overlay(base, top)]
    for y in range(16):
        for x in range(16):
            if top[y][x] != ".":
                for sx, sy in ((x + 1, y + 1), (x + 1, y), (x, y + 1)):
                    if sx < 16 and sy < 16 and top[sy][sx] == "." and sy > 2:
                        rows[sy][sx] = shade
    return ["".join(r) for r in rows]


MACHINE_TOP = [
    "................",
    "................",
    "..kkkkkkkkkkkk..",
    "..kNNNNNNNNNNk..",
    "..kNkkkkkkkkNk..",
    "..kNkwEEEECkNk..",
    "..kNkEEnECCkNk..",
    "..kNkECCCCnkNk..",
    "..kNkkkkkkkkNk..",
    "..kNNYNGNRNNNk..",
    "..kJJJJJJJJJJk..",
    "..knnnnnnnnnnk..",
    "..knkkkknnGnnk..",
    "..knnnnnnnnnnk..",
    "..kkkkkkkkkkkk..",
    "................",
]

# Helm: a pilot's console seen from above. Screen at the top, a yoke with
# two hazard-yellow grips below, a metal stand at the bottom.
HELM_TOP = [
    "................",
    "................",
    "..kkkkkkkkkkkk..",
    "..kJJJJJJJJJJk..",
    "..kJkkkkkkkkJk..",
    "..kJkEEwEEEkJk..",
    "..kJkECnnCEkJk..",
    "..kJkkkkkkkkJk..",
    "..knnnnnnnnnnk..",
    "..knRnnGnnYnnk..",
    "..kkkkJJJJkkkk..",
    "..kYYkJnnJkYYk..",
    "..kYYkkkkkkYYk..",
    "..kkk.kJJk.kkk..",
    "......kkkk......",
    "................",
]

STORAGE_TOP = [
    "................",
    "................",
    "kkkkkkkkkkkkkkkk",
    "mmmmmmmmmmmmmmmm",
    "LLLLLLLLLLLLLLLL",
    "mlllllllllllllll",
    "mlkkkkklllllllll",
    "mlkqqqkllkkkkkll",
    "mlkOOokllkdJJkll",
    "mlkOoOkllkJjjkll",
    "mlkOOokllkJYjkll",
    "mlkkkkkllkkkkkll",
    "mmmmmmmmmmmmmmmm",
    "LLLLLLLLLLLLLLLL",
    "kkkkkkkkkkkkkkkk",
    "aaaaaaaaaaaaaaaa",
]

CABLE_TOP = [
    "................",
    "................",
    "................",
    "................",
    "................",
    "......kkkk......",
    "kkkkkkkJJkkkkkkk",
    "YYYdYYkddkYYYdYY",
    "yyyyyykJJkyyyyyy",
    "kkkkkkkJJkkkkkkk",
    "aaaaaakkkkaaaaaa",
    "..........a.....",
    "................",
    "................",
    "................",
    "................",
]


# --------------------------------------------------------------------------
# Characters (16x24). Template symbols, remapped per character:
#  k outline  h hair  s skin  S skin shade  e eye  a suit  A suit shade
#  b suit highlight  x collar accent  z belt  g boots
# --------------------------------------------------------------------------
BODY = [
    "................",
    "................",
    ".....kkkkkk.....",
    "....khhhhhhk....",
    "...khhhhhhhhk...",
    "...khhhhhhhhk...",
    "...khhhsssssk...",
    "...khhSsssesk...",
    "...khSsssssssk..",
    "....kSSssssk....",
    ".....kkSsskk....",
    "...kbaaxxaaAk...",
    "..kbbaaaaaaaAk..",
    "..kbAaaaaaaAAk..",
    "..kbAaaaaaaAAk..",
    "..kbAzzzzzzAAk..",
    "..ksAaaaaaaAsk..",
    "...kkaaaaaaAkk..",
    "....kaaaaaAk....",
    "....kaAkkaAk....",
    "....kaAkkaAk....",
    "....kaAkkaAk....",
    "....kgggkggk....",
    "....kkkkkkkk....",
]


def character(mapping: dict[str, str], patches: list[tuple[int, int, list[str]]] = ()) -> list[str]:
    rows = BODY
    for x, y, patch in patches:
        rows = place(rows, x, y, patch)
    base = {"k": "k", "e": "k", "s": "s", "S": "S", ".": "."}
    base.update(mapping)
    return ["".join(base.get(ch, ch) for ch in r) for r in rows]


CREW = character(
    {"h": "h", "a": "j", "A": "3", "b": "J", "x": "d", "z": "1", "g": "1"},
)

ENGINEER = character(
    {"h": "h", "a": "j", "A": "3", "b": "J", "x": "E", "z": "1", "g": "1"},
    [
        # hard hat in the engineer accent colour
        (5, 1, ["kkkk"]),
        (4, 2, ["kwEEEk"]),
        (3, 3, ["kwEEEEEEk"]),
        (3, 4, ["kEEEEEEEEk"]),
        (3, 5, ["knnnnnnnnnk"]),
        # shoulder flashes
        (3, 12, ["E"]),
        (12, 12, ["n"]),
        # tool belt: pouches + hanging wrench
        (5, 15, ["1E1JJ1"]),
        (5, 16, ["J"]),
        (5, 17, ["J"]),
        (9, 16, ["3"]),
    ],
)

QUARTERMASTER = character(
    {"h": "h", "a": "j", "A": "3", "b": "J", "x": "q", "z": "1", "g": "1"},
    [
        # flat cap
        (4, 2, ["kqqqqqk"]),
        (3, 3, ["kqqqqqqqk"]),
        (3, 4, ["kooooooooqk"]),
        # satchel strap across the chest
        (10, 12, ["q"]),
        (9, 13, ["q"]),
        (8, 14, ["q"]),
        (7, 15, ["q"]),
        (6, 16, ["q"]),
        # satchel on the back hip
        (1, 15, ["kkk"]),
        (1, 16, ["kqO"]),
        (1, 17, ["kOo"]),
        (1, 18, ["kkk"]),
        # clipboard held in front
        (12, 13, ["kkk"]),
        (12, 14, ["dok"]),
        (12, 15, ["dak"]),
        (12, 16, ["sdk"]),
        (12, 17, ["kkk"]),
    ],
)

PLAYER = character(
    {"h": "3", "a": "3", "A": "2", "b": "4", "x": "C", "z": "C", "g": "1"},
    [
        # antenna
        (5, 0, ["C"]),
        (5, 1, ["k"]),
        # helmet with cyan visor
        (4, 3, ["k443333k"]),
        (3, 4, ["k44333333k"]),
        (3, 5, ["k43333333k"]),
        (3, 6, ["k332CCCCCk"]),
        (3, 7, ["k32CCwCCCk"]),
        (3, 8, ["k32sssssssk"]),
        (4, 9, ["k2Sssssk"]),
        # backpack (on the back = left side)
        (0, 11, ["kk"]),
        (0, 12, ["kJ"]),
        (0, 13, ["kJ"]),
        (0, 14, ["kC"]),
        (0, 15, ["kj"]),
        (0, 16, ["kj"]),
        (0, 17, ["kk"]),
        # chest light
        (9, 12, ["C"]),
    ],
)


# --------------------------------------------------------------------------
# Items: material masks, auto-shaded + auto-outlined + contact shadow
# --------------------------------------------------------------------------
def item(mask: list[str], mats: dict[str, tuple[str, str, str]], fixed: dict[str, str]) -> list[str]:
    H = len(mask)
    W = len(mask[0])

    def solid(x, y):
        return 0 <= x < W and 0 <= y < H and mask[y][x] not in "._"

    g = [["."] * W for _ in range(H)]
    for y in range(H):
        for x in range(W):
            ch = mask[y][x]
            if ch in fixed:
                g[y][x] = fixed[ch]
            elif ch in mats:
                hi, base, lo = mats[ch]
                if not solid(x, y - 1) or not solid(x - 1, y):
                    g[y][x] = hi
                elif not solid(x, y + 1) or not solid(x + 1, y):
                    g[y][x] = lo
                else:
                    g[y][x] = base
    # outline ('_' cells are holes: left transparent, never outlined)
    for y in range(H):
        for x in range(W):
            if mask[y][x] == "." and any(
                solid(x + dx, y + dy) for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))
            ):
                g[y][x] = "k"
    # contact shadow: 1px below/right of the outlined shape
    shape = [[g[y][x] != "." for x in range(W)] for y in range(H)]
    for y in range(H):
        for x in range(W):
            if g[y][x] == "." and mask[y][x] != "_":
                if (y > 0 and shape[y - 1][x]) and (x > 0 and shape[y][x - 1] or shape[y - 1][x]):
                    if y - 1 >= 0 and shape[y - 1][x]:
                        g[y][x] = "1"
    return ["".join(r) for r in g]


E16 = "................"
WRENCH = item(
    [E16] * 9 + [
        "...mmm....mmm...",
        "...m_mmmmmm__...",
        "...m_mmmmmm__...",
        "...mmm....mmm...",
    ] + [E16] * 3,
    {"m": ("d", "J", "4")},
    {},
)

RATION = item(
    [E16] * 7 + [
        "...cggggggggc...",
        "..ccggggggggcc..",
        "...cggwwwwggc...",
        "..ccggwKKwggcc..",
        "...cggwwwwggc...",
        "..ccggggggggcc..",
    ] + [E16] * 3,
    {"g": ("G", "G", "g"), "c": ("G", "g", "g")},
    {"w": "d", "K": "g"},
)

BATTERY = item(
    [E16] * 8 + [
        "...BYYYYYYYB....",
        "...BYwwYYYYBm...",
        "...BYYYYyYYBm...",
        "...BYYYYYYYBm...",
        "...BYYYYYYYB....",
    ] + [E16] * 3,
    {"Y": ("Y", "Y", "y"), "B": ("4", "3", "2"), "m": ("d", "J", "J")},
    {"w": "d", "y": "y"},
)

CRATE = item(
    [E16] * 5 + [
        "...TTTTTTTTTT...",
        "...TTTTTTTTTT...",
        "...TTTTTTTTTT...",
        "...QQQQQQQQQQ...",
        "...FFFwwwwFFF...",
        "...FFFwwwwFFF...",
        "...PPPPPPPPPP...",
        "...FFFFFFFFFF...",
    ] + [E16] * 3,
    {"T": ("d", "t", "t"), "F": ("O", "O", "o")},
    {"w": "d", "Q": "q", "P": "o"},
)


# --------------------------------------------------------------------------
# Reactor (32x32), geometric construction
# --------------------------------------------------------------------------
def reactor() -> list[str]:
    W = H = 32
    g = [["."] * W for _ in range(H)]
    cx = 15.5

    def ell(x, y, ex, ey, rx, ry):
        return ((x - ex) / rx) ** 2 + ((y - ey) / ry) ** 2 <= 1.0

    # base plinth: top ellipse + 2px hazard rim beneath
    for y in range(H):
        for x in range(W):
            top = ell(x, y, cx, 25.0, 14.6, 4.6)
            rim = ell(x, y - 2, cx, 25.0, 14.6, 4.6) and not top
            if top:
                u = (x - cx) / 14.6
                v = (y - 25.0) / 4.6
                g[y][x] = "4" if (u + v) < -0.9 else ("2" if (u + v) > 0.8 else "3")
            elif rim:
                g[y][x] = "Y" if ((x + y) // 2) % 2 == 0 else "k"
    # coolant pipes left/right
    for y in range(13, 25):
        for x, c in ((4, "J"), (5, "4"), (26, "4"), (27, "2")):
            g[y][x] = c
    for x in range(4, 9):
        g[13][x], g[14][x] = "J", "3"
    for x in range(23, 28):
        g[13][x], g[14][x] = "J", "3"
    # column (cylinder) x 8..23
    rx = 8.0
    for y in range(5, 28):
        for x in range(8, 24):
            u = (x + 0.5 - 16.0) / rx
            bottom = 25.0 + 2.0 * math.sqrt(max(0.0, 1 - u * u))
            if y > bottom:
                continue
            if u < -0.75:
                c = "3"
            elif u < -0.35:
                c = "4"
            elif u < 0.35:
                c = "3"
            elif u < 0.75:
                c = "2"
            else:
                c = "1"
            g[y][x] = c
    # metal bands
    for y in (11, 21):
        for x in range(8, 24):
            u = (x + 0.5 - 16.0) / rx
            g[y][x] = "J" if u < 0.3 else "4"
    # core window
    for y in range(9, 24):
        for x in range(12, 20):
            if x in (12, 19) or y in (9, 23):
                g[y][x] = "k"
            else:
                col = {13: "E", 14: "C", 15: "w", 16: "w", 17: "C", 18: "N"}[x]
                if y in (12, 17, 20) and x in (13, 18):
                    col = "C"
                g[y][x] = col
    # top cap
    for y in range(H):
        for x in range(W):
            if ell(x, y, cx, 5.0, 8.6, 3.2):
                u = (x - cx) / 8.6
                v = (y - 5.0) / 3.2
                c = "4" if (u + v) < -0.5 else ("2" if (u + v) > 0.9 else "J" if v < -0.2 else "3")
                if ell(x, y, cx, 5.0, 4.6, 1.7):
                    c = "C"
                if ell(x, y, cx, 5.0, 2.2, 0.9):
                    c = "w"
                g[y][x] = c
    # status lights on base
    g[26][9], g[27][22] = "G", "R"
    # silhouette outline
    out = [r[:] for r in g]
    for y in range(H):
        for x in range(W):
            if g[y][x] == ".":
                if any(
                    0 <= x + dx < W and 0 <= y + dy < H and g[y + dy][x + dx] != "."
                    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))
                ):
                    out[y][x] = "k"
    return ["".join(r) for r in out]


# --------------------------------------------------------------------------
# Build
# --------------------------------------------------------------------------
# --------------------------------------------------------------------------
# Expansion set: furniture/fixtures, items, medic
# --------------------------------------------------------------------------
WINDOW = WALL[:6] + [
    "3221kkEkkkkd3221",
    "3221kEkkkkkk3221",
    "3221Ekkkdkkk3221",
    "3221kkkkknkk3221",
    "3221kdkkkkkE3221",
] + WALL[11:]

BUNK_TOP = [
    "................",
    "..kkkkkkkkkkkk..",
    "..k4444444443k..",
    "..k4dddddddb3k..",
    "..k4dddddddb3k..",
    "..k4bbbbbbbb3k..",
    "..k4JJJJJJJJ3k..",
    "..k4jjjjjjjj3k..",
    "..k4jjjjjjjj3k..",
    "..k4JJJJJJJJ3k..",
    "..k4jjjjjjjj3k..",
    "..k4jjjjjjjj3k..",
    "..k4jjjjjjjj3k..",
    "..k3333333333k..",
    "..kkkkkkkkkkkk..",
    "................",
]

VENT_TOP = [
    "................",
    "................",
    "................",
    "...JJJJJJJJJJ...",
    "...Jkkkkkkkk4...",
    "...Jk444444k4...",
    "...Jk222222k4...",
    "...Jk444444k4...",
    "...Jk222222k4...",
    "...Jk444444k4...",
    "...Jk222222k4...",
    "...Jkkkkkkkk4...",
    "...4444444444...",
    "................",
    "................",
    "................",
]

TABLE_TOP = [
    "................",
    "................",
    ".kkkkkkkkkkkkkk.",
    ".kdddddddddddJk.",
    ".kdbbbbbbkkkbJk.",
    ".kdbbbbbbkhkbJk.",
    ".kdbbbbbbkkkbJk.",
    ".kdbkEnkbbbbbJk.",
    ".kdbkkkkbbbbbJk.",
    ".kdbbbbbbbbbbJk.",
    ".k444444444444k.",
    ".kkkkkkkkkkkkkk.",
    "..k3k......k3k..",
    "..k3k......k3k..",
    "..kkk......kkk..",
    "................",
]

LOCKER_TOP = [
    "................",
    "..kkkkkkkkkkkk..",
    "..kJJJJJJJJJJk..",
    "..kJJJJJJJJJJk..",
    "..kkkkkkkkkkkk..",
    "..kJjjjkJjjj3k..",
    "..kJkkjkJkkj3k..",
    "..kJjjjkJjjj3k..",
    "..kJkkjkJkkj3k..",
    "..kJjjjkJjjj3k..",
    "..kJjjqkJqjj3k..",
    "..kJjjjkJjjj3k..",
    "..kJjjjkJjjj3k..",
    "..k3333k33333k..",
    "..kkkkkkkkkkkk..",
    "................",
]

HYDRO_TOP = [
    "................",
    "................",
    "..kkk.kkkk.kkk..",
    ".kGGGkGGGGkGGGk.",
    ".kGgGGGgGGGGgGk.",
    ".kgGGgGGGgGGGgk.",
    ".kJgJJJgJJJJgJk.",
    ".kjjjjjjjjjjj3k.",
    ".kjnEEEEEEEnj3k.",
    ".kjjjjjjjjjjj3k.",
    ".kjjjjjjGjjjj3k.",
    ".k333333333333k.",
    ".kkkkkkkkkkkkkk.",
    "................",
    "................",
    "................",
]

PIPE_TOP = [
    "................",
    "................",
    "................",
    "................",
    ".....kkkkkk.....",
    "kkkkkkdJJ3kkkkkk",
    "JJJJJkdJJ3kJJJJJ",
    "jjjjjkJjj3kjjjjj",
    "jjjjjkJjj3kjjjjj",
    "33333kJ333k33333",
    "kkkkkk3333kkkkkk",
    "aaaaakkkkkkaaaaa",
    "......aaaaaa....",
    "................",
    "................",
    "................",
]

MEDKIT = item(
    [E16] * 5 + [
        "......HHHH......",
        "......H__H......",
        "...WWWWWWWWWW...",
        "...WWWWXXWWWW...",
        "...WWWXXXXWWW...",
        "...WWWXXXXWWW...",
        "...WWWWXXWWWW...",
        "...WWWWWWWWWW...",
    ] + [E16] * 3,
    {"W": ("d", "d", "b"), "H": ("4", "3", "2")},
    {"X": "G"},
)

OXYGEN_TANK = item(
    [E16] * 8 + [
        "....NwNNNNNN....",
        "...NNwNNNNNNNV..",
        "...NNwNNNNNNNVV.",
        "...NNwNNNNNNNV..",
        "....NwNNNNNN....",
    ] + [E16] * 3,
    {"N": ("E", "N", "n"), "V": ("d", "J", "4")},
    {"w": "d"},
)

EXTINGUISHER = item(
    [E16] * 8 + [
        "....RRRRRR......",
        "...RRRRRRRRVV...",
        "...RRwwwRRRVVK..",
        "...RRwwwRRRVV.K.",
        "....RRRRRR......",
    ] + [E16] * 3,
    {"R": ("p", "R", "r"), "V": ("d", "J", "4")},
    {"w": "d", "K": "k"},
)

MEDIC = character(
    {"h": "h", "a": "d", "A": "b", "b": "d", "x": "G", "z": "b", "g": "1"},
    [
        # trousers under the coat
        (5, 19, ["j3kkj3"]),
        (5, 20, ["j3kkj3"]),
        (5, 21, ["j3kkj3"]),
        # green cross on the chest
        (8, 12, ["G"]),
        (7, 13, ["GGG"]),
        (8, 14, ["G"]),
        # coat front seam and pocket
        (6, 16, ["a"]),
        (6, 17, ["a"]),
    ],
)

# --------------------------------------------------------------------------
# Cyborgs (16x24, same footprint as the crew: feet/base centred on row 23)
# --------------------------------------------------------------------------
CYBORG = [
    "................",
    "................",
    ".....kkkkkk.....",
    "....k443333k....",
    "....k433332k....",
    "....k3kkkqqqk...",
    "....k3kkkkkkk...",
    "....k433332k....",
    "....k3J3J32k....",
    ".....kkkkkk.....",
    "......k22k......",
    "...kk4JJJJ3kk...",
    "..k44k4JJ3k32k..",
    "..k43k4qq3k32k..",
    "..k43k4JJ3k32k..",
    "..k43k2222k32k..",
    "..kJJk3333kJJk..",
    "..kkkk3333kkkk..",
    "....k333332k....",
    "....k43kk43k....",
    "....kJ3kkJ3k....",
    "....k43kk43k....",
    "....k222k22k....",
    "....kkkkkkkk....",
]

CYBORG_UTILITY = [
    "................",
    "................",
    "................",
    "................",
    "......kkkk......",
    ".....k4433k.....",
    "....k43kkqqk....",
    "....k433332k....",
    ".....kkkkkk.....",
    "......k22k......",
    "......k22k......",
    "..kkkkkkkkkkkk..",
    "..k4444444443kk.",
    "..k4JJJJJJJJ3J4k",
    "..k4JkkJJYJJ3kJk",
    "..k4JJJJJJJJ3kJk",
    "..kYYkkYYkkYYkk.",
    "..k3333333332k..",
    "..kkkkkkkkkkkk..",
    "...kkkkkkkkkk...",
    "..k2222222222k..",
    "..k2J22J22J22k..",
    "..k2222222222k..",
    "...kkkkkkkkkk...",
]

CYBORG_DRONE = [
    "................",
    "................",
    "................",
    ".kkkkk....kkkkk.",
    "...k........k...",
    "...k........k...",
    "...kkkkkkkkkk...",
    ".....kkkkkk.....",
    "....k443333k....",
    "...k44333332k...",
    "...k4kkkkqqk2k..",
    "...k43333332k...",
    "....k333322k....",
    ".....kkYYkk.....",
    "......kqqk......",
    ".......qq.......",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    ".....111111.....",
    "......1111......",
]

# --------------------------------------------------------------------------
# Misc items (16x16)
# --------------------------------------------------------------------------
GREY = ("d", "J", "4")

TOOLBOX = item(
    [E16] * 5 + [
        "......HHHH......",
        "......H__H......",
        "...TTTTTTTTTT...",
        "...TTTTTTTTTT...",
        "...LLLLLLLLLL...",
        "...BBBBqqBBBB...",
        "...BBBBBBBBBB...",
        "...BBBBBBBBBB...",
    ] + [E16] * 3,
    {"T": ("p", "R", "R"), "B": ("R", "R", "r"), "H": GREY},
    {"L": "r", "q": "q"},
)

FLASHLIGHT = item(
    [E16] * 8 + [
        "..........HHH...",
        "...BBBBSBBHHHw..",
        "...BgBgBgBHHHw..",
        "...BBBBBBBHHHw..",
        "..........HHH...",
    ] + [E16] * 3,
    {"B": ("4", "3", "2"), "H": GREY},
    {"w": "w", "g": "1", "S": "Y"},
)

KEYCARD = item(
    [E16] * 8 + [
        "...NNNNNNNNNN...",
        "...NNNNNNNNNN...",
        "...WYYWWWWWWW...",
        "...WYYWJJJJWW...",
        "...WWWWWJJWWW...",
    ] + [E16] * 3,
    {"N": ("E", "N", "n"), "W": ("d", "d", "b")},
    {"Y": "Y", "J": "J"},
)

CIRCUIT_BOARD = item(
    [E16] * 6 + [
        "...GGGGGGGGGG...",
        "...GYYYYGkkkG...",
        "...GGGGYGkkkG...",
        "...GkkGYGGGYG...",
        "...GkkGYYYYYG...",
        "...GGGGGGGGYG...",
        "...GYGYGYGYGG...",
    ] + [E16] * 3,
    {"G": ("G", "g", "g")},
    {"Y": "Y", "k": "k"},
)

DUCT_TAPE = item(
    [E16] * 6 + [
        ".....TTTTTT.....",
        "....TTTTTTTT....",
        "...TTTT__TTTT...",
        "...TTT____TTT...",
        "...TTTT__TTTT...",
        "....SSSSSSSS....",
        ".....SSSSSS.....",
    ] + [E16] * 3,
    {"T": ("d", "J", "4"), "S": ("4", "3", "2")},
    {},
)

MUG = item(
    [E16] * 6 + [
        ".....WWWW.......",
        "....WhhhhW......",
        "....WWWWWW......",
        "....MMMMMMH.....",
        "....MMMMMM_H....",
        "....MMMMMMH.....",
        "....MMMMMM......",
    ] + [E16] * 3,
    {"W": ("q", "q", "O"), "M": ("q", "O", "o"), "H": ("O", "O", "o")},
    {"h": "h"},
)

DATA_DISK = item(
    [E16] * 5 + [
        "....nnJJJJn.....",
        "....nnJkJJnn....",
        "....nnJJJJnn....",
        "....nnnnnnnn....",
        "....nddddddn....",
        "....ndaaaddn....",
        "....nddddddn....",
        "....nnnnnnnn....",
    ] + [E16] * 3,
    {"n": ("N", "n", "n")},
    {"J": "J", "k": "k", "d": "d", "a": "a"},
)

GAS_MASK = item(
    [E16] * 5 + [
        ".....MMMMMM.....",
        "....MMMMMMMM....",
        "....MEnMMEnM....",
        "....MnnMMnnM....",
        "....MMMMMMMM....",
        ".....MMFFMM.....",
        "......FFFF......",
        "......FFFF......",
    ] + [E16] * 3,
    {"M": ("J", "j", "3"), "F": ("4", "3", "2")},
    {"E": "E", "n": "n"},
)

SCRAP_METAL = item(
    [E16] * 8 + [
        ".......SS.......",
        "....SSSSS..PP...",
        "...SSSkSS.PPPP..",
        "...SSSSSSSPPPP..",
        "....SSSSS.PPP...",
        ".....SS...PP....",
    ] + [E16] * 2,
    {"S": GREY, "P": ("m", "O", "o")},
    {"k": "k"},
)

SCREWDRIVER = item(
    [E16] * 9 + [
        "...HHHHH........",
        "...HHoHHSSSSST..",
        "...HHHHH........",
    ] + [E16] * 4,
    {"H": ("q", "q", "O"), "S": ("d", "J", "J")},
    {"o": "o", "T": "4"},
)

# --------------------------------------------------------------------------
# Department items (engineering, medical, science, security, service,
# supply, EVA). Masks are written from `top` downward and padded to 16 rows.
# --------------------------------------------------------------------------
def pad(top: int, rows: list[str]) -> list[str]:
    return [E16] * top + rows + [E16] * (16 - top - len(rows))


WOOD = ("q", "O", "o")
RED = ("p", "R", "r")
DARK = ("4", "3", "2")
WHITE = ("d", "d", "b")

DEPT_ITEMS = {
    # engineering
    "crowbar": item(pad(8, [
        "..RRR...........",
        "..R.............",
        "..RRRRRRRRRRRR..",
        "...RRRRRRRRRRRR.",
    ]), {"R": ("R", "R", "r")}, {}),
    "welding_tool": item(pad(7, [
        "......HH........",
        "...BBBBBB.......",
        "...BBBBBBSSSSE..",
        "...BBBBBB.......",
        "...BBBBBB.......",
    ]), {"B": WOOD, "S": GREY, "H": DARK}, {"E": "E"}),
    "multitool": item(pad(8, [
        "...BBBBBBBB.....",
        "...BkGGkkkBSSS..",
        "...BkkkkkkB.....",
        "...BBqBBqBBSSS..",
        "...BBBBBBBB.....",
    ]), {"B": ("Y", "Y", "y"), "S": GREY}, {"k": "k", "G": "G", "q": "q"}),
    "wire_coil": item(pad(7, [
        ".....CCCCCC.....",
        "....CC____CC....",
        "...CC_CCCC_CC...",
        "...C_CC__CC_C...",
        "...CC_CCCC_CC...",
        "....CC____CCCC..",
        ".....CCCCCC..CC.",
    ]), {"C": ("R", "R", "r")}, {}),
    "insulated_gloves": item(pad(6, [
        "...YYY....YYY...",
        "..YYYYY..YYYYY..",
        "..YYYYYY.YYYYYY.",
        "..YYYYY..YYYYY..",
        "...YYY....YYY...",
        "...ccc....ccc...",
    ]), {"Y": ("Y", "Y", "y"), "c": ("J", "j", "3")}, {}),
    "metal_sheets": item(pad(7, [
        "...TTTTTTTTTT...",
        "...TTTTTTTTTT...",
        "...TTTTTTTTTT...",
        "...TTTTTTTTTT...",
        "...SSSSSSSSSS...",
        "...ssssssssss...",
        "...SSSSSSSSSS...",
    ]), {"T": ("d", "J", "J")}, {"S": "4", "s": "2"}),
    "glass_sheet": item(pad(7, [
        "......GGGGGGGG..",
        ".....GwGGGGGG...",
        "....GGGwGGGG....",
        "...GGGGGwGG.....",
        "..GGGGGGGG......",
        "..SSSSSSSS......",
    ]), {"G": ("w", "E", "E")}, {"w": "d", "S": "N"}),
    # medical / science
    "syringe": item(pad(9, [
        "..P..BBBBBB.....",
        "..PPPBRRRRBSSSS.",
        "..P..BBBBBB.....",
    ]), {"B": WHITE, "P": GREY}, {"R": "R", "S": "J"}),
    "pill_bottle": item(pad(5, [
        ".....CCCCCC.....",
        ".....CCCCCC.....",
        "....BBBBBBBB....",
        "....BBBBBBBB....",
        "....BLLLLLLB....",
        "....BLLLLLLB....",
        "....BBBBBBBB....",
        "....BBBBBBBB....",
        "....BBBBBBBB....",
    ]), {"C": WHITE, "B": ("q", "q", "O")}, {"L": "d"}),
    "bandage": item(pad(8, [
        "...WWWW.........",
        "..WWWWWW........",
        "..WWaaWWTTTTTT..",
        "..WWWWWWTGTTTT..",
        "...WWWW.........",
    ]), {"W": WHITE, "T": ("d", "b", "b")}, {"a": "a", "G": "G"}),
    "beaker": item(pad(6, [
        "...GGGGGGGGGG...",
        "....GwGGGGGG....",
        "....GwGGGGGG....",
        "....GLLLLLLG....",
        "....GLLLLLLG....",
        "....GLlLLLLG....",
        "....GGGGGGGG....",
    ]), {"G": ("w", "w", "E")}, {"L": "G", "l": "w", "w": "d"}),
    # security
    "handcuffs": item(pad(8, [
        "..RRRR....RRRR..",
        ".RR__RR..RR__RR.",
        ".R____RJJR____R.",
        ".RR__RR..RR__RR.",
        "..RRRR....RRRR..",
    ]), {"R": GREY}, {"J": "J"}),
    "stun_baton": item(pad(9, [
        "...GGeGBBBBBBTT.",
        "...GGGGBBBBBBTT.",
    ]), {"G": ("3", "2", "1"), "B": DARK, "T": ("Y", "Y", "y")}, {"e": "E"}),
    "radio": item(pad(4, [
        "...........A....",
        "...........A....",
        "...........A....",
        "....BBBBBBBB....",
        "....BkkkkkkB....",
        "....BEEEEEEB....",
        "....BBBBBBBB....",
        "....BkBkBkBB....",
        "....BBkBkBkB....",
        "....BBBBqBBB....",
    ]), {"B": DARK, "A": ("J", "4", "4")}, {"k": "k", "E": "E", "q": "q"}),
    # service / janitorial
    "mop": item(pad(8, [
        "...........SSS..",
        "..........MSSSS.",
        ".HHHHHHHHHMSSSSS",
        "..........MSSSS.",
        "...........S.S.S",
    ]), {"H": GREY, "S": ("d", "b", "a")}, {"M": "N"}),
    "bucket": item(pad(5, [
        ".....HHHHHH.....",
        "....H______H....",
        "...BBBBBBBBBB...",
        "...BWWEWWWWWB...",
        "...BBBBBBBBBB...",
        "....BBBBBBBB....",
        "....BBBBBBBB....",
        "....BBBBBBBB....",
        ".....BBBBBB.....",
    ]), {"B": ("Y", "Y", "y"), "H": GREY}, {"W": "N", "E": "E"}),
    "spray_bottle": item(pad(4, [
        "......HHHHH.....",
        "......HHHHHN....",
        ".......HHT......",
        "......BBBB......",
        ".....BBBBBB.....",
        ".....BLLLLB.....",
        ".....BLLLLB.....",
        ".....BBBBBB.....",
        ".....BBBBBB.....",
        ".....BBBBBB.....",
    ]), {"H": DARK, "B": ("G", "G", "g")}, {"N": "k", "T": "4", "L": "d"}),
    "soap": item(pad(6, [
        "...........ww...",
        "...........ww...",
        "....SSSSSSSS....",
        "...SSSSSSSSSS...",
        "...SSSddSSSSS...",
        "...SSSSSSSSSS...",
        "....SSSSSSSS....",
    ]), {"S": ("p", "p", "R"), "w": ("w", "w", "E")}, {"d": "d"}),
    "meal_tray": item(pad(6, [
        "..TTTTTTTTTTTT..",
        "..TGGGTqqqTttT..",
        "..TGgGTqOqTttT..",
        "..TTTTTTTTTTTT..",
        "..ThhhhhhhhhhT..",
        "..ThOhhhOhhhhT..",
        "..TTTTTTTTTTTT..",
    ]), {"T": ("J", "J", "4")}, {"G": "G", "g": "g", "q": "q", "O": "O", "t": "t", "h": "h"}),
    # supply / admin
    "paper": item(pad(5, [
        "....PPPPPPP.....",
        "....PaaaaPPF....",
        "....PPPPPPPP....",
        "....PaaaaaaP....",
        "....PPPPPPPP....",
        "....PaaaaaPP....",
        "....PPPPPPPP....",
        "....PaaaPPPP....",
        "....PPPPPPPP....",
    ]), {"P": WHITE}, {"a": "a", "F": "b"}),
    "pen": item(pad(9, [
        "....JJJ.........",
        "...NNNNNNNNdTk..",
        "...NNNNNNNNdT...",
    ]), {"N": ("E", "N", "n")}, {"J": "J", "d": "d", "T": "J", "k": "k"}),
    "fuel_canister": item(pad(3, [
        ".......VV.......",
        "......VVVV......",
        ".....CCCCCC.....",
        "....CCCCCCCC....",
        "....CCCCCCCC....",
        "....YYkkYYkk....",
        "....CCCCCCCC....",
        "....CCCCCCCC....",
        "....CCCCCCCC....",
        "....CCCCCCCC....",
        ".....CCCCCC.....",
    ]), {"C": WOOD, "V": GREY}, {"Y": "Y", "k": "k"}),
    # EVA / emergency
    "eva_helmet": item(pad(3, [
        ".....HHHHHH.....",
        "....HHHHHHHH....",
        "...HHHHHHHHHH...",
        "...HHHVVVVVHH...",
        "...HHVwVVVVHH...",
        "...HHVVVVVVHH...",
        "...HHHVVVVHHH...",
        "....HHHHHHHH....",
        "....RRRRRRRR....",
    ]), {"H": ("d", "b", "a"), "R": GREY}, {"V": "n", "w": "E"}),
    "magboots": item(pad(7, [
        "...BBB....BBB...",
        "...BBB....BBB...",
        "...BBB....BBB...",
        "...BBBBB..BBBBB.",
        "...SSSSS..SSSSS.",
        "...YYYYY..YYYYY.",
    ]), {"B": DARK, "S": ("3", "1", "1")}, {"Y": "Y"}),
    "fire_axe": item(pad(6, [
        "..........RRRR..",
        "..........RRRRR.",
        "..........RRRRR.",
        "..HHHHHHHHMMMM..",
        "..HHHHHHHHMMMM..",
        "..........RR....",
        "..........R.....",
    ]), {"R": RED, "H": WOOD, "M": GREY}, {}),
}

TILES = {
    "wall": WALL,
    "floor": FLOOR,
    "door_closed": DOOR_CLOSED,
    "door_open": DOOR_OPEN,
    "airlock_sealed": airlock(True),
    "airlock_open": airlock(False),
    "machine": with_drop_shadow(FLOOR, MACHINE_TOP),
    "storage": overlay(FLOOR, STORAGE_TOP),
    "cable": overlay(FLOOR, CABLE_TOP),
    "window": WINDOW,
    "bunk": with_drop_shadow(FLOOR, BUNK_TOP),
    "table": with_drop_shadow(FLOOR, TABLE_TOP),
    "locker": with_drop_shadow(FLOOR, LOCKER_TOP),
    "hydroponics": with_drop_shadow(FLOOR, HYDRO_TOP),
    "vent": overlay(FLOOR, VENT_TOP),
    "pipe": overlay(FLOOR, PIPE_TOP),
    "helm": with_drop_shadow(FLOOR, HELM_TOP),
}
ENTITIES = {
    "player": (PLAYER, 16, 24),
    "crew": (CREW, 16, 24),
    "crew_engineer": (ENGINEER, 16, 24),
    "crew_quartermaster": (QUARTERMASTER, 16, 24),
    "item": (CRATE, 16, 16),
    "reactor": (reactor(), 32, 32),
    "items/wrench": (WRENCH, 16, 16),
    "items/ration": (RATION, 16, 16),
    "items/battery": (BATTERY, 16, 16),
    "crew_medic": (MEDIC, 16, 24),
    "items/medkit": (MEDKIT, 16, 16),
    "items/oxygen_tank": (OXYGEN_TANK, 16, 16),
    "items/extinguisher": (EXTINGUISHER, 16, 16),
    "cyborg": (CYBORG, 16, 24),
    "cyborg_utility": (CYBORG_UTILITY, 16, 24),
    "cyborg_drone": (CYBORG_DRONE, 16, 24),
    "items/toolbox": (TOOLBOX, 16, 16),
    "items/flashlight": (FLASHLIGHT, 16, 16),
    "items/keycard": (KEYCARD, 16, 16),
    "items/circuit_board": (CIRCUIT_BOARD, 16, 16),
    "items/duct_tape": (DUCT_TAPE, 16, 16),
    "items/mug": (MUG, 16, 16),
    "items/data_disk": (DATA_DISK, 16, 16),
    "items/gas_mask": (GAS_MASK, 16, 16),
    "items/scrap_metal": (SCRAP_METAL, 16, 16),
    "items/screwdriver": (SCREWDRIVER, 16, 16),
}
ENTITIES.update({f"items/{k}": (v, 16, 16) for k, v in DEPT_ITEMS.items()})


def build() -> dict[str, Image.Image]:
    imgs: dict[str, Image.Image] = {}
    for name, rows in TILES.items():
        imgs[f"tiles/{name}.png"] = grid_to_img(rows, 16, 16, opaque=True)
    for name, (rows, w, h) in ENTITIES.items():
        imgs[f"entities/{name}.png"] = grid_to_img(rows, w, h, opaque=False)
    for rel, img in imgs.items():
        path = os.path.join(OUT, rel.replace("/", os.sep))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        img.save(path, format="PNG", optimize=True)
    return imgs


def font(size):
    try:
        return ImageFont.load_default(size=size)
    except TypeError:
        return ImageFont.load_default()


def preview(imgs: dict[str, Image.Image]) -> None:
    S = 4
    BG = (128, 128, 128, 255)
    f = font(14)
    ft = font(18)
    sheet = Image.new("RGBA", (1180, 4400), BG)
    d = ImageDraw.Draw(sheet)

    def put(img, x, y, scale=S):
        sheet.alpha_composite(img.resize((img.width * scale, img.height * scale), Image.NEAREST), (x, y))

    d.text((16, 10), "Starstrata sprite pack - all sprites at 4x (nearest)", fill=(255, 255, 255, 255), font=ft)
    # sprite grid
    names = list(imgs)
    x, y, rowh = 16, 44, 0
    for n in names:
        img = imgs[n]
        cw = max(img.width * S, 175)
        if x + cw > sheet.width - 16:
            x, y = 16, y + rowh + 30
            rowh = 0
        put(img, x, y)
        d.text((x, y + img.height * S + 4), n, fill=(255, 255, 255, 255), font=f)
        rowh = max(rowh, img.height * S)
        x += cw + 14
    y += rowh + 40

    # mirrored characters (left-facing, as the game draws them)
    d.text((16, y), "Characters mirrored (walking left):", fill=(255, 255, 255, 255), font=f)
    y += 22
    x = 16
    for n in ("player", "crew", "crew_engineer", "crew_quartermaster"):
        put(imgs[f"entities/{n}.png"].transpose(Image.FLIP_LEFT_RIGHT), x, y)
        x += 90
    # 1:1 strip
    d.text((420, y - 22), "Actual size (1x):", fill=(255, 255, 255, 255), font=f)
    xx, yy = 420, y
    for n in imgs:
        if xx + imgs[n].width > sheet.width - 16:
            xx, yy = 420, yy + 36
        sheet.alpha_composite(imgs[n], (xx, yy))
        xx += imgs[n].width + 4
    y += 24 * S + 30

    # mock room: 9x6 tiles (6x4 floor interior, right wall 2 thick)
    T = {k.split("/")[1][:-4]: v for k, v in imgs.items() if k.startswith("tiles/")}
    W_, F_, D_, Do, Al, S_, C_, M_ = "W", "F", "D", "O", "A", "S", "C", "M"
    layout = [
        "WWWDWWWWW",
        "WSSSSFFWW",
        "OFFFFFMAW",
        "WCCCCCCWW",
        "WFFFFFFWW",
        "WWWWWWWWW",
    ]
    key = {"W": "wall", "F": "floor", "D": "door_closed", "O": "door_open", "A": "airlock_sealed",
           "S": "storage", "C": "cable", "M": "machine"}
    room = Image.new("RGBA", (9 * 16, 6 * 16), (0, 0, 0, 255))
    for ty, r in enumerate(layout):
        for tx, ch in enumerate(r):
            room.alpha_composite(T[key[ch]], (tx * 16, ty * 16))
    ent = imgs
    room.alpha_composite(ent["entities/items/wrench.png"], (5 * 16, 4 * 16))
    room.alpha_composite(ent["entities/items/ration.png"], (1 * 16, 2 * 16))
    room.alpha_composite(ent["entities/items/battery.png"], (2 * 16, 4 * 16))
    room.alpha_composite(ent["entities/item.png"], (5 * 16, 1 * 16))
    for name, tx, ty in (("crew_quartermaster", 4, 2), ("crew_engineer", 6, 3), ("player", 2, 3),
                         ("crew", 4, 4)):
        room.alpha_composite(ent[f"entities/{name}.png"], (tx * 16, ty * 16 + 16 - 24))
    d.text((16, y), "Mock room (4x): walls, doors, airlock, shelf row, cable run, machine, cast", fill=(255, 255, 255, 255), font=f)
    put(room, 16, y + 22)
    # same room at 1x and 2x
    d.text((16 + 9 * 16 * S + 24, y), "1x / 2x", fill=(255, 255, 255, 255), font=f)
    put(room, 16 + 9 * 16 * S + 24, y + 22, 1)
    put(room, 16 + 9 * 16 * S + 24, y + 22 + 6 * 16 + 12, 2)
    y += 22 + 6 * 16 * S + 20

    # second mock room: quarters / hydroponics (expansion set)
    layout2 = [
        "WWWNNWWWW",
        "WBTFFHHHW",
        "WBFFFFFLW",
        "WPPPPPPPW",
        "WFFVFFFLW",
        "WWWWWWWWW",
    ]
    key.update({"N": "window", "B": "bunk", "T": "table", "H": "hydroponics", "L": "locker",
                "P": "pipe", "V": "vent"})
    room2 = Image.new("RGBA", (9 * 16, 6 * 16), (0, 0, 0, 255))
    for ty, r in enumerate(layout2):
        for tx, ch in enumerate(r):
            room2.alpha_composite(T[key[ch]], (tx * 16, ty * 16))
    room2.alpha_composite(ent["entities/items/medkit.png"], (2 * 16, 2 * 16))
    room2.alpha_composite(ent["entities/items/oxygen_tank.png"], (5 * 16, 4 * 16))
    room2.alpha_composite(ent["entities/items/extinguisher.png"], (6 * 16, 2 * 16))
    room2.alpha_composite(ent["entities/items/toolbox.png"], (1 * 16, 4 * 16))
    room2.alpha_composite(ent["entities/items/mug.png"], (4 * 16, 2 * 16))
    for name, tx, ty in (("crew_medic", 3, 2), ("crew", 5, 2), ("cyborg_drone", 3, 3),
                         ("cyborg", 4, 4), ("cyborg_utility", 6, 4), ("player", 2, 4)):
        room2.alpha_composite(ent[f"entities/{name}.png"], (tx * 16, ty * 16 + 16 - 24))
    d.text((16, y), "Mock room 2 (4x): window, bunks, table, hydroponics, lockers, pipe run, vent, medic",
           fill=(255, 255, 255, 255), font=f)
    put(room2, 16, y + 22)
    d.text((16 + 9 * 16 * S + 24, y), "1x / 2x", fill=(255, 255, 255, 255), font=f)
    put(room2, 16 + 9 * 16 * S + 24, y + 22, 1)
    put(room2, 16 + 9 * 16 * S + 24, y + 22 + 6 * 16 + 12, 2)
    y += 22 + 6 * 16 * S + 20

    # reactor on floor + tiling tests
    pad = Image.new("RGBA", (4 * 16, 3 * 16))
    for ty in range(3):
        for tx in range(4):
            pad.alpha_composite(T["wall" if (tx in (0, 1) and ty == 0) else "floor"], (tx * 16, ty * 16))
    pad.alpha_composite(ent["entities/reactor.png"], (16, 16 + 16 - 32))
    sheet = sheet.crop((0, 0, sheet.width, y + 3 * 16 * S + 40))
    d = ImageDraw.Draw(sheet)
    d.text((16, y), "Reactor in place (2x2 tiles, 4x)", fill=(255, 255, 255, 255), font=f)
    put(pad, 16, y + 22)
    tile_test = Image.new("RGBA", (6 * 16, 3 * 16))
    for ty in range(3):
        for tx in range(6):
            name = "wall" if tx < 2 else ("floor" if tx < 4 else ("storage" if ty == 0 else "cable" if ty == 1 else "floor"))
            tile_test.alpha_composite(T[name], (tx * 16, ty * 16))
    d.text((16 + 4 * 16 * S + 30, y), "Tiling: wall block, floor, storage row, cable run", fill=(255, 255, 255, 255), font=f)
    put(tile_test, 16 + 4 * 16 * S + 30, y + 22)
    sheet.save(os.path.join(HERE, "preview.png"))


def palette_txt() -> None:
    used = set()
    for rows in list(TILES.values()) + [v[0] for v in ENTITIES.values()]:
        for r in rows:
            used.update(c for c in r if c != ".")
    lines = ["Starstrata sprite pack palette", f"{len(used)} colours (alpha is 0 or 255 only)", ""]
    for k, (desc, hx) in PAL.items():
        if k in used:
            lines.append(f"#{hx.upper()}  {desc}")
    with open(os.path.join(HERE, "PALETTE.txt"), "w", encoding="utf-8") as fh:
        fh.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    imgs = build()
    preview(imgs)
    palette_txt()
    print("wrote", len(imgs), "sprites")
