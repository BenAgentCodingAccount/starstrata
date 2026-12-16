# Art prompt: Starstrata sprite set v2 (32 px per tile)

This is the full v2 set as delivered. New art since then (missing items, placeholders, glow and label masks, near-future items) is asked for in batches: see `gemini-prompt-batch3.md` and `gemini-prompt-batch4.md` (guns, ammunition, armour, impacts, the recharger), made with `art/tools/`.

Give everything below the line to the art agent as-is.

---

You are making the full sprite set for **Starstrata**, a top-down space-station simulation game in the vein of Dwarf Fortress, drawn as pixel art. Redraw every sprite listed below from scratch at the new resolution. Deliver exactly the files listed, with exactly these names, paths and pixel sizes: the game loads them by path and size, so any deviation breaks it.

## Style

- **Keep:** the current look. That means top-down pixel art with a slight 3/4 tilt (the front faces of objects show), chunky readable shapes, a 1 px near-black outline (`#0C0C14`) around entities and objects, light from the top-left, and flat shading with 2–4 tones per material.
- **Change:** make it more realistic, serious and professional. Use believable industrial materials (brushed and painted metal, rubber, glass, worn decking), proportions closer to real people and equipment, subtle wear and grime, and detail where the new resolution allows it. Avoid cartoon exaggeration, cute proportions and saturated toy colours.
- **Colour:** keep the current hue families, so the game still reads the same. Slate walls, cream deck floors, orange doors, red airlocks, blue machines, olive storage, hazard yellow cables, a cyan player accent, engineer blue, quartermaster orange and a white-and-green medic. Current palette for reference: `#0C0C14 #1E1E2E #28283C #3A3A54 #55557A #9C9686 #C4BEAD #DCD7C8 #EFEBDF #7A4212 #B5651D #FFB43C #E8C9A0 #7A2219 #C0392B #F1948A #F1C40F #A68A12 #1B4F72 #2E86C1 #50C8FF #4E4006 #7D6608 #B0952A #3EECD6 #C8FFF6 #E6B08A #B97A55 #4A2E1C #5C6378 #828AA0 #2F7A3A #5CBF4E`. You may add shades within these families, up to 64 colours in total. List every colour you use in `PALETTE.txt`.
- **Consistency:** one artist, one light source, one outline rule and one level of detail across every file.

## Format (every file)

- PNG, 8-bit RGBA, sRGB. No embedded colour profile, no metadata, no animation.
- Pixel art only: hard pixels, no anti-aliasing, no blur, no gradients that dither into transparency.
- **Alpha is 0 or 255 only.** No partial transparency anywhere.
- **Tiles are fully opaque** (every pixel alpha 255), except `tiles/site.png` and `tiles/window.png`, which are overlays and may be transparent.
- **Entities, items and objects** have a transparent background (alpha 0).
- Sizes are exact: 1 tile = **32×32 px**.
- Characters are **32×48 px** (1 tile wide, 1.5 tall). Feet sit on the bottom pixel row, centred horizontally, and the head reaches up into the tile above.
- Items are drawn on a **32×32** canvas. The object is about 16–24 px across, centred horizontally, resting on the bottom quarter. That is the same proportion of the canvas as the current items.
- The reactor is **64×64** (2×2 tiles), and its base sits on the bottom pixel row.

## Headings (facing)

Characters and some objects are drawn per heading. **`_s` is the default:** it faces south, toward the viewer (front view). `_n` faces north (back view, away from the viewer). `_e` faces east (side view, looking right). West is drawn by the game mirroring `_e`, so **do not draw `_w`**. Every heading of one thing must match exactly in size, outline, palette and footprint.

## Seamless rules

- `wall`, `floor`, `ground`, `space`, `subfloor` and `storage` tile seamlessly with copies of themselves on all four sides.
- **Cables and pipes join at the tile edges.**
  - Horizontal arms fill rows 12–21 and touch x = 0 and/or x = 31.
  - Vertical arms fill columns 12–21 and touch y = 0 and/or y = 31.
  - The 16 connection variants of each must line up pixel-exactly with each other.
