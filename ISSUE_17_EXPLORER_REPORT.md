# Explorer Report: Plan B (CPU Softbuffer Renderer) — Industry Standard Assessment

**Repo**: BenAgentCodingAccount/starstrata  
**Issue**: #17  
**Date**: 2026-11-06  
**Labels**: [subagent: explorer, industry-standard]

---

## Context: What Plan B Proposes

Based on the local repository (C:\devel\starstrata), Starstrata Phase 1 currently uses a **crossterm ASCII terminal renderer** (`src/render/terminal.rs`) — a character-grid, immediate-mode, CPU-only renderer drawing to the terminal alternate screen. The game loop (`src/main.rs`) runs at a fixed 10 Hz tick with a 10×10 tile map. Phase 2D (per `docs/PHASE1_ASSESSMENT.md`) proposes an optional 2D tilemap viewport using `pixels`/`wgpu`. Plan B (CPU softbuffer renderer) would replace or supplement this with a pure-CPU pixel buffer renderer using a crate like `softbuffer`, drawing pixels (not ASCII characters) each frame.

---

## (a) Industry Prevalence of CPU Software Rendering

**Verdict: Common in specific domains, rare for mainstream 3D games, but entirely normal for 2D/tile-based/roguelike/emulator games.**

### Shipped games / engines using pure CPU software rendering (no GPU):

| Domain | Example | Details |
|--------|---------|---------|
| **Roguelike / simulation** | **Dwarf Fortress (Steam edition, 2022+)** | Confirmed: "DF Steam ... had all OpenGL methods for rendering removed... only a software renderer; it doesn't use the GPU." (Reddit r/dwarffortress; Steam Community discussion). Runs entirely on CPU. |
| **Emulators** | Generic (NES, SNES, Game Boy, etc.) | The `pixels` Rust crate announcement explicitly cites emulators as a primary use case for a pixel frame buffer. |
| **UI toolkits** | Dear ImGui, many retained-mode GUI backends | Immediate-mode CPU rasterization is standard for in-game debug UI and tools. |
| **Early 2D engines** | Pre-GPU era (1980s–early 2000s) | Software rendering was the default before GPUs became ubiquitous. |
| **Terminal/TUI games** | Starstrata (current), crossterm-based games | Character-grid software rendering to a terminal buffer is CPU-only. |

### Why it's normal for Starstrata's class of game:

Starstrata is a tile-based, fixed-tick (10 Hz), space-station simulation — not a 60 FPS action game. CPU software rendering is the **default and standard** choice for this genre (roguelikes, base-builders, Dwarf Fortress-likes, turn-based strategy). The softbuffer crate's own README states it is designed for "drawing simple 2D scenes or GUIs, or as a fallback rendering path when a GPU isn't available."

**Prevalence rating: NORMAL / STANDARD for this genre.**

---

## (b) Immediate-Mode vs Retained-Mode 2D APIs

**Verdict: Immediate-mode is the norm for games; retained-mode is the norm for UI toolkits/web. Tile-based games overwhelmingly use immediate-mode per-frame drawing.**

### Definitions:

- **Immediate-mode**: Client calls `draw_rect`, `draw_text`, `draw_sprite` each frame; no persistent scene graph. Examples: Direct2D (Microsoft docs classifies it as immediate-mode), Dear ImGui, softbuffer (you get a `&mut [Pixel]` buffer and draw into it each frame), crossterm (current Starstrata approach).
- **Retained-mode**: Scene graph / sprite objects persist; renderer decides when to redraw. Examples: DOM (web), Qt QPainter scene graph, Unity GameObjects, Godot Node2D tree.

### Prevalence in games:

- **r/gameenginedevs**: "In all the videos I see about game engines they always use Dear ImGui and not a real retained [mode GUI]" — immediate-mode GUIs are ubiquitous in game engines; retained-mode GUIs are "rarely used" in game engines.
- **Microsoft Win32 docs**: "Direct2D is an immediate-mode API." Retained-mode APIs are simpler because the API manages state, but immediate-mode gives the client full control each frame.
- **Tile-based games**: Unity Tilemap, Godot TileMapLayer, MonoGame tilemaps — all draw tiles each frame (immediate-mode style). Retained scene graphs (Unity GameObjects, Godot nodes) are used for entities, but the tilemap itself is batched immediate-mode rendering.

### For Starstrata:

The existing `Renderer` trait (`draw(&grid, &viewport)`) is already **immediate-mode**: each tick, the grid is rebuilt and drawn. A softbuffer renderer would follow the same pattern — `draw_rect`, `draw_text`, `draw_tile` called each frame from the grid. This is the **normal, standard approach** for tile-based 2D games.

