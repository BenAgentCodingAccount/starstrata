# Higher-resolution art, bigger window and headings

Planned with the maintainer. Each step below is one PR. Under Rule 0, every PR also splits the oversized files it touches.

## Decisions

| Topic | Decision |
|---|---|
| Window | Opens at about 85% of the monitor it opens on (today: a fixed 800×600). |
| Start zoom | 12 tiles each way from the player along the window's **longer** axis (25 tiles across). |
| Art resolution | **32 px per tile** (2× today's 16 px). Items keep their proportion of the tile; characters become 32×48 and the reactor 64×64. |
| Stand-in art | Until the new art arrives, the old 16 px sprites are upscaled once **at load** with a pixel-art filter (Scale2x/EPX family), so there is no per-frame cost. A sprite that is already 32 px loads as it is. |
| New art | Commissioned with `docs/art/gemini-art-prompt.md` (135 files, explicit names and sizes). |
| Headings | Four: N, E, S, W. **S is the default.** For a character, S faces the viewer. For an object, S means its front faces south. |
| `oriented` (defs) | Per kind: the thing's behaviour depends on its heading. Default false; true for characters. |
| `sprite_per_heading` (defs) | Per kind: drawn differently per heading. Default false. The two flags are independent (all four combinations are valid). |
| Sprite set | `_s`, `_n`, `_e` images. West is a mirrored `_e` by default. A kind may opt into its own `_w` image (`mirror_west: false`), which costs nothing at draw time. |
| Storage | A thing with no heading, or at its default heading, stores nothing. Tiles keep a sparse per-grid map holding only non-default headings, like `tile_overrides`. Characters already carry `Facing`. |
| Placing | A built oriented thing turns its default (south) side **toward its builder**: its heading is the opposite of the builder's facing. A builder facing east, building on the tile to their east, gets a thing facing west. |
| Behaviour by heading | A kind's directional behaviour (which neighbour it feeds, takes from, and so on) is defined for the default heading, as a list per local direction. The engine rotates that list by the thing's heading. None is implemented yet; the rotation helper and its tests come with the data model. |

## Order

1. **Art prompt** (`docs/art/gemini-art-prompt.md`). Done first, so the art is made while the engine work happens.
2. **Window and start zoom.** Size the window to about 85% of the monitor, and fit 25 tiles along the longer axis at startup. Split `main.rs` (the graphics loop, input handler and mouse glue) as part of this.
3. **Texels per tile.**
   - Renderers size sprites in tiles, not pixels, so the source resolution no longer matters.
   - The sprite loader and GPU atlas accept 16 or 32 px art; 16 px art is upscaled at load.
   - Split `tilemap_renderer.rs`, `sprite_renderer.rs` and `sprite_loader.rs` along the way.
4. **Heading data model.**
   - A `Heading` type, unified with `Facing`.
   - `oriented`, `sprite_per_heading` and `mirror_west` in the defs files.
   - The sparse per-grid tile heading map, and the placement rule.
   - Local-direction rotation helpers.
   - A save version bump.
5. **Drawing by heading.**
   - Load `<name>_{s,n,e[,w]}.png`, mirror west, and draw characters and oriented tiles by heading.
   - A kind without heading art falls back to its single sprite.
   - Split `snapshot.rs` as it gains heading data.
6. **New art drop-in.** Load the delivered set, then delete the 16 px files and the upscaler's stand-in path once every file is native 32 px. Update `docs/sprites.md` to the new spec.