- Machines, lockers, bunks and the helm keep the same footprint in every heading, so swapping heading never moves the object's base.

## Files (135 PNGs + `PALETTE.txt` + `preview.png`)

Paths are relative to the delivery folder root, which becomes `assets/sprites/`.

### A. Tiles, one heading: 20 files, 32×32, opaque unless noted
| File | Content |
|---|---|
| `tiles/wall.png` | Station hull/interior wall block, riveted slate plating |
| `tiles/floor.png` | Cream deck plating with panel seams |
| `tiles/subfloor.png` | Exposed under-floor frame and grating (floor removed) |
| `tiles/ground.png` | Bare planetary ground (dusty brown rock) |
| `tiles/space.png` | Deep space: near-black with sparse faint stars |
| `tiles/door_closed.png` | Orange sliding door, closed, in a slate frame |
| `tiles/door_open.png` | The same door open: frame with the leaves retracted, floor visible |
| `tiles/airlock_sealed.png` | Red heavy airlock hatch, sealed, hazard-striped frame |
| `tiles/airlock_open.png` | The same airlock unsealed/open |
| `tiles/storage.png` | Olive storage shelving with stocked boxes |
| `tiles/pipe.png` | Grey metal pipe crossing a floor tile, east–west (fallback) |
| `tiles/lamp.png` | Ceiling/floor light fixture, lit (warm yellow glow on the fixture only) |
| `tiles/table.png` | Metal work table on floor |
| `tiles/hydroponics.png` | Hydroponics tray with green plants under a grow light |
| `tiles/operating_table.png` | Medbay operating table: steel slab with a pale padded top and head rest, small red cross |
| `tiles/iv_stand.png` | IV stand: a thin pole on a round wheeled base, a red blood bag hanging from its hook with a drip line |
| `tiles/vent.png` | Floor air vent grille |
| `tiles/window.png` | Reinforced window pane in a wall frame, space visible through it (may be transparent where the pane shows) |
| `tiles/site.png` | Construction-site overlay: hazard-striped tape border and scaffold corners, **transparent centre** (drawn on top of a tile) |

### B. Cable variants: 16 files, `subfloor/cable/cable_<mask>.png`, 32×32, transparent background (drawn over the subfloor grating)
The mask letters say which edges the cable reaches, in the order n, e, s, w: `none` (isolated stub), `n`, `e`, `s`, `w` (ends), `ns`, `ew` (straights), `ne`, `es`, `sw`, `nw` (corners), `nes`, `esw`, `nsw`, `new` (T-junctions, named by their arms), `nesw` (cross).

### C. Pipe variants: 16 files, `tiles/pipe/pipe_<mask>.png`
The same 16 masks, names and rules as the cables, drawn as the grey pipe.

### D. Tiles with headings: 24 files, 32×32, opaque, floor background (`_s`, `_n`, `_e` of each)
| Base | Content | What the heading means |
|---|---|---|
| `tiles/helm_{s,n,e}.png` | Ship's helm console: screen, controls, chair | The operator side faces the heading |
| `tiles/machine_{s,n,e}.png` | Generic powered station machine, screen lit blue | The screen/front panel faces the heading |
| `tiles/machine_off_{s,n,e}.png` | The same machine unpowered: screen dark, no glow | As `machine` |
| `tiles/locker_{s,n,e}.png` | Tall personal locker | Its doors face the heading |
| `tiles/bunk_{s,n,e}.png` | Crew bunk bed with pillow and blanket | The pillow end points away from the heading |
| `tiles/medical_bed_{s,n,e}.png` | Medbay bed: white sheets, pale blue blanket, metal rails, small red cross | The pillow end points away from the heading |
| `tiles/sleeper_{s,n,e}.png` | Sleeper pod: a closed capsule with a tinted glass lid and a small teal control strip with lights | The control strip faces the heading |
| `tiles/body_scanner_{s,n,e}.png` | Body scanner: a padded slab under a blue scanning arch, glowing scan lines | The arch end points away from the heading |

