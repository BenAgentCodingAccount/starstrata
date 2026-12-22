"""Split the laser turret's picture into its base and its turning head.

The whole turret (`tiles/laser_turret_e.png`) stays the picture of its
blueprint. A built one is drawn as the base with the head over it, turned to
where it aims (`src/render/turret_heads.rs`). The head points east and turns
about the middle of the picture. Run from the repository's root.
"""

from PIL import Image

TILES = "assets/sprites/tiles/"
HEAD = "assets/sprites/entities/effects/laser_turret_head.png"
EDGE, RING, PLATE = (26, 26, 34, 255), (68, 70, 84, 255), (92, 94, 108, 255)
# How far left the ring reaches on each row of its upper half, from row 5.
RING_LEFT = [13, 11, 9, 8, 7, 7, 6, 6, 5, 5, 5]


def in_head(x, y):
    body = 8 <= x <= 19 and 9 <= y <= 22
    counterweight = 5 <= x <= 8 and 12 <= y <= 19
    barrels = 19 <= x <= 29 and (10 <= y <= 14 or 17 <= y <= 21)
    return body and not (x == 19 and y in (9, 22)) or counterweight or barrels


def in_ring(x, y):
    row = min(y, 31 - y) - 5
    return row >= 0 and RING_LEFT[row] <= x <= 31 - RING_LEFT[row]


whole = Image.open(TILES + "laser_turret_e.png").convert("RGBA")
south = Image.open(TILES + "laser_turret_s.png").convert("RGBA")
head = Image.new("RGBA", whole.size)
base = Image.new("RGBA", whole.size)
for y in range(32):
    for x in range(32):
        pixel = whole.getpixel((x, y))
        if in_head(x, y):
            head.putpixel((x, y), pixel)
        if in_ring(x, y):
            near = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
            pixel = RING if all(in_ring(*n) for n in near) else EDGE
        elif 1 < x < 30 and 5 <= y <= 26:
            pixel = PLATE
        elif x in (0, 1, 30, 31):
            # The barrels reach over the plate's rim.
            pixel = south.getpixel((x, y))
        base.putpixel((x, y), pixel)
head.save(HEAD)
base.save(TILES + "laser_turret_base_s.png")
