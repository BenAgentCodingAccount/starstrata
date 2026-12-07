# Art prompt: Starstrata z-level sprites (32 px per tile)

The art for multi-level grids (`docs/design/z-levels.md`): open-space
ledges, stairs, ramps, ladders and the cable riser, 25 sprites in all.

The prompt comes in **two parts, each a complete message on its own**, so a
chat that cuts long messages short loses nothing:

- **Part 1:** the 15 open-space ledges.
- **Part 2:** the other 10 sprites (stairs, ramps, ladders, cable riser),
  `PALETTE_ADDITIONS.txt`, `preview.png` and the zip.

Send Part 1, then Part 2 in the same chat. Attach
`assets/sprites/tiles/floor.png`, `wall.png`, `subfloor.png`,
`cable/cable_ew.png` and `art/sprite_set_v2/PALETTE.txt` to each part.

If the agent has already delivered Part 1, send only Part 2.

---

## Part 1 of 2: open-space ledges

You are adding sprites to **Starstrata**, a top-down space-station simulation game drawn as pixel art. The game now has **several levels** (floors stacked vertically, like decks of a ship). This is part 1 of 2: the **15 open-space ledge overlays**. Part 2 (stairs, ramps, ladders, a cable riser, the palette file, the preview and the zip) comes in the next message; do not make those yet.

The sprites join an existing set, attached for reference: match it exactly in style, palette, outline and level of detail. Deliver exactly the files listed, with exactly these names, paths and pixel sizes: the game loads them by path and size.

**Style**
- Top-down pixel art with a slight 3/4 tilt, light from the top-left, flat shading with 2–4 tones per material.
- A 1 px near-black outline (`#0C0C14`) around objects.
- Realistic, serious, industrial: worn decking, subtle grime. No cartoon exaggeration.
- Use the colours in the attached `PALETTE.txt`. You may add shades within those hue families; note any you add, for part 2's `PALETTE_ADDITIONS.txt`.
- The deck floor is the cream plating of `floor.png`. The hazard yellow of the cables (`#F1C40F` family) marks edges and drops.

**Format**
- PNG, 8-bit RGBA, sRGB, 32×32 px. No colour profile, no metadata, no animation.
- Hard pixels, no anti-aliasing, no blur.
- Alpha is 0 or 255 only. The game darkens the level seen through a hole itself, so do not draw shadows with transparency.

**What they are.** Open space is a tile with no floor: through it the player sees the level below, darkened by the game. Where an open tile borders a tile with a floor, the game draws a ledge overlay on the open tile, on that side. The ledge shows the cut edge of the deck: the cream deck edge, the dark cut thickness of the floor plate and a thin hazard-yellow lip, in a strip about 4–6 px deep along that side. Everything else in the tile is transparent (alpha 0).

**Seams.** A ledge on side `n` hugs the top edge of the tile, `e` the right edge, `s` the bottom, `w` the left. Ledges line up pixel-exactly with each other and with `floor.png`. Where two ledges meet in a corner they join cleanly.

**Files: 15, all at `tiles/open_edge/open_edge_<mask>.png`.** The mask letters name the sides that have a floor edge, in the order n, e, s, w:

| Kind | Masks |
|---|---|
| One side | `n`, `e`, `s`, `w` |
| Opposite sides | `ns`, `ew` |
| Corners | `ne`, `es`, `sw`, `nw` |
| Three sides | `nes`, `esw`, `nsw`, `new` |
| All four (a one-tile hole) | `nesw` |

**Checklist:** 15 files, exactly these names; every file 32×32; alpha only 0 or 255; ledges line up with each other and with `floor.png`; corners join.

---

## Part 2 of 2: stairs, ramps, ladders, cable riser

You are adding sprites to **Starstrata**, a top-down space-station simulation game drawn as pixel art. The game now has **several levels** (floors stacked vertically, like decks of a ship). This is part 2 of 2. Part 1 delivered the 15 open-space ledges (`tiles/open_edge/open_edge_<mask>.png`). This part is the **other 10 sprites**, plus `PALETTE_ADDITIONS.txt`, `preview.png` and **one zip holding all 25 PNGs from both parts** and the two extra files.

The sprites join an existing set, attached for reference: match it exactly in style, palette, outline and level of detail. Deliver exactly the files listed, with exactly these names, paths and pixel sizes: the game loads them by path and size.

