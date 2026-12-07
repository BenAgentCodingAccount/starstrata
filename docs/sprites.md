# Sprite art spec (`docs/sprites.md`)

This document lists every sprite file loaded by the game, its size, and how it
is used. It is the reference for anyone replacing the art: keep the names and sizes,
and drop replacement files into `assets/sprites/`.

## Where the art comes from

The 18 files in `assets/sprites/` come from the Starstrata sprite pack (v1).
`art/sprite_pack/PALETTE.txt` lists its 33 colors, and
`art/sprite_pack/preview.png` shows every sprite at 4x, plus mock rooms that
show how the tiles join. The pack also drew sprites the game doesn't use yet
(more tiles, items, medic and cyborgs). Add those with the ticket that needs
them.

**Don't point `examples/gen_sprites.rs` at `assets/`.** It draws the old
programmer placeholders. Its output differs from the pack for all 18 files, so
writing into `assets/` would replace the real art. Use it only to make
throwaway test sprites in a temporary folder.

## Sprite files

| Path | Pixel size | Size in tiles | Anchor | Mirrored when walking left? | Opaque? | Used for |
|------|------------|---------------|--------|-----------------------------|---------|----------|
| `sprites/tiles/wall.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Wall tiles (`TileVisual::Wall`) |
| `sprites/tiles/floor.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Floor tiles (`TileVisual::Floor`) |
| `sprites/tiles/door_closed.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Closed door tiles (`TileVisual::DoorClosed`) |
| `sprites/tiles/door_open.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Open door tiles (`TileVisual::DoorOpen`) |
| `sprites/tiles/airlock_sealed.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Sealed airlock tiles (`TileVisual::AirlockSealed`) |
| `sprites/tiles/airlock_open.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Unsealed airlock tiles (`TileVisual::AirlockOpen`) |
| `sprites/tiles/machine.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Machine tiles (`TileVisual::Machine`) |
| `sprites/tiles/machine_off.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Unpowered machine tiles (`TileVisual::MachineOff`) — optional |
| `sprites/tiles/storage.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Storage tiles (`TileVisual::Storage`) |
| `sprites/tiles/cable.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Cable tiles (`TileVisual::Cable`) |
| `sprites/tiles/ground.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Ground tiles (`TileVisual::Ground`) — optional |
| `sprites/tiles/space.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Space tiles (`TileVisual::Space`) — optional |
| `sprites/tiles/subfloor.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Subfloor tiles (`TileVisual::Subfloor`) — optional |
| `sprites/tiles/helm.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Helm tiles (`TileVisual::Helm`) — optional; falls back to `#50C8FF` when missing |
| `sprites/tiles/lamp.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Lamp tiles (`TileVisual::Lamp`) — optional; falls back to `#F1C40F` when missing |
| `sprites/tiles/cable/cable_<nesw>.png` | 16×16 | 1×1 | (0.5, 0.5) | No | Yes | Cable variant sprite, one per connection mask (16 files: `cable_none.png` … `cable_nesw.png`) |
| `sprites/entities/player.png` | 16×24 | 1×1.5 | (0.5, 1.0) | **Yes** | No (transparent) | The player (`PLAYER_SPRITE`) |
| `sprites/entities/crew.png` | 16×24 | 1×1.5 | (0.5, 1.0) | **Yes** | No (transparent) | Crew without a role (`CREW_SPRITE`) |
| `sprites/entities/crew_engineer.png` | 16×24 | 1×1.5 | (0.5, 1.0) | **Yes** | No (transparent) | Engineer crew (`ENGINEER_SPRITE`) |
| `sprites/entities/crew_quartermaster.png` | 16×24 | 1×1.5 | (0.5, 1.0) | **Yes** | No (transparent) | Quartermaster crew (`QUARTERMASTER_SPRITE`) |
| `sprites/entities/item.png` | 16×16 | 1×1 | (0.5, 1.0) | No | No (transparent) | Generic item fallback (`ITEM_SPRITE`) |
| `sprites/entities/items/wrench.png` | 16×16 | 1×1 | (0.5, 1.0) | No | No (transparent) | Wrench items (`WRENCH_SPRITE`, type 1) |
| `sprites/entities/items/ration.png` | 16×16 | 1×1 | (0.5, 1.0) | No | No (transparent) | Ration items (`RATION_SPRITE`, type 2) |
| `sprites/entities/items/battery.png` | 16×16 | 1×1 | (0.5, 1.0) | No | No (transparent) | Battery items (`BATTERY_SPRITE`, type 3) |
| `sprites/entities/reactor.png` | 32×32 | 2×2 | (0.25, 1.0) | No | No (transparent) | Reactor decorations (`REACTOR_SPRITE`) |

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
  from `assets/sprites/tiles/`. A missing required tile sprite leaves that
  visual on its color style and prints a warning; it never panics or makes a
  tile invisible. `machine_off.png` is **optional**: when it is missing, an
  unpowered machine is drawn as the normal machine look darkened instead, and
  no warning is printed.