### E. Characters: 24 files, 32×48, transparent (`_s`, `_n`, `_e` of each)
| Base | Content |
|---|---|
| `entities/player_{s,n,e}.png` | The player: dark grey-blue EVA-ready suit, cyan visor and accents, sidearm holster |
| `entities/crew_{s,n,e}.png` | Generic crew: grey-blue jumpsuit, short brown hair |
| `entities/crew_engineer_{s,n,e}.png` | Engineer: jumpsuit, blue cap, tool belt |
| `entities/crew_quartermaster_{s,n,e}.png` | Quartermaster: jumpsuit, orange cap, orange sash, clipboard |
| `entities/crew_medic_{s,n,e}.png` | Medic: white coat with green cross, dark trousers |
| `entities/cyborg_{s,n,e}.png` | Humanoid security cyborg: dark armour plating, single amber eye slit |
| `entities/cyborg_utility_{s,n,e}.png` | Squat utility cyborg on treads, tool arm, hazard stripes |
| `entities/cyborg_drone_{s,n,e}.png` | Small hovering drone, rotor housing, hanging tool, shadow below |

### F. Objects: 1 file
| File | Size | Content |
|---|---|---|
| `entities/reactor.png` | 64×64, transparent | Station power reactor: armoured cylinder, glowing cyan core window, hazard-striped base plate on the bottom rows |

### G. Items: 52 files, `entities/items/<name>.png` except the first, 32×32, transparent
`entities/item.png`: a generic sealed supply crate (the fallback for any item without art). Then, one file each in `entities/items/`:

bandage, battery, beaker, blood_bag, bucket, cable_coil, cautery, circuit_board, circular_saw, crowbar, data_disk, duct_tape, eva_helmet, extinguisher, fire_axe, flashlight, fuel_canister, gas_mask, glass_sheet, handcuffs, hemostat, insulated_gloves, keycard, machine_parts, magboots, meal_tray, medkit, metal_sheets, mop, mug, multitool, organ, oxygen_tank, paper, pen, pill_bottle, radio, ration, retractor, scalpel, scrap_metal, screwdriver, soap, spray_bottle, steel_sheet, stun_baton, syringe, toolbox, welding_tool, wire_coil, wrench.

Draw each as the real-world object its name says, lying on or standing on the floor, recognisable at 1× size. Make similar items distinct from each other: `cable_coil` is yellow power cable, `wire_coil` is thin red signal wire, `steel_sheet` is one thick plate, `metal_sheets` is a stack of thin sheets, `scrap_metal` is jagged offcuts. `blood_bag` is a medical bag of dark red blood with a white label and a short tube. The surgery tools (`scalpel`, `hemostat`, `retractor`, `circular_saw`, `cautery`) are steel instruments; `organ` is a generic pink-red organ.

## Also deliver

- `PALETTE.txt`: every colour used, one `#RRGGBB  description` per line.
- `preview.png`: every sprite at 4× nearest-neighbour, labelled with its path. Include:
  - one mock room built from the tiles: walls, a door, an airlock, a cable run joining through corners and a T, a pipe run, machines in all 3 headings, characters in all 3 headings;
  - a row showing each `_e` sprite beside its mirror, to prove west reads correctly.

## Checklist before delivering

- [ ] 135 PNGs, names and paths exactly as listed, nothing extra.
- [ ] Every size exact: tiles and items 32×32, characters 32×48, reactor 64×64.
- [ ] Alpha only 0 or 255. Tiles fully opaque, except `site` and `window`.
- [ ] No `_w` files.
- [ ] Cables and pipes join seamlessly in every combination. The seamless tiles tile.
- [ ] All headings of one thing share size, footprint and palette.
- [ ] Feet on the bottom row (characters). Reactor base on the bottom row.