**Prevalence rating: Immediate-mode is NORMAL/STANDARD for tile-based 2D games; retained-mode is uncommon in this domain.**

---

## (c) Rust Softbuffer / tiny-skia / vello_cpu Production Usage

**Verdict: softbuffer, tiny-skia, and vello_cpu are production-ready, well-maintained crates — not experimental. pixels is production-ready but GPU-dependent.**

| Crate | Maintainer | Status | Production Use? | GPU Required? |
|-------|-----------|--------|-----------------|---------------|
| **softbuffer** | rust-windowing org (same as winit) | Production-ready. Tier 1: macOS (AppKit), Wayland, Win32, X11 (XCB/Xlib). Tier 2: Android, iOS, WASM, DRM/KMS, Orbital. MSRV 1.71. MIT/Apache-2.0. | Yes — Hackaday documents production use; compared favorably to minifb (which "occasionally segfaults"). | **No** — pure CPU. |
| **tiny-skia** | Community (servo.org docs) | Production-ready. Pure Rust, CPU-only 2D rendering, Skia subset. Described as "fastest software renderer in Rust." Used by `piet-tiny-skia`. | Yes — used in production Rust GUI stacks. | **No** — pure CPU. |
| **vello_cpu** | Linebender (vello project) | Production-ready. CPU-only renderer optimized for multithreading + SIMD. Described as "most mature choice when predictable CPU rendering, software rendering is needed." | Yes — part of the Linebender vello ecosystem. | **No** — pure CPU. |
| **pixels** | parasyte | Production-ready. GPU-accelerated pixel frame buffer. Used for emulators and prototyping. | Yes — emulators. | **Yes** — needs GPU/drivers. |
| **minifb** | emoon | Less reliable. softbuffer docs note minifb "occasionally segfaults and is missing key features." | Limited. | **No** — pure CPU, but lower quality. |

### Key softbuffer README quotes:

> "Softbuffer allows you to do this [render an image on the CPU] in a cross-platform manner... there are a few cases where it makes sense to render on the CPU, such as for learning purposes, drawing simple 2D scenes or GUIs, or as a fallback rendering path when a GPU isn't available."

> "Softbuffer should be used over pixels when its GPU-accelerated post-processing effects are not needed... more portable to installations that do not have access to hardware acceleration (e.g. VMs, older computers, computers with misconfigured drivers)."

**Rating: softbuffer/tiny-skia/vello_cpu are PRODUCTION-READY and NORMAL choices for CPU software rendering in Rust.**

---

## (d) CPU Rendering Performance Thresholds

**Verdict: CPU software rendering is practical for low-to-moderate resolutions and modest entity counts; becomes impractical at 4K+ or with high per-pixel complexity.**

### Frame budget:

- 60 FPS = **16.67 ms** per frame (Egmatic 2D performance guide).
- Starstrata currently runs at **10 Hz** (100 ms per tick) — a very generous budget.

### Concrete performance data points:

| Scenario | Resolution | Performance | Source |
|----------|-----------|-------------|--------|
| Isometric CPU renderer (optimized) | — | Hundreds of FPS on CPU | David Piuva's software renderer (dawoodoz.com) |
| Real-time software renderer with dynamic lights | 940×512 | ~13 ms/frame | GameDev.net forum (state-of-art in real-time software rendering) |
| Real-time software renderer | 1920×1080 | Limited (one dynamic light or fewer) | GameDev.net forum |
| 1080p color buffer (32 bpp) | 1920×1080 | ~7.9 MB framebuffer | InformIT |
| GPU vs CPU | — | GPUs "orders of magnitude faster" | Multiple sources (Reddit truegaming, GameDev.SE) |

### Where CPU rendering becomes impractical:

- **Resolution**: Above ~1080p, CPU fill rate becomes a bottleneck for full-screen redraws each frame. 4K (8.3 MP) at 60 FPS on CPU alone is generally impractical for complex scenes.
- **Entity count**: High counts of unique, animated sprites with per-pixel operations (alpha blending, lighting) overwhelm CPU. Tile-based games with static backgrounds + few moving entities are fine.
- **Per-pixel complexity**: Lighting, shadows, post-processing are CPU-unfriendly. Simple flat-colored tiles with blitting are CPU-friendly.

### Starstrata's situation:

- 10×10 tile map, 10 Hz tick — trivially within CPU limits even at 1080p.
- Even at 4K with a tile-based approach (drawing tile quads, not per-pixel), CPU rendering would likely be fine at 10–30 Hz.
- Becomes impractical only if targeting 60+ FPS at 4K with complex per-pixel effects.

