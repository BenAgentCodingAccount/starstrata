# Starstrata Asset Pipeline & Text Rendering Plan (Issue #17)

**Status**: Research & design only — no code changes made.  
**Label for GitHub comment**: `[subagent: fixer, asset-pipeline]`  
**Related files reviewed**: `src/render/viewport.rs`, `src/render/terminal.rs`, `src/render/mod.rs`, `src/render/input.rs`, `src/game/world.rs` (`TileKind`, `TileMap`), `src/game/engine.rs` (`GameEngine`, `TickSystem`), `src/game/test_room.rs`, `src/main.rs`, `src/lib.rs`, `Cargo.toml`, `starstrata.toml`, `docs/superpowers/specs/2026-11-05-starstrata-architecture-design.md`, `docs/PHASE1_ASSESSMENT.md`

---

## Executive Summary

Starstrata is currently Phase 1: a pure simulation (`game/`) with a crossterm terminal ASCII renderer (`render/`). Issue #17 asks for a custom 2D graphics engine MVP: basic shapes (rect, circle, line) + text rendering to a window or offscreen buffer. This plan addresses text rendering crate selection, sprite/atlas management, asset directory structure, layer/z-order rendering, headless/offscreen strategy, font licensing, and how `RenderEntity.sprite` maps to GPU textures.

Architectural constraints to honor (AGENTS.md / CLAUDE.md):
- **Rule #1**: `starstrata_core` (and by extension the `game/` simulation module) must never import rendering/windowing/UI deps. Rendering lives behind a viewport/renderer abstraction that consumes read-only world snapshots.
- **Rule #2**: No frame delta-time into simulation systems; fixed ticks only.
- **Rule #3**: ECS data-driven; systems perform single well-defined transformations.

Therefore the 2D engine must sit entirely in a **new render/viewport layer** (e.g. `src/graphics/` or `src/render/wgpu/`), separate from `game/`, implementing a `Renderer`-like trait that the simulation drives via tick snapshots.

---

## (a) Text Rendering Crate Comparison

Four crates were evaluated. A summary matrix, then per-crate detail.

| Crate | Role | GPU cache? | Layout (wrap/align)? | wgpu integration | Maintenance / maturity | Best fit for Starstrata |
|-------|------|------------|----------------------|------------------|------------------------|-------------------------|
| **rusttype** | TTF rasterizer + GPU glyph cache | Yes (own cache) | Basic | Community examples; no official wgpu binding | **Seeking new maintainer** (Reddit 2022) | Avoid — unmaintained |
| **ab_glyph** | Low-level glyph rasterization + metrics | No (primitive only) | None | None (building block) | Actively maintained | Use only if building a custom cache |
| **glyph_brush** | GPU cached text rendering (builds on ab_glyph) | Yes — dynamic GPU texture atlas | Basic (single-line, mixed fonts) | Render API agnostic; `wgpu_glyph` and `wgpu_text` are wgpu wrappers | Actively maintained | Strong candidate for GPU path |
| **fontdue** | no_std TTF/OTF parser + rasterizer + layout | No (CPU raster only) | Yes (wrap, align, line breaking) | None — outputs CPU glyph bitmaps | Actively maintained; fast ("fastest font renderer") | Strong candidate for CPU/offscreen path; pair with a custom atlas upload |
| **cosmic-text + glyphon** | Layout engine (cosmic-text) + wgpu renderer (glyphon) | Yes (dynamic atlas via etagere) | Full (rich text, shaping via rustbuzz) | Native wgpu | Newer, actively developed | Premium option if rich text needed |

### Recommendation: tiered approach

**MVP (Phase 2D — 2D tilemap viewport):** Use **glyph_brush** via **wgpu_glyph** (or `wgpu-text`) for the GPU path. It gives a dynamic GPU glyph texture atlas, render-API-agnostic rasterization, and draw caching — exactly what a 2D tilemap viewport needs. ab_glyph (which glyph_brush is built on) is actively maintained; rusttype is not.

**Headless / offscreen / CPU fallback:** Use **fontdue** for rasterization into CPU pixel buffers, then upload to a texture or blit via softbuffer. This keeps headless CI free of GPU/windowing dependencies.

