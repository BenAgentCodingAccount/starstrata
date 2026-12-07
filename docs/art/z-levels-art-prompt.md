# Art prompt: Starstrata z-level sprites (32 px per tile)

The art for multi-level grids (`docs/design/z-levels.md`): open-space
ledges, stairs, ramps, ladders and the cable riser. Give everything below
the line to the art agent as-is, with `assets/sprites/tiles/floor.png`,
`wall.png`, `subfloor.png`, `cable/cable_ew.png` and
`art/sprite_set_v2/PALETTE.txt` attached for reference.

---

You are adding sprites to **Starstrata**, a top-down space-station simulation game drawn as pixel art. The game now has **several levels** (floors stacked vertically, like decks of a ship). These sprites show the ways between levels and the holes between them. They join an existing sprite set, attached for reference: match it exactly in style, palette, outline and level of detail. Deliver exactly the files listed, with exactly these names, paths and pixel sizes: the game loads them by path and size, so any deviation breaks it.

## Style (same as the existing set)

- Top-down pixel art with a slight 3/4 tilt (the front faces of objects show), chunky readable shapes, light from the top-left, and flat shading with 2–4 tones per material.
- A 1 px near-black outline (`#0C0C14`) around objects.
- Realistic, serious, industrial: brushed and painted metal, worn decking, subtle grime. No cartoon exaggeration.
- **Palette:** use the colours in the attached `PALETTE.txt`. You may add shades within those hue families, up to 16 new colours. List every new colour in `PALETTE_ADDITIONS.txt`.
- The deck floor is the cream plating of `floor.png`. The hazard yellow of the cables (`#F1C40F` family) marks edges and drops.

## Format (every file)

- PNG, 8-bit RGBA, sRGB. No embedded colour profile, no metadata, no animation.
- Pixel art only: hard pixels, no anti-aliasing, no blur.
- **Alpha is 0 or 255 only.** No partial transparency anywhere. The game darkens the level seen through a hole itself, so do not draw shadows with transparency.
- Every file is **32×32 px** (one tile).
- Tiles are **fully opaque** (every pixel alpha 255), except the open-space ledges (section A), which are transparent overlays.

## How the game uses them

- **Open space** is a tile with no floor. Through it the player sees the level below, drawn darkened by the game. Where an open tile borders a tile that has a floor, the game draws a **ledge overlay** on the open tile, on that side. The overlay shows the cut edge of the deck (the thickness of the floor plate, with a hazard-yellow lip) so the hole reads as a drop.
- **Stairs** and **ramps** are drawn per heading. The heading is the **uphill** direction: walking that way takes you up one level. `_s` climbs toward the viewer (south), `_n` climbs away from the viewer, and `_e` climbs toward the right. West is the game mirroring `_e`, so **do not draw `_w`**. The high end of the stairs is where they meet the level above; the low end sits on this level's floor.
- **Ladders** connect a tile to the same tile on the level above or below. There are three looks, and the game picks one by what the ladder connects to:
  - the bottom end, which only goes up;
  - the top end, which only goes down;
  - the middle, which goes both ways.
- A **cable riser** carries power cables up to the level above, to another riser directly above it. Cables on the floor run into it from any side, the same way they run into a machine.

## Seamless rules

- Ledge overlays line up pixel-exactly with each other and with the floor tiles around them. A ledge on side `n` hugs the top edge of the tile, a ledge on side `e` hugs the right edge, and so on. Corners where two ledges meet join cleanly.
- The floor parts of stairs, ramps, ladders and the riser match `floor.png` at their edges, so they sit in a floor with no visible seam.
- Cables meet the riser where cable arms do: horizontal arms fill rows 12–21, vertical arms fill columns 12–21. The riser's body must cover that cross so a cable from any side ends inside it.
- Every heading of one thing keeps the same footprint and palette.

## Files (25 PNGs + `PALETTE_ADDITIONS.txt` + `preview.png`)

Paths are relative to the delivery folder root, which becomes `assets/sprites/`.

### A. Open-space ledges: 15 files, `tiles/open_edge/open_edge_<mask>.png`, transparent
The mask letters name the sides of the open tile that have a floor edge, in the order n, e, s, w (the same naming as the cable variants):

`n`, `e`, `s`, `w` (one side), `ns`, `ew` (opposite sides), `ne`, `es`, `sw`, `nw` (corners), `nes`, `esw`, `nsw`, `new` (three sides), `nesw` (all four: a one-tile hole).

Each ledge is a strip about 4–6 px deep along its side. It shows the cream deck edge, the dark cut thickness of the floor plate and a thin hazard-yellow lip. Everything else in the tile is transparent (alpha 0).

### B. Stairs: 3 files, `tiles/stairs_{s,n,e}.png`, opaque
Metal stairs climbing one level within a single tile. About 5 treads with grip strips, steel stringers on both sides, and the low end resting on cream deck plating. The treads read as rising toward the heading: draw them lighter and larger toward the high end.

### C. Ramps: 3 files, `tiles/ramp_{s,n,e}.png`, opaque
For a later feature, drawn now so the set is complete. A smooth metal ramp climbing one level within a single tile, usable by carts. It has a ribbed anti-slip surface, low kerbs on both sides and hazard chevrons at the low end. Same heading rule, footprint and floor edges as the stairs.

### D. Ladders: 3 files, opaque
| File | Content |
|---|---|
| `tiles/ladder_up.png` | Bottom end: a steel rung ladder standing on cream deck plating, rising into a square hatch frame in the ceiling (drawn at the top of the tile) |
| `tiles/ladder_down.png` | Top end: a square hatch opening in the deck with a hazard-striped rim, the ladder's top rungs and grab rails descending into darkness |
| `tiles/ladder_both.png` | Middle: the hatch opening with the ladder passing through it, rails continuing both above and below |

### E. Cable riser: 1 file, opaque
| File | Content |
|---|---|
| `tiles/cable_riser.png` | A square steel junction box on cream deck plating, with a thick yellow power conduit rising from it into the ceiling, a small amber status light and a hazard-striped base |

## Also deliver

- `PALETTE_ADDITIONS.txt`: every new colour, one `#RRGGBB  description` per line (empty if none).
- `preview.png`: every sprite at 4× nearest-neighbour, labelled with its path. Include a mock scene:
  - a floor area with a 3×2 hole, its ledges drawn and a dark fill standing in for the level below;
  - a staircase in each heading, plus `stairs_e` mirrored beside it;
  - a ladder shown as all three of its looks side by side;
  - a cable run ending in the riser.

## Checklist before delivering

- [ ] 25 PNGs, names and paths exactly as listed, nothing extra.
- [ ] Every file 32×32.
- [ ] Alpha only 0 or 255. Every file fully opaque except the 15 ledge overlays.
- [ ] No `_w` files.
- [ ] The ledges line up with each other and with `floor.png`; the corners join.
- [ ] Stairs and ramps climb toward their heading; all headings of one thing share footprint and palette.
- [ ] Cables from every side end inside the riser body.