**Rating: For Starstrata's scale (tile-based, low tick rate), CPU software rendering is WELL within practical limits.**

---

## (e) Cross-Platform Reliability of CPU Rendering

**Verdict: CPU rendering is MORE reliable than GPU rendering on VMs, headless servers, older hardware, and systems with broken/missing GPU drivers.**

### Platform support (softbuffer Tier 1):

| Platform | Tier | Guaranteed? |
|----------|------|-------------|
| macOS (AppKit) | 1 | ✅ |
| Wayland | 1 | ✅ |
| Win32 | 1 | ✅ |
| X11 (XCB/Xlib) | 1 | ✅ |
| Android NDK | 2 | Likely |
| iOS (UIKit) | 2 | Likely |
| WebAssembly | 2 | Likely |
| DRM/KMS, Orbital | 3 | Builds in CI |

### Advantages of CPU rendering:

- **No GPU driver dependency**: Works on VMs, older computers, misconfigured drivers. (Softbuffer README explicitly calls this out as an advantage over `pixels`.)
- **Headless servers**: CPU rendering works without a GPU. (Note: you still need some display server/compositor to present the buffer, but no GPU acceleration required.)
- **Predictable performance**: No driver stall, no shader compilation, no GPU vendor variance.

### GPU rendering problems (why CPU fallback matters):

- `pixels` crate: "The most common issue is having an outdated graphics driver installed on the host machine."
- VMs: GPU passthrough is complex; many consumer GPUs lack full virtualization support.
- Headless servers: Often no GPU at all; llvmpipe (CPU-based OpenGL) is the fallback but is slow.

**Rating: CPU rendering is HIGHLY RELIABLE cross-platform and MORE dependable than GPU rendering in problematic environments.**

---

## (f) Verdict: Is Plan B a Normal/Standard Approach?

### **YES — Plan B (CPU softbuffer renderer) is a normal, standard, and well-justified approach.**

### Reasoning:

1. **Genre alignment**: CPU software rendering is the standard for tile-based, roguelike, simulation games (Dwarf Fortress, emulators, early 2D engines). Starstrata is exactly this class of game.

2. **API pattern alignment**: Immediate-mode per-frame drawing (`draw_rect`, `draw_text` each frame) is the norm for 2D games; retained-mode scene graphs are rare in game engines. Starstrata's existing `Renderer` trait is already immediate-mode.

3. **Library maturity**: `softbuffer` (rust-windowing org, Tier 1 platforms, MSRV 1.71, MIT/Apache-2.0), `tiny-skia`, and `vello_cpu` are production-ready, not experimental. `softbuffer` is explicitly designed as a GPU-free fallback.

4. **Performance headroom**: At Starstrata's scale (10×10 tiles, 10 Hz), CPU rendering is trivially practical. Even 1080p at 10–30 Hz is well within CPU limits.

5. **Cross-platform reliability**: CPU rendering works on VMs, older hardware, and systems with broken GPU drivers — where `pixels`/`wgpu` would fail. This is a documented advantage of softbuffer over pixels.

### Recommendation:

Plan B is not just acceptable — it is the **textbook-standard choice** for this type of game. The only scenario where GPU rendering (`pixels`/`wgpu`) would be preferable is if Starstrata later targets 60 FPS at 1440p/4K with complex per-pixel effects, which is not indicated by the current design (fixed 10 Hz tick, tile-based simulation).

Plan B should proceed. If GPU acceleration is desired later, it can be added as an optional renderer backend behind the same `Renderer` trait (as already suggested in Phase 2D of PHASE1_ASSESSMENT.md), keeping softbuffer as the reliable CPU fallback.

---

## Sources

- Dwarf Fortress software renderer (no GPU): Reddit r/dwarffortress, Steam Community discussion
- softbuffer README & platform tiers: github.com/rust-windowing/softbuffer
- tiny-skia: crates.io/tiny-skia, servo.org/tiny_skia docs
- vello_cpu: crates.io/vello_cpu, linebender.org blog
- pixels: crates.io/pixels, users.rust-lang.org announcement
- minifb limitations: github.com/rust-windowing/softbuffer (README comparison)
- Immediate vs retained mode: Microsoft Win32 docs, r/gameenginedevs, Wikipedia "Immediate mode (computer graphics)"
- Performance: GameDev.net "State-of-art in real-time software rendering", dawoodoz.com, Egmatic 2D performance guide (16.67ms frame budget)