**Do not use rusttype** for new code: it is looking for a new maintainer.

### Integration with each backend

| Backend | Text approach |
|---------|---------------|
| **wgpu** | `glyph_brush` (via `wgpu_glyph`/`wgpu-text`) managing a GPU glyph atlas texture; issue draw calls as textured quads in the same render pass as sprites. |
| **pixels** | `fontdue` rasterizes glyphs to CPU alpha8/rgba8 bitmaps; upload to the pixels framebuffer as a texture/atlas and blit glyph quads, or draw directly into the pixels buffer. |
| **softbuffer** | `fontdue` rasterizes to CPU buffer; softbuffer presents that buffer to a window. No GPU involved — ideal for headless/CI and low-end machines. |
| **Offscreen (headless CI)** | Same fontdue + softbuffer path with an in-memory `ImageBuffer` (image crate) instead of a window; assert pixel snapshots or just verify no panic. |

### Key design notes for text
- Text is not part of `starstrata_core`. The simulation provides strings (e.g. debug overlay text) as read-only data; the viewport layer owns font loading, glyph caching, and layout.
- Keep a single `Font` handle shared across the frame; batch text draw calls by font+texture to minimize atlas rebinds.
- For pixel-perfect UI text at fixed UI scale, rasterize at the target UI resolution rather than scaling a low-res glyph.

---

## (b) Sprite Atlas Design

### Terminology
- **SpriteId** — opaque handle to a sprite (sub-rectangle within an atlas). Used by `RenderEntity.sprite`.
- **TileId** — opaque handle to a tile graphic in the tile atlas (subset of sprite atlas or separate).
- **MeshId** — opaque handle to GPU vertex/index buffer geometry (quad, line, circle) used by the RenderBackend abstraction.

### Atlas structure
A **texture atlas** packs many sprite images into one GPU texture to minimize bind/switch cost. Each atlas entry stores:
- `uv_rect` (normalized texture coords)
- `size` (logical pixel size of the sprite)
- `origin` (pivot, default top-left or center)

### Atlas tiers (recommended)
1. **Tile atlas** — static, packed at load time from `assets/sprites/tiles/*.png`. Looked up by `TileKind` → `TileId`. Since `TileKind` currently only has `Wall`/`Floor`, start with 2 entries; expand as `TileKind` grows (Door, Airlock, Machine, etc.).
2. **Sprite atlas** — dynamic or semi-dynamic, packed from `assets/sprites/entities/*.png`, `assets/sprites/items/*.png`, etc. Looked up by `SpriteId`.
3. **Glyph atlas** — managed by glyph_brush (dynamic, LRU eviction), separate from sprite atlas but sampled with the same textured-quad pipeline.

### Mapping `RenderEntity.sprite` → GPU texture/atlas entry
```
RenderEntity {
    sprite: SpriteId,        // handle → AtlasEntry { texture_handle, uv_rect, size, origin }
    position: Position,      // world tile coord (from simulation snapshot)
    layer: Layer,            // z-order (see section d)
    tint: Color,             // optional per-entity tint
}
```

Render flow per frame:
1. Take read-only snapshot of entities + positions from `game/` (ECS query).
2. For each entity, resolve `SpriteId` → `AtlasEntry` (texture + uv_rect).
3. Sort by `layer` (then by a stable tie-breaker such as entity id or y-position for isometric).
4. Group consecutive entries by texture/atlas to minimize bind changes.
5. Issue instanced or batched textured-quad draw calls.

### TileMap integration
`game/world.rs::TileMap` holds `TileKind` per cell. The viewport layer maintains a `TileKind → TileId` mapping. At render time, each cell emits a quad with its `TileId`'s atlas entry. Entities (`@` player, etc.) render on top via `SpriteId`.

### Atlas packing
Use a simple maximal-rects or skyline packer at asset load time. For MVP, a fixed-size atlas (e.g. 1024×1024 or 2048×2048) with all sprites at a canonical size (e.g. 32×32 px) is sufficient. Support atlas growth / multiple atlases as a future optimization.

---

## (c) Asset Directory Structure

