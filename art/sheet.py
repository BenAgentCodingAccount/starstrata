"""Contact sheets of the game's pictures, to judge them side by side.

    python art/sheet.py OUT.png [--from FOLDER] [--scale 3] [--on floor|dark|light] PATTERN...

PATTERN is a glob under `assets/sprites/`: `"entities/items/*.png"`. Needs
Pillow.
"""
import argparse
from pathlib import Path

from PIL import Image, ImageDraw

SPRITES = Path(__file__).parent.parent / "assets" / "sprites"
GROUNDS = {"dark": (24, 26, 34, 255), "light": (150, 154, 164, 255)}


def sheet(files, scale, ground, columns=14):
    pictures = [(f.stem, Image.open(f).convert("RGBA")) for f in files]
    cell = max(p.width for _, p in pictures) * scale + 8
    tall = max(p.height for _, p in pictures) * scale + 18
    rows = -(-len(pictures) // columns)
    out = Image.new("RGBA", (cell * columns, tall * rows), GROUNDS.get(ground, GROUNDS["dark"]))
    text = ImageDraw.Draw(out)
    floor = Image.open(SPRITES / "tiles" / "floor.png").convert("RGBA") if ground == "floor" else None
    for i, (name, picture) in enumerate(pictures):
        x, y = i % columns * cell + 4, i // columns * tall + 2
        if floor:
            under = Image.new("RGBA", picture.size)
            for fx in range(0, picture.width, floor.width):
                for fy in range(0, picture.height, floor.height):
                    under.paste(floor, (fx, fy))
            picture = Image.alpha_composite(under, picture)
        out.alpha_composite(picture.resize((picture.width * scale, picture.height * scale), Image.NEAREST), (x, y))
        text.text((x, y + picture.height * scale), name[: cell // 6], fill=(255, 255, 255))
    return out.convert("RGB")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("out", type=Path)
    args.add_argument("patterns", nargs="+")
    args.add_argument("--from", dest="root", type=Path, default=SPRITES)
    args.add_argument("--scale", type=int, default=3)
    args.add_argument("--on", choices=["floor", "dark", "light"], default="light")
    args = args.parse_args()
    files = [f for p in args.patterns for f in sorted(args.root.glob(p)) if not f.stem.endswith("_glow")]
    sheet(files, args.scale, args.on).save(args.out)
    print(f"{len(files)} pictures")


if __name__ == "__main__":
    main()
