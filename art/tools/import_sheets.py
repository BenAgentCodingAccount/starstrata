"""Turn Gemini's sprite sheets into the game's sprite files.

Gemini draws each sheet of `art/batch3/manifest.json` as one picture: a
4 x 4 grid of cells, each sprite at 8x size on a flat magenta background,
no grid lines. This script:

1. scales the sheet to exactly (4 * 32 * 8) px square, so cells line up;
2. cuts each cell and shrinks it to 32 x 32 by taking the most common
   colour of every 8 x 8 block (so soft edges and noise vanish);
3. makes magenta (and near-magenta) fully transparent, everything else
   fully opaque: alpha is 0 or 255 only, as the game requires;
4. snaps colours to a palette when `--palette` is given;
5. checks each kind: tiles must be fully opaque, sprites and glow masks
   must have a transparent background;
6. writes each file to its path under `--out` (default `assets/sprites`),
   and a 4x preview of the whole batch to `art/batch3/preview.png`.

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


def is_background(rgb, tolerance=90):
    """Near enough to magenta: strong red and blue, weak green."""
    r, g, b = rgb[:3]
    return r > 255 - tolerance and b > 255 - tolerance and g < tolerance


def block_colour(cell, x0, y0, scale):
    """The most common colour of one scale x scale block (background wins
    a tie, so sprite edges don't grow)."""
    counts = Counter()
    for y in range(y0, y0 + scale):
        for x in range(x0, x0 + scale):
            rgb = cell.getpixel((x, y))[:3]
            counts[MAGENTA if is_background(rgb) else rgb] += 1
    (best, n), = counts.most_common(1)
    if best != MAGENTA and counts[MAGENTA] >= n:
        return MAGENTA
    return best


def shrink(cell, size, scale):
    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    for y in range(size):
        for x in range(size):
            rgb = block_colour(cell, x * scale, y * scale, scale)
            if rgb != MAGENTA:
                out.putpixel((x, y), rgb + (255,))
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


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("manifest")
    ap.add_argument("sheets", help="folder of sheet PNGs named <sheet name>.png")
    ap.add_argument("--out", default="assets/sprites")
    ap.add_argument("--palette")
    ap.add_argument("--only", action="append", help="sheet name(s) to import")
    args = ap.parse_args()

    manifest = json.loads(Path(args.manifest).read_text(encoding="utf8"))
    scale, size = manifest["scale"], manifest["cell"]
    cols, rows = manifest["grid"]
    palette = load_palette(args.palette) if args.palette else None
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
        for i, entry in enumerate(sheet["cells"]):
            cx, cy = (i % cols) * cell_px, (i // cols) * cell_px
            cell = img.crop((cx, cy, cx + cell_px, cy + cell_px))
            sprite = shrink(cell, size, scale)
            if palette and entry["kind"] != "glow":
                sprite = snap(sprite, palette)
            problem = check(sprite, entry["kind"])
            if problem:
                failed.append((entry["path"], problem))
                continue
            dest = Path(args.out) / entry["path"]
            dest.parent.mkdir(parents=True, exist_ok=True)
            sprite.save(dest)
            done.append((entry["path"], sprite))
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
