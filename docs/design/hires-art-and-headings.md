# Higher-resolution art, bigger window and headings

Planned with the maintainer. Each step below is one PR. Under Rule 0, every PR also splits the oversized files it touches.

## Decisions

| Topic | Decision |
|---|---|
| Window | Opens at about 85% of the monitor it opens on (today: a fixed 800×600). |
| Start zoom | 12 tiles each way from the player along the window's **longer** axis (25 tiles across). |
| Art resolution | **32 px per tile** (2× today's 16 px). Items keep their proportion of the tile; characters become 32×48 and the reactor 64×64. |
| Stand-in art | Planned: upscale the 16 px art at load until the new art arrived. Not needed: the new set came first. |
| New art | Commissioned with `docs/art/gemini-art-prompt.md` (135 files, explicit names and sizes). |
| Headings | Four: N, E, S, W. **S is the default.** For a character, S faces the viewer. For an object, S means its front faces south. |
| `oriented` (defs) | Per kind: the thing's behaviour depends on its heading. Default false; true for characters. |
| `sprite_per_heading` (defs) | Per kind: drawn differently per heading. Default false. The two flags are independent (all four combinations are valid). |
| Sprite set | `_s`, `_n`, `_e` images. West is a mirrored `_e` by default. A kind may opt into its own `_w` image (`mirror_west: false`), which costs nothing at draw time. |
| Storage | A thing with no heading, or at its default heading, stores nothing. Each `TileMap` keeps a sparse map holding only non-default headings, and changing a tile resets its heading. Characters carry a `Heading` component. |
| Placing | A built oriented thing turns its default (south) side **toward its builder**: its heading is the opposite of the builder's facing. A builder facing east, building on the tile to their east, gets a thing facing west. |
| Behaviour by heading | A kind's directional behaviour (which neighbour it feeds, takes from, and so on) is defined for the default heading, as a list per local direction. The engine rotates that list by the thing's heading. None is implemented yet; the rotation helper and its tests come with the data model. |

## Order

1. **Art prompt** (`docs/art/gemini-art-prompt.md`, done). Done first, so the art is made while the engine work happens.
2. **Window and start zoom** (done). Size the window to about 85% of the monitor, and fit 25 tiles along the longer axis at startup. `main.rs` was split into `src/app/` as part of this.
3. **Texels per tile, and the new art** (done). The art arrived before this step, all native 32 px, so the stand-in upscaler was never built.
   - The renderers already sized sprites in tiles (`SpriteDef::size_tiles`), and the atlas packs any size, so the 32 px art drops in.
   - The delivered set replaces the 16 px files. Kinds drawn per heading load their `_s` image until step 5 (`SpriteLoader::load_kind_sprite`).
   - `tests/integration/assets/sprite_set.rs` checks the set against the prompt's spec.
   - `tilemap_renderer.rs` and `sprite_renderer.rs` are split into folders; the default sprites are a table.
4. **Heading data model** (done). `src/game/heading.rs`.
   - A `Heading` type, which replaced `Facing`.
   - `heading: (oriented, sprite_per_heading, mirror_west)` on tile and decoration defs (`HeadingDef`). Machine and helm have `sprite_per_heading`; nothing is `oriented` yet, since no directional behaviour exists.
   - The sparse tile heading map on `TileMap`, and the placement rule (`face_built_tile`, applied when a build finishes).
   - `Heading::to_world` and `to_local` turn a direction written for the default heading into the world one, and back.
   - SAVE_VERSION 15: grid records keep `tile_headings`, and entity records keep a `Heading`.
5. **Drawing by heading.**
   - Load `<name>_{s,n,e[,w]}.png`, mirror west, and draw characters and oriented tiles by heading.
   - A kind without heading art falls back to its single sprite.
   - Split `snapshot.rs` as it gains heading data.
6. **New art drop-in** (done in step 3). Remaining: load the art that has no game use yet (pipes, cyborgs, the medic, more items) with the features that need it.
