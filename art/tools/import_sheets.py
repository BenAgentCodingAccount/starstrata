"""Turn Gemini's sprite sheets into the game's sprite files.

Gemini draws each sheet of `art/batch3/manifest.json` as one picture: a
4 x 4 grid of cells, each sprite at 8x size on a flat magenta background,
no grid lines. This script:

1. scales the sheet to exactly (4 * 32 * 8) px square, so cells line up;
2. cuts each cell and shrinks it to 32 x 32: a block is drawn when enough
   of it is (so thin lines survive), in the mean of its commonest colour
   (so JPEG noise and soft edges vanish); magenta and the pink haze round
   glow lines are background, fully transparent, the rest fully opaque:
   alpha is 0 or 255 only, as the game requires;
3. sets a tile Gemini drew on its own floor on the game's floor tile
   (`--floor`): the floor is what joins the cell's edge through
   floor-coloured pixels, so it stops at the sprite's outline;
   moves each glow mask (a `glow` cell, after its sprite) by up to a few
   pixels to line up with its sprite's lit parts, and cuts it to them;
4. snaps colours to a palette when `--palette` is given;
5. checks each kind: tiles must be fully opaque, sprites and glow masks
   must have a transparent background;
6. writes each file to its path under `--out` (default `assets/sprites`),
   and a 4x preview of the whole batch to `art/batch3/preview.png`.

A cell marked `despill` also loses the magenta cast of its soft edges.
A cell marked `empty` holds a place in the grid and is skipped.

Usage (sheets named after the manifest, e.g. sheet1_medbay_machines.png):

    python -I art/tools/import_sheets.py art/batch3/manifest.json <sheet dir>
        [--out assets/sprites] [--palette art/sprite_set_v2/PALETTE.txt]
        [--only sheet1_medbay_machines]

Exit status 1 when any file fails a check; nothing is written for it.
"""

import argparse
import json
import sys
from collections import Counter
from pathlib import Path

from PIL import Image, ImageDraw

MAGENTA = (255, 0, 255)

# How much of a block must be drawn for it to count, by kind: glow lines
# are thin, so a glow block counts with less.
COVERAGE = {"tile": 0.3, "sprite": 0.3, "glow": 0.15}

# How far (in sprite pixels) a glow mask may be moved to line up with its
# sprite: Gemini draws the mask in its own cell, near but not exactly
# where the sprite's lit parts are.
ALIGN_REACH = 3

BG, FLOOR, FG = 0, 1, 2


def is_background(rgb):
    """Magenta, or the pink haze where a glow line meets it: strong red
    and blue with little green."""
    r, g, b = rgb[:3]
    if r > 120 and b > 120 and g < 0.6 * min(r, b):
        return True
    # Darker or paler purples where magenta blends into an edge.
    return min(r, b) > 70 and r > 1.3 * g and b > 1.3 * g


def is_floor(rgb):
    """Gemini's beige floor plating, its seams and the soft shadows on it
    (low-saturation warm greys); never the cool greys and dark outlines
    sprites are drawn with."""
    r, g, b = rgb[:3]
    return 110 <= r <= 242 and r >= g - 6 and g >= b - 4 and 6 <= r - b <= 70


def classify(cell, floor):
    """Each pixel of a cell as BG, FLOOR or FG. When `floor` is set, the
    floor is what joins the cell's border through floor-coloured pixels
    (it stops at the sprite's dark outline)."""
    w, h = cell.size
    px = cell.load()
    kinds = [[BG if is_background(px[x, y]) else FG for x in range(w)] for y in range(h)]
    if not floor:
        return kinds
    todo = [(x, y) for x in range(w) for y in (0, h - 1)]
    todo += [(x, y) for y in range(h) for x in (0, w - 1)]
    while todo:
        x, y = todo.pop()
        if kinds[y][x] != FG or not is_floor(px[x, y]):
            continue
        kinds[y][x] = FLOOR
        for nx, ny in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
            if 0 <= nx < w and 0 <= ny < h:
                todo.append((nx, ny))
    return kinds


