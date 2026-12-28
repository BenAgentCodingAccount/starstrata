# Sprite art spec (`docs/sprites.md`)

This document lists the sprite files the game loads, its size, and how it
is used. It is the reference for anyone replacing the art: keep the names and sizes,
and drop replacement files into `assets/sprites/`.

## Where the art comes from

Every picture is drawn by code: `python art/build.py` (needs Pillow) writes
all of `assets/sprites/`, the same files every time. **Change the drawing in
`art/draw/`, not the PNG**: the next build would undo a painted-over file.
How a picture should look, and what is where in `art/`: `docs/design/art.md`.

`tests/integration/assets/sprite_set.rs` checks the committed set: every file
at its exact size and nothing extra, alpha 0 or 255 only, opaque tiles, and
cable and pipe pieces that join pixel-exactly. Run it after any art change.

`entities/effects/` holds what shots do to things and the six pictures of
flames, `flame_0.png` to `flame_5.png`, shown in turn. `map/` holds the system
map's icons: what is at a site by its kind, and a ship. The **hull sensors**
(`tiles/telescope_*.png`, `passive_radar_*.png`, `active_radar_*.png`) are
see-through where space shows.

**Joined tiles.** Walls, windows, doors, airlocks, rock and roofs run on into
their neighbours: beside the single picture (`tiles/wall.png`, what a
blueprint shows) is a folder with one for each set of sides it joins
(`tiles/wall/wall_ew.png`; names as for cables, below). The hull's kinds
(`room: Bound`) join one another, and so does rock (kinds with `ores`). A tile
kind gets joined pictures by having the folder, with no code
(`tilemap_renderer/joined.rs`). What is laid over a window (its glass, its
cracks) comes as `_s`, and `_e` for one in a wall going north and south.

**Floor paint** (`tiles/paint/`) is light grey and see-through where the plate
is bare: one picture, or `_n`, `_e`, `_s` and `_w` for a pattern that turns.

**Roofs.** A sealed room seen from above shows `tiles/roof`; at the roof's
edge a window, door or airlock shows `roof_window`, `roof_door` or
`roof_airlock` instead. Windows glow while the room behind them is lit.

**Glow masks.** Any picture may have `<file name>_glow.png` beside it, the
same size with only the pixels that give off light: drawn unlit and bloomed.

A **laser turret** is drawn as `tiles/laser_turret_base_s.png` with its head,
`entities/effects/laser_turret_head.png` (pointing east, turning about the
middle of the picture), over it at any angle; the whole pictures
(`laser_turret_s`, `_n`, `_e`) are what its blueprint shows.

Renderers size sprites in tiles (`SpriteDef::size_tiles`; tiles fill their
tile), so the pixel size of the art never changes how big things are drawn.

**Blueprints** have no pictures of their own: what is planned is drawn with the
real thing's, its floor (every pixel that is `floor.png`'s) cut away and the rest
tinted as it loads (`src/render/graphics/blueprint_tint.rs`).

**Headings.** Characters and every machine and piece of furniture come as
`<name>_s.png`, `_n` and `_e`. Each is drawn with the image for its heading
(`HeadingImages` in `src/render/graphics/heading_images.rs`):

- A heading without its own image draws the `_s` one; west draws `_e`
  mirrored. Mirroring happens at draw time, so it costs nothing.
- A kind whose definition says `mirror_west: false` loads its own `_w.png`
  instead.
- Only kinds drawn per heading load the extra images: tiles whose
  definition has `sprite_per_heading`, and characters. A kind with a single
  `<name>.png` draws it at every heading, unmirrored.

**Which file a kind draws.** The defs name each kind's picture with a
`sprite` key: a path under `assets/sprites/` without the extension
(`sprite: "entities/items/wrench"` in `items.ron`, `"entities/reactor"` in
`decorations.ron`, `"tiles/door"` in `tiles.ron`, and the player and crew
roles in `characters.ron`). Adding a kind with new art means a new def
entry and its file, no code. A tile with states adds one to its key
(`_closed`/`_open` for doors, `_sealed`/`_open` for airlocks, `_off` for an
unpowered machine, `_up`/`_down`/`_both` for ladders), and a kind drawn per
heading adds `_s`, `_n`, `_e` after that. An item with no key, or whose
file is missing, draws `entities/item.png`; a crew role whose file is
missing draws plain crew. The roof (`tiles/roof`), the open-space ledges
(`tiles/open_edge/`) and the generic item are fixed in code; the images of
things laid on the subfloor live in the folder their `subfloor.ron` key
names (`subfloor/cable/`).
`src/render/sprite_registry.rs` turns the keys into sprite ids, and
`tests/integration/assets/sprite_keys.rs` checks every key names a file.