Assets live at the repo root under `assets/`, mirroring the existing `starstrata.toml` convention (options file in cwd). Proposed layout:

```
starstrata/
├── assets/
│   ├── fonts/
│   │   ├── default.ttf          # bundled UI/default font (OFL — see section f)
│   │   └── mono.ttf             # optional monospace for debug overlay
│   ├── sprites/
│   │   ├── tiles/
│   │   │   ├── wall.png
│   │   │   └── floor.png
│   │   ├── entities/
│   │   │   └── player.png
│   │   ├── items/
│   │   └── ui/
│   ├── tilesets/
│   │   └── room_tiles.tsv       # optional tile kind → sprite mapping table
│   ├── audio/                   # future
│   └── data/
│       └── tile_defs.ron        # optional data-driven tile definitions
├── saves/                       # save files (Phase 2)
├── starstrata.toml              # options (existing)
└── Cargo.toml
```

### Asset loading at startup
1. Binary locates `assets/` relative to the executable (or cwd in dev). Provide a fallback search path list: `./assets`, `../assets`, and an env var `STARSTRATA_ASSETS_DIR`.
2. At engine init, load:
   - Font(s) into memory as `Vec<u8>` → create `ab_glyph`/`fontdue` `Font` handles.
   - Tile sprite PNGs → decode (image crate) → pack into tile atlas → upload to GPU texture → build `TileKind → TileId` map.
   - Entity sprite PNGs → pack into sprite atlas → `SpriteId` handles.
3. Return an `AssetStore` (or `RenderResources`) owned by the viewport/renderer, not by `game/`.