def block_colour(px, kinds, x0, y0, scale, coverage):
    """The colour of one scale x scale block, or None when too little of it
    is drawn: the mean of its drawn pixels in their most common colour bin
    (so JPEG noise and soft edges average out)."""
    bins = {}
    drawn = 0
    for y in range(y0, y0 + scale):
        for x in range(x0, x0 + scale):
            if kinds[y][x] != FG:
                continue
            drawn += 1
            rgb = px[x, y][:3]
            key = tuple(c >> 5 for c in rgb)
            bins.setdefault(key, []).append(rgb)
    if drawn < coverage * scale * scale:
        return None
    best = max(bins.values(), key=len)
    return tuple(sum(c[i] for c in best) // len(best) for i in range(3))


def shrink(cell, size, scale, kind, floor_tile):
    """The cell at `size` px, and which of its pixels are drawn. A tile
    drawn on Gemini's floor is set on `floor_tile` instead."""
    floor = kind == "tile" and floor_tile is not None
    kinds = classify(cell, floor)
    px = cell.load()
    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    drawn = [[False] * size for _ in range(size)]
    floored = 0
    for y in range(size):
        for x in range(size):
            rgb = block_colour(px, kinds, x * scale, y * scale, scale, COVERAGE[kind])
            if rgb is not None:
                out.putpixel((x, y), rgb + (255,))
                drawn[y][x] = True
            elif floor:
                floored += 1
    if floor and floored:
        under = floor_tile.copy()
        under.alpha_composite(out)
        out = under
    elif kind == "tile":
        # Not on a floor (plating such as a roof): the cell is the tile.
        for y in range(size):
            for x in range(size):
                if not drawn[y][x]:
                    rgb = block_colour(px, [[FG] * len(kinds[0]) for _ in kinds],
                                       x * scale, y * scale, scale, 0)
                    out.putpixel((x, y), rgb + (255,))
    return out, drawn


def align(glow, sprite, drawn):
    """`glow` moved by up to ALIGN_REACH pixels to lie best on `sprite`'s
    drawn pixels of a like colour, and cut to them."""
    size = glow.width
    lit = [(x, y, glow.getpixel((x, y))) for y in range(size) for x in range(size)
           if glow.getpixel((x, y))[3]]
    if not lit:
        return glow

    def score(dx, dy):
        total = 0.0
        for x, y, c in lit:
            sx, sy = x + dx, y + dy
            if not (0 <= sx < size and 0 <= sy < size and drawn[sy][sx]):
                total -= 1
                continue
            s = sprite.getpixel((sx, sy))
            near = sum((a - b) ** 2 for a, b in zip(c[:3], s[:3])) ** 0.5
            total += 1 if near < 120 else 0.3
        return total

    reach = range(-ALIGN_REACH, ALIGN_REACH + 1)
    dx, dy = max(((dx, dy) for dy in reach for dx in reach),
                 key=lambda d: (score(*d), -abs(d[0]) - abs(d[1])))
    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    for x, y, c in lit:
        sx, sy = x + dx, y + dy
        if 0 <= sx < size and 0 <= sy < size and drawn[sy][sx]:
            out.putpixel((sx, sy), c)
    return out


def load_palette(path):
    colours = []
    for line in Path(path).read_text(encoding="utf8").splitlines():
        line = line.strip()
        if line.startswith("#") and len(line) >= 7:
            colours.append(tuple(int(line[i:i + 2], 16) for i in (1, 3, 5)))
    return colours


def snap(img, palette):
    def nearest(rgb):
        return min(palette, key=lambda p: sum((a - b) ** 2 for a, b in zip(rgb, p)))
    cache = {}
    for y in range(img.height):
        for x in range(img.width):
            r, g, b, a = img.getpixel((x, y))
            if a:
                rgb = cache.setdefault((r, g, b), nearest((r, g, b)))
                img.putpixel((x, y), rgb + (255,))
    return img


def check(img, kind):
    """What is wrong with a finished sprite of `kind`, or None."""
    alphas = {img.getpixel((x, y))[3] for y in range(img.height) for x in range(img.width)}
    if kind == "tile" and alphas != {255}:
        return "a tile must be fully opaque (magenta found inside it)"
    if kind in ("sprite", "glow") and 0 not in alphas:
        return "no transparent background (no magenta found)"
    if kind == "sprite" and alphas == {0}:
        return "empty: nothing drawn"
    return None


def despill(img):
    """Take the magenta cast off the pixels where a soft dark edge blended
    into the background: red and blue come down to just over the green.
    Only for cells marked `despill`, which have no purple of their own."""
    for y in range(img.height):
        for x in range(img.width):
            r, g, b, a = img.getpixel((x, y))
            if a:
                img.putpixel((x, y), (min(r, g + 8), g, min(b, g + 2), a))
    return img


def place(sprite, entry):
    """The sprite on its own canvas: an entry with `canvas` [w, h] and `at`
    [x, y] (a held or worn picture, the part of a 32 x 48 character the
    cell shows) is set on a clear canvas that size; others stay as cut."""
    if "canvas" not in entry:
        return sprite
    canvas = Image.new("RGBA", tuple(entry["canvas"]), (0, 0, 0, 0))
    canvas.paste(sprite, tuple(entry.get("at", (0, 0))))
    return canvas


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("manifest")
    ap.add_argument("sheets", help="folder of sheet PNGs named <sheet name>.png")
    ap.add_argument("--out", default="assets/sprites")
    ap.add_argument("--palette")
    ap.add_argument("--only", action="append", help="sheet name(s) to import")
    ap.add_argument("--floor", default="assets/sprites/tiles/floor.png",
                    help="the floor tile set under tiles Gemini drew on its own floor")
    args = ap.parse_args()

    manifest = json.loads(Path(args.manifest).read_text(encoding="utf8"))
    scale, size = manifest["scale"], manifest["cell"]
    cols, rows = manifest["grid"]
    palette = load_palette(args.palette) if args.palette else None
    floor_tile = Image.open(args.floor).convert("RGBA") if args.floor else None
    cell_px = size * scale
    done, failed = [], []
    for sheet in manifest["sheets"]:
        if args.only and sheet["name"] not in args.only:
            continue
        src = Path(args.sheets) / f"{sheet['name']}.png"
        if not src.exists():
            print(f"skip {sheet['name']}: {src} not found")
            continue
        img = Image.open(src).convert("RGB").resize(
            (cols * cell_px, rows * cell_px), Image.NEAREST)
        # The last sprite or tile, which a glow mask after it belongs to.
        owner = None
        for i, entry in enumerate(sheet["cells"]):
            if entry.get("empty"):
                continue
            cx, cy = (i % cols) * cell_px, (i // cols) * cell_px
            cell = img.crop((cx, cy, cx + cell_px, cy + cell_px))
            kind = entry["kind"]
            sprite, drawn = shrink(cell, size, scale, kind, floor_tile)
            if kind == "glow" and owner is not None:
                sprite = align(sprite, *owner)
            elif kind != "glow":
                owner = (sprite, drawn)
            if entry.get("despill"):
                sprite = despill(sprite)
            if palette and kind != "glow":
                sprite = snap(sprite, palette)
            problem = check(sprite, entry["kind"])
            if problem:
                failed.append((entry["path"], problem))
                continue
            sprite = place(sprite, entry)
            dest = Path(args.out) / entry["path"]
            dest.parent.mkdir(parents=True, exist_ok=True)
            sprite.save(dest)
            done.append((entry["path"], sprite))
            for copy in entry.get("copies", []):
                out = sprite.transpose(Image.FLIP_LEFT_RIGHT) if copy.get("mirror") else sprite
                dest = Path(args.out) / copy["path"]
                out.save(dest)
                done.append((copy["path"], out))
    preview(done, Path(args.manifest).parent / "preview.png")
    for path, problem in failed:
        print(f"FAIL {path}: {problem}")
    print(f"{len(done)} written, {len(failed)} failed")
    return 1 if failed else 0


def preview(done, dest, zoom=4, per_row=8):
    """Every imported sprite at `zoom`, labelled, on a dark checker."""
    if not done:
        return
    cell = 32 * zoom
    label = 14
    rows = (len(done) + per_row - 1) // per_row
    sheet = Image.new("RGB", (per_row * cell, rows * (cell + label)), (40, 40, 52))
    draw = ImageDraw.Draw(sheet)
    for i, (path, sprite) in enumerate(done):
        x, y = (i % per_row) * cell, (i // per_row) * (cell + label)
        big = sprite.resize((cell, cell), Image.NEAREST)
        sheet.paste(big, (x, y), big)
        draw.text((x + 2, y + cell), Path(path).stem[:20], fill=(220, 220, 220))
    sheet.save(dest)


if __name__ == "__main__":
    sys.exit(main())