**Don't point `examples/gen_sprites.rs` at `assets/`.** It draws old
programmer placeholders and would overwrite the real art. Use it only for
throwaway test sprites in a temporary folder.

## Sprite files

| Path | Pixel size | Size in tiles | Anchor | Mirrored when walking left? | Opaque? | Used for |
|------|------------|---------------|--------|-----------------------------|---------|----------|
| `sprites/tiles/wall.png` | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Wall tiles (`TileVisual::Wall`) |
| `sprites/tiles/floor.png` | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Floor tiles (`TileVisual::Floor`) |
| `sprites/tiles/door_closed.png` | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Closed door tiles (`TileVisual::DoorClosed`) |
| `sprites/tiles/door_open.png` | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Open door tiles (`TileVisual::DoorOpen`) |
| `sprites/tiles/airlock_sealed.png` | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Sealed airlock tiles (`TileVisual::AirlockSealed`) |
| `sprites/tiles/airlock_open.png` | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Unsealed airlock tiles (`TileVisual::AirlockOpen`) |
| `sprites/tiles/machine_s.png` (`_n`, `_e`) | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Machine tiles (`TileVisual::Machine`) |
| `sprites/tiles/machine_off_s.png` (`_n`, `_e`) | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Unpowered machine tiles (`TileVisual::MachineOff`) — optional |
| `sprites/tiles/storage_s.png` (`_n`, `_e`) | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Storage tiles (`TileVisual::Storage`) |
| `sprites/tiles/ground.png` | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Ground tiles (`TileVisual::Ground`) |
| `sprites/tiles/space.png` | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Space tiles (`TileVisual::Space`) |
| `sprites/tiles/subfloor.png` | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Subfloor tiles (`TileVisual::Subfloor`) |
| `sprites/tiles/helm_s.png` (`_n`, `_e`) | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Helm tiles (`TileVisual::Helm`) — falls back to `#50C8FF` (with a warning) when missing |
| `sprites/tiles/lamp_s.png` (`_n`, `_e`) | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Lamp tiles (`TileVisual::Lamp`) — falls back to `#F1C40F` (with a warning) when missing |
| `sprites/subfloor/cable/cable_<nesw>.png` | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | A cable laid on the subfloor, one per connection mask (16 files: `cable_none.png` … `cable_nesw.png`), transparent around the cable |
| `sprites/tiles/stairs_s.png` (`_n`, `_e`) | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Stairs (`TileVisual::Stairs`), drawn per uphill heading — falls back to `#8A8F98` (with a warning) when missing |
| `sprites/tiles/ladder_up.png`, `ladder_down.png`, `ladder_both.png` | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Ladder bottom end, top end and middle (`TileVisual::LadderUp`/`LadderDown`/`LadderBoth`, picked by the snapshot's `ladders`) — falls back to `#6E7480` (with a warning) when missing |
| `sprites/tiles/open_edge/open_edge_<nesw>.png` | 64×64 | 1×1 | (0.5, 0.5) | No | No (overlay) | Open-space ledges, one per mask of floor edges (15 files), drawn on an open tile over the level it shows; transparent elsewhere. Optional: without them the hole shows the level below with no edge |
| `sprites/tiles/cable_riser.png` | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Cable riser (`TileVisual::CableRiser`) — falls back to `#C9A227` (with a warning) when missing |
| `sprites/tiles/ramp_s.png` (`_n`, `_e`) | 64×64 | 1×1 | (0.5, 0.5) | No | Yes | Ramps. Not drawn yet: ramps come later |
| `sprites/entities/<character>_trunk_s.png` (`_n`, `_e`) | 64×96 | 1×1.5 | (0.5, 1.0) | **Yes** | No (transparent) | Any character without arms and legs, for who lost one or has a made one |
| `sprites/entities/limbs/<limb>_l_s.png` (`_r`; `_n`, `_e`) | 64×96 | 1×1.5 | (0.5, 1.0) | **Yes** | No (transparent) | A left or right limb laid on a trunk (`worn_sprite` in `items.ron`) |
| `sprites/entities/player_s.png` (`_n`, `_e`) | 64×96 | 1×1.5 | (0.5, 1.0) | **Yes** | No (transparent) | The player (`characters.ron`, `Player`) |
| `sprites/entities/crew_s.png` (`_n`, `_e`) | 64×96 | 1×1.5 | (0.5, 1.0) | **Yes** | No (transparent) | Crew without a role (`characters.ron`, `Crew`) |
| `sprites/entities/crew_engineer_s.png` (`_n`, `_e`) | 64×96 | 1×1.5 | (0.5, 1.0) | **Yes** | No (transparent) | Engineer crew (`characters.ron`, role `Engineer`) |
| `sprites/entities/crew_quartermaster_s.png` (`_n`, `_e`) | 64×96 | 1×1.5 | (0.5, 1.0) | **Yes** | No (transparent) | Quartermaster crew (`characters.ron`, role `Quartermaster`) |
| `sprites/entities/crew_assistant_s.png` (`_n`, `_e`) | 64×96 | 1×1.5 | (0.5, 1.0) | **Yes** | No (transparent) | Assistant crew (`characters.ron`, role `Assistant`) |
| `sprites/entities/item.png` | 64×64 | 0.66×0.66 | middle of its tile, or its `Spot` | No | No (transparent) | Generic item fallback (`GENERIC_ITEM_KEY`), for an item with no picture of its own |
| `sprites/entities/items/wrench.png` | 64×64 | 0.66×0.66 | middle of its tile, or its `Spot` | No | No (transparent) | Wrench items (`items.ron`, id 1) |
| `sprites/entities/items/ration.png` | 64×64 | 0.66×0.66 | middle of its tile, or its `Spot` | No | No (transparent) | Ration items (`items.ron`, id 2) |
| `sprites/entities/items/battery.png` | 64×64 | 0.66×0.66 | middle of its tile, or its `Spot` | No | No (transparent) | Battery items (`items.ron`, id 3) |
| `sprites/entities/items/breaching_charge.png` | 64×64 | 0.66×0.66 | middle of its tile, or its `Spot`; on the wall it is stuck to | No | No (transparent) | Breaching charges (`items.ron`, id 167) |
| `sprites/entities/reactor.png` | 128×128 | 2×2 | (0.25, 1.0) | No | No (transparent) | Reactor decorations (`decorations.ron`, kind 1) |
| `sprites/entities/fixtures/wall_light_s.png` (`_n`, `_e`), `wall_light_off_*` | 64×64 | 1×1 | (0.5, 1.0) | **Yes** (west mirrors `_e`) | No (transparent) | Wall lights (`fixtures.ron`), lit and dark, drawn on the tile in front of their wall per heading they shine toward: `_s` hugs the top edge (wall to the north), `_n` the bottom, `_e` the left |

- **Size in tiles** is the `SpriteDef::size_tiles`: how many tiles the sprite
  covers on screen.
- **Anchor** is the `SpriteDef::anchor`: the point within the sprite (as a
  fraction of width/height from the top-left) that aligns with the entity's
  foot point (world `x + 0.5, y + 1.0`): the bottom-centre of the tile the
  entity is on. Every entity sprite stands on the bottom edge of its tile: a
  1×1 sprite exactly covers its tile, and a taller sprite (player, crew,
  reactor) reaches up into the tile above. Draw character art with the feet on
  the bottom pixel row, so the feet land on the tile's bottom row.
  (Tile sprites are drawn by the tilemap renderer and always fill their tile.)
- Tile sprites are loaded by
  [`TilemapRenderer::load_tile_sprites`](crate::render::graphics::tilemap_renderer::TilemapRenderer::load_tile_sprites)
  at their `tiles.ron` keys. A missing tile sprite leaves that visual on
  its color style and prints a warning; it never panics or makes a tile
  invisible. A kind with no key draws its colour with no warning.
  `machine_off.png` is **optional**: when it is missing, an
  unpowered machine is drawn as the normal machine look darkened instead, and
  no warning is printed.
- Things laid on the subfloor (cables) are drawn over the tile they lie
  under, where they show: on bare subfloor, under a construction site, or
  everywhere in the subfloor view (F2). Cable images live in
  `assets/sprites/subfloor/cable/`, one file per connection mask (see
  [`laid_mask`] and [`mask_file_name`]); a cable joins more cable
  and the tile kinds its `joins` lists (machines, lamps, risers).
  The file name is `cable_` followed by the letters of the set bits in the
  order n, e, s, w, then `.png`; mask 0 is `cable_none.png` and mask 15 is
  `cable_nesw.png`. For example: mask 10 (E+W) → `cable_ew.png`, mask 5
  (N+S) → `cable_ns.png`.

  | Mask | File | Shape |
  |---|---|---|
  | 0 | `cable_none.png` | isolated stub |
  | 1 | `cable_n.png` | end (N) |
  | 2 | `cable_e.png` | end (E) |
  | 3 | `cable_ne.png` | corner N–E |
  | 4 | `cable_s.png` | end (S) |
  | 5 | `cable_ns.png` | straight vertical |
  | 6 | `cable_es.png` | corner E–S |
  | 7 | `cable_nes.png` | T (no W) |
  | 8 | `cable_w.png` | end (W) |
  | 9 | `cable_nw.png` | corner N–W |
  | 10 | `cable_ew.png` | straight horizontal |
  | 11 | `cable_new.png` | T (no S) |
  | 12 | `cable_sw.png` | corner S–W |
  | 13 | `cable_nsw.png` | T (no E) |
  | 14 | `cable_esw.png` | T (no N) |
  | 15 | `cable_nesw.png` | cross |

  Alignment rule (all 64×64, transparent around the cable, which is drawn
  over the subfloor): each layer keeps to its own lane, the same rows for its
  horizontal arms as columns for its vertical ones, and an arm reaches the
  tile's edge on its side (`_lane` in `art/draw/ways.py`).

  `tiles/pipe/pipe_<nesw>.png` follow the same masks; pipes on the floor are
  not in the game yet.

  This keeps cable runs that turn or branch seamlessly joined. The `cable/`
  folder is optional: when it is absent there are no warnings and cables are
  not drawn; when present, one warning is printed per missing variant file
  (`tests/integration/assets/sprite_keys.rs` checks all 16 are there).

- **Tile layer order** (for docs and the construction ticket): underlay
  (`Ground` or `Space`, map-wide) → optional `Subfloor` → `Floor` → a thing
  on the floor (`Wall`, `Door`, `Airlock`, `Machine`, `Storage`, ...).
  The top layer is the tile's `TileKind`. The per-tile subfloor flag says
  whether a subfloor lies under whatever is on top, and the tile's laid set
  what lies on that subfloor (cables), under the floor. Ground, Space and
  Subfloor sprites are optional: when missing, the tile draws its fallback
  color (`ground.png` → `#6B5236`, `space.png` → `#0B0D14`,
  `subfloor.png` → `#3A3D44`) with no warning.

- Entity sprites are loaded by
  [`SpriteRenderer::register_default_sprites`](crate::render::graphics::sprite_renderer::SpriteRenderer::register_default_sprites)
  from `assets/sprites/`. A missing entity sprite falls back to the generic
  sprite (`item.png` for ids 6–8, `crew_s.png` for ids 9–10) and prints a
  warning; no entity becomes invisible.
- Item sprite IDs are chosen by [`item_sprite`](crate::game::engine::item_sprite):
  type 1 → wrench (6), type 2 → ration (7), type 3 → battery (8), anything else → item (4).
- Crew sprite IDs are chosen from the crew's [`CrewRole`](crate::game::world::CrewRole):
  engineer → engineer (9), quartermaster → quartermaster (10), no role → crew (3).

## Sizes

| Kind | Pixel size | Size in tiles |
|------|------------|---------------|
| Tiles | 64×64 | 1×1 |
| Items | 64×64 | 1×1 |
| Characters (player, crew, cyborgs) | 64×96 | 1×1.5 |
| Reactor | 128×128 | 2×2 |

A picture's `_glow` has the picture's own size. A coarser picture still works:
it is enlarged once as it loads (`src/render/graphics/native.rs`), but
`tests/integration/assets/sprite_set.rs` keeps ours at full size.

## Replacing art

1. Keep the file names, and use the sizes above.
2. Draw it in `art/draw/` by the rules of `docs/design/art.md` and run `python art/build.py`.
3. Entities (player, crew, items, reactor) should have a **transparent**
   background; tiles must be **opaque**.
4. Kinds drawn per heading need `_s`, `_n` and `_e` images. West is the
   `_e` image mirrored (the renderer does this), unless the kind's
   definition sets `mirror_west: false` and ships `_w`.
5. Run the sprite-set test (`cargo test --features graphics --test integration sprite_set`).
6. After replacing files, re-run `cargo run --example render_demo_png --features graphics -- <output.png>`
   to regenerate the CI demo screenshot and confirm the result looks right.