**Style**
- Top-down pixel art with a slight 3/4 tilt (the front faces of objects show), chunky readable shapes, light from the top-left, flat shading with 2–4 tones per material.
- A 1 px near-black outline (`#0C0C14`) around objects.
- Realistic, serious, industrial: brushed and painted metal, worn decking, subtle grime. No cartoon exaggeration.
- Use the colours in the attached `PALETTE.txt`. You may add shades within those hue families, up to 16 new colours across both parts.
- The deck floor is the cream plating of `floor.png`. The hazard yellow of the cables (`#F1C40F` family) marks edges and drops.

**Format**
- PNG, 8-bit RGBA, sRGB, 32×32 px. No colour profile, no metadata, no animation.
- Hard pixels, no anti-aliasing, no blur.
- **Fully opaque:** every pixel alpha 255.

**How the game uses them**
- **Stairs and ramps** are drawn per heading. The heading is the **uphill** direction: walking that way takes you up one level. `_s` climbs toward the viewer (south), `_n` climbs away from the viewer, `_e` climbs toward the right. West is the game mirroring `_e`, so **do not draw `_w`**. The high end is where they meet the level above; the low end sits on this level's floor.
- **Ladders** connect a tile to the same tile on the level above or below. The game picks one of three looks by what the ladder connects to: the bottom end (goes up only), the top end (goes down only) or the middle (both ways).
- A **cable riser** carries power cables up to another riser directly above it. Cables on the floor run into it from any side, as they run into a machine.

**Seams**
- The floor parts of every sprite match `floor.png` at their edges, so they sit in a floor with no visible seam.
- Cables meet the riser where cable arms do: horizontal arms fill rows 12–21, vertical arms fill columns 12–21. The riser's body must cover that cross, so a cable from any side ends inside it.
- Every heading of one thing keeps the same footprint and palette.

**Files: 10**

| File | Content |
|---|---|
| `tiles/stairs_s.png` | Metal stairs climbing one level within the tile, uphill toward the viewer (south). About 5 treads with grip strips, steel stringers on both sides, the low end resting on cream deck plating. Treads lighter and larger toward the high end. |
| `tiles/stairs_n.png` | The same stairs, uphill away from the viewer (north). |
| `tiles/stairs_e.png` | The same stairs, uphill toward the right (east). |
| `tiles/ramp_s.png` | A smooth metal ramp climbing one level within the tile, usable by carts, uphill toward the viewer. Ribbed anti-slip surface, low kerbs on both sides, hazard chevrons at the low end. Same footprint and floor edges as the stairs. |
| `tiles/ramp_n.png` | The same ramp, uphill away from the viewer. |
| `tiles/ramp_e.png` | The same ramp, uphill toward the right. |
| `tiles/ladder_up.png` | Bottom end: a steel rung ladder standing on cream deck plating, rising into a square hatch frame in the ceiling, drawn at the top of the tile. |
| `tiles/ladder_down.png` | Top end: a square hatch opening in the deck with a hazard-striped rim, the ladder's top rungs and grab rails descending into darkness. |
| `tiles/ladder_both.png` | Middle: the hatch opening with the ladder passing through it, rails continuing both above and below. |
| `tiles/cable_riser.png` | A square steel junction box on cream deck plating, a thick yellow power conduit rising from it into the ceiling, a small amber status light and a hazard-striped base. |

**Also deliver**
- `PALETTE_ADDITIONS.txt`: every colour added in either part, one `#RRGGBB  description` per line (empty if none).
- `preview.png`: every sprite from both parts at 4× nearest-neighbour, labelled with its path, and a mock scene:
  - a floor area with a 3×2 hole, its ledges drawn and a dark fill standing in for the level below;
  - a staircase in each heading, plus `stairs_e` mirrored beside it;
  - a ladder in all three looks side by side;
  - a cable run ending in the riser.
- **One zip.** Its root becomes `assets/sprites/`, so it holds `tiles/open_edge/` (the 15 ledges from part 1), the 10 files above under `tiles/`, `PALETTE_ADDITIONS.txt` and `preview.png`.

**Checklist**
- [ ] These 10 PNGs, exactly these names and paths, nothing extra; no `_w` files.
- [ ] Every file 32×32 and fully opaque.
- [ ] Stairs and ramps climb toward their heading; all headings of one thing share footprint and palette.
- [ ] Cables from every side end inside the riser body.
- [ ] The zip holds all 25 PNGs from both parts plus the two extra files.