- Cable variant sprites live in `assets/sprites/tiles/cable/`, one file per
  connection mask (see [`cable_mask`] and [`cable_variant_file_name`]).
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

  Alignment rule (all 16×16 and opaque):
  - horizontal arms cover rows 6–10 and touch x = 0 and/or x = 15;
  - vertical arms cover columns 6–10 and touch y = 0 and/or y = 15;

  This keeps cable runs that turn or branch seamlessly joined. The `cable/`
  folder is optional: when it is absent there are no warnings and cables fall
  back to `cable.png`; when present, one warning is printed per missing
  variant file.

- **Tile layer order** (for docs and the construction ticket): underlay
  (`Ground` or `Space`, map-wide) → optional `Subfloor` → `Floor` → a thing
  on the floor (`Wall`, `Door`, `Airlock`, `Machine`, `Storage`, `Cable`).
  The top layer is the tile's `TileKind`. The per-tile subfloor flag says
  whether a subfloor lies under whatever is on top. Ground, Space and
  Subfloor sprites are optional: when missing, the tile draws its fallback
  color (`ground.png` → `#6B5236`, `space.png` → `#0B0D14`,
  `subfloor.png` → `#3A3D44`) with no warning.

- Entity sprites are loaded by
  [`SpriteRenderer::register_default_sprites`](crate::render::graphics::sprite_renderer::SpriteRenderer::register_default_sprites)
  from `assets/sprites/`. A missing entity sprite falls back to the generic
  sprite (`item.png` for ids 6–8, `crew.png` for ids 9–10) and prints a
  warning; no entity becomes invisible.
- Item sprite IDs are chosen by [`item_sprite`](crate::game::engine::item_sprite):
  type 1 → wrench (6), type 2 → ration (7), type 3 → battery (8), anything else → item (4).
- Crew sprite IDs are chosen from the crew's [`CrewRole`](crate::game::world::CrewRole):
  engineer → engineer (9), quartermaster → quartermaster (10), no role → crew (3).

## Sizes

| Kind | Pixel size | Size in tiles |
|------|------------|---------------|
| Tiles | 16×16 | 1×1 |
| Items | 16×16 | 1×1 |
| Player, crew, role crew | 16×24 | 1×1.5 |
| Reactor | 32×32 | 2×2 |

## Replacing art

1. Keep the file names and pixel sizes exactly as listed above.
2. Draw pixel art at 16 px per tile.
3. Entities (player, crew, items, reactor) should have a **transparent**
   background; tiles must be **opaque**.
4. Player and crew sprites are mirrored horizontally when the entity walks
   left (the renderer handles this automatically).
5. After replacing files, re-run `cargo run --example render_demo_png --features graphics -- <output.png>`
   to regenerate the CI demo screenshot and confirm the result looks right.