### Hot-reloading considerations
- For MVP: **no hot-reloading**. Load once at startup; simpler and deterministic (Rule #2).
- Future (Phase 2+): watch `assets/` with `notify`; on change, reload the affected PNG/font, repack the affected atlas region, and re-upload. Mark assets with a generation counter so renderers rebuild `SpriteId`/`TileId` mappings atomically. Avoid reloading mid-tick — apply on frame boundary to keep simulation deterministic.

---

## (d) Layer / Z-Order System for 2D

2D rendering requires deterministic draw order so, e.g., tiles draw before entities before UI text.

### Layer model
```
enum Layer {
    Background,   // e.g. parallax / sky
    TileMap,      // floor/wall tiles
    Entities,     // player, crew, objects
    Overlay,      // selection highlights, cursors
    UI,           // HUD, debug text
}
```

Each `RenderEntity` carries `layer: u8` (or the enum). Within a layer, sort by a stable secondary key (e.g. y-position for "painter's algorithm" isometric feel, then entity id).

### Render pass ordering
Per frame, after sorting:
1. Draw all `Background` quads.
2. Draw all `TileMap` quads (batched by tile atlas texture).
3. Draw all `Entities` quads (batched by sprite atlas texture).
4. Draw all `Overlay` quads.
5. Draw all `UI` quads + text (glyph atlas).

This is deterministic given the same input snapshot, satisfying tick determinism.

### Relation to TileMap
`TileKind` currently has no per-tile layer; all tiles share `Layer::TileMap`. Future `TileKind` variants (Door, Machine) remain in the tile layer unless given explicit layer data.

---

## (e) Headless / Offscreen Strategy (for testing without a window, headless CI)

The existing codebase already demonstrates headless determinism (`headless_dry_run_20_ticks` test in `engine.rs` runs 20 ticks with no crossterm calls). The render layer should extend this principle.

### Approach
- **Abstract over the presentation backend**: a `RenderBackend` trait with windowed (wgpu/pixels/softbuffer) and offscreen (in-memory buffer) implementations.
- **Offscreen implementation**: render into an in-memory `image::RgbaImage` (or raw `Vec<u8>` RGBA buffer) using the same code path as windowed (same shaders/rasterization, just a different target texture/framebuffer). No window, no winit, no GPU context required if using softbuffer/fontdue CPU path.
- **Headless CI test**: render a frame to an offscreen buffer, then either (a) compare against a stored baseline PNG (snapshot test), or (b) assert invariants (e.g. player glyph present at expected location, buffer not all zeros). No window creation → runs on CI machines without a display.

### Backend matrix

| Backend | Windowed? | GPU? | Headless CI viable? | Notes |
|---------|-----------|------|---------------------|-------|
| **wgpu** | Yes | Yes | Only with llvmpipe/headless EGL | Heavy; good for final desktop |
| **pixels** | Yes | Yes | Only with software fallback | Pixel-buffer API; good MVP |
| **softbuffer** | Yes | No (CPU) | Yes — present to window | Zero-GPU; simple |
| **Offscreen (image buffer)** | No | No (CPU) | **Yes** | Best for CI snapshot tests |

### Recommended MVP path
Start with **softbuffer** + **fontdue** for the MVP 2D engine: pure CPU, no GPU context, works headless, presents to a window when available. Add **wgpu** later (Phase 2D per PHASE1_ASSESSMENT) when GPU acceleration is needed. The `Renderer` trait abstraction keeps the swap clean.

---

## (f) Font Licensing Notes

Fonts are creative works; bundling a font in a game requires compliance with its license.

### Recommended license: SIL Open Font License (OFL) 1.1
- Widely used, community-approved, designed specifically for fonts.
- Permits free use, modification, and redistribution; fonts can be bundled in apps/games.
- **Key condition**: the font itself (or a modified version) cannot be sold *by itself*; it must be distributed as part of a larger software product. Also, if you distribute the font, you must include the copyright notice and license file (e.g. `OFL.txt`) alongside it.
- Good candidate bundled fonts: **Fira Sans**, **JetBrains Mono**, **Inconsolata**, **Source Sans Pro**, **DejaVu** (DejaVu is under its own permissive license, Bitstream Vera-derived).

### Avoid for bundling
- Proprietary/commercial desktop fonts (e.g. most fonts from Adobe Fonts, MyFonts) — require an embedded-app license.
- GPL-licensed fonts — copyleft may be problematic depending on how the game is distributed.

### Practical checklist for Starstrata
1. Pick an OFL font for `assets/fonts/default.ttf`.
2. Commit the font file **and** its `OFL.txt` license + copyright notice under `assets/fonts/`.
3. Add a `THIRD_PARTY_NOTICES.md` (or section in README) listing bundled fonts, authors, and licenses.
4. If a designer (@designer) wants a specific non-OFL font, procure an embedding license before bundling.

---

## How `RenderEntity.sprite` maps to GPU textures/atlas entries (summary)

```
RenderEntity.sprite : SpriteId
    └─→ SpriteAtlas::entry(sprite_id) : AtlasEntry
         ├─ texture: GPU texture handle (the atlas texture)
         ├─ uv_rect: (u0, v0, u1, v1) normalized coords within atlas
         ├─ size: logical pixel dimensions of the sprite
         └─ origin: pivot point (default top-left)
```

At draw time the renderer:
1. Looks up `SpriteId` → `AtlasEntry`.
2. Computes screen-space quad from `Position` + `size` + `origin` (world-to-screen via camera transform).
3. Passes `uv_rect` as vertex attributes; samples `texture` in the fragment shader.
4. Text rendering uses a separate glyph atlas (glyph_brush) sampled identically as textured quads, so sprites and text share one draw pipeline.

---

## Immediate next steps (no code changes in this plan)

1. Choose the MVP backend (recommend softbuffer + fontdue; wgpu deferred).
2. Add `assets/` directory with one OFL font + placeholder tile/entity PNGs.
3. Define `SpriteId`, `TileId`, `MeshId`, `Layer`, `RenderEntity` in the new render/graphics layer.
4. Implement atlas packing + GPU/CPU texture upload.
5. Implement the `Renderer`-trait 2D backend and an offscreen variant; add a headless CI snapshot test.
6. Post this plan as a comment on GitHub issue #17 with label `[subagent: fixer, asset-pipeline]`.

---

### Note on GitHub posting

I reviewed the local repo (git remote `https://github.com/BenAgentCodingAccount/starstrata.git`, issue #17 target) but no GitHub credentials are available in this environment (no `gh` CLI, no `GITHUB_TOKEN` env var, no stored git credentials). The full plan above is committed to `docs/ASSET_PIPELINE_PLAN.md` so it can be posted to issue #17 manually or once credentials are configured.
