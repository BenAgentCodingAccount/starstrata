# Implementation Plan C — macroquad Immediate-Mode Renderer (Issue #17)

**Project:** Starstrata (local: `C:\devel\starstrata`, repo: `https://github.com/BenAgentCodingAccount/starstrata`)
**Issue:** #17 — custom 2D graphics engine MVP
**Plan:** C of 3 (Plan A = wgpu, Plan B = softbuffer, Plan C = macroquad)
**Status:** Research & design only — NO source files modified
**Label for GitHub comment:** `[subagent: fixer, plan-C-macroquad]`
**Date:** Fri Nov 06 2026

---

## Executive Summary

Plan C proposes using **macroquad** as the primary 2D renderer. macroquad is a simple cross-platform game library inspired by raylib, built on miniquad. It provides an immediate-mode rendering API (`draw_rectangle`, `draw_text`, `draw_texture`, `draw_line`, `draw_circle`) with automatic geometry batching. Crucially, macroquad is a **full game loop framework**, not just a rendering crate — it owns the frame loop via `#[macroquad::main]` async main and `next_frame().await`. This is the key architectural differentiator from Plans A and B and the source of Plan C's biggest integration risk.

This plan is **design only**. No code files are modified.

---

## (a) Technology Stack

| Layer | Crate | Role | License | Notes |
|-------|-------|------|---------|-------|
| Primary renderer | `macroquad` "0.4" | Immediate-mode 2D drawing, window, frame loop, asset loading | MIT OR Apache-2.0 | Built on miniquad; owns `#[macroquad::main]` + `next_frame().await` |
| Underlying graphics | `miniquad` (transitive via macroquad) | GPU abstraction backend (Vulkan/Metal/DX12/GL) | MIT OR Apache-2.0 | macroquad handles backend selection; Starstrata code never imports miniquad directly |
| Windowing | `winit` (transitive via macroquad) | Window creation and event handling | MIT OR Apache-2.0 | Owned by macroquad; not imported directly by Starstrata |
| Font/text | macroquad built-in `Font` + `draw_text` | Bitmap font rendering | Bundled with macroquad | No separate font crate needed for MVP |
| Image loading | macroquad `load_texture` | PNG sprite/tile atlas loading | Bundled with macroquad | Uses `image` crate transitively |
| Math | `macroquad::math::Vec2`, `Rect` | 2D vector/rect math | Bundled with macroquad | |
| Simulation | `game/` module (existing) | Pure tick-based simulation, bevy_ecs | — | Zero rendering deps (Rule #1) |

**Cargo.toml changes (Plan C):**
```toml
[dependencies]
macroquad = "0.4"   # primary renderer + window + frame loop

[features]
default = []
graphics = ["macroquad"]   # feature-gate so cargo test stays headless
```

macroquad pulls in miniquad, winit, and platform-specific backends automatically. Starstrata source code imports only `macroquad`.

---

## (b) Trait / Snapshot Design Decision

### Decision: Option (b) — Thin adapter exposing macroquad drawing through a `GraphicsRenderer` trait, with main.rs driving the fixed-timestep tick

**Recommended:** Option (b).

| Option | Description |
|--------|-------------|
| **(a) Run macroquad's async loop as the game loop** | `#[macroquad::main]` drives everything. Inside the macroquad frame loop, accumulate wall-clock time and call `engine.tick()` when enough has elapsed. Feed `RenderSnapshot` to macroquad drawing each frame. |
| **(b) Thin adapter exposing macroquad drawing via `GraphicsRenderer` trait; main.rs drives fixed tick** | Write a `MacroquadRenderer` struct implementing a new `GraphicsRenderer` trait. `main.rs` owns the fixed-timestep loop, calls `engine.tick()`, builds `RenderSnapshot`, then calls `renderer.draw(&snapshot)`. The macroquad frame is driven from within `draw()` via `next_frame().await` — **but this is not directly possible** because `next_frame().await` must run inside the `#[macroquad::main]` async context. |

### PROS and CONS

**Option (a) — macroquad owns the loop:**

PROS:
- Natural fit for macroquad — it is designed to own `#[macroquad::main]` and `next_frame().await`
- No fighting the framework; `clear_background()`, `draw_*()`, `next_frame().await` all work as intended
- Automatic geometry batching works within a single frame
- Built-in input handling (`is_key_pressed`, `mouse_position()`) available without crossterm
- Simplest code path — no adapter bridging two event loops

CONS:
- **macroquad's frame rate (typically 60 FPS) drives timing, not Starstrata's fixed 10 Hz tick** — must layer fixed-tick logic inside the macroquad loop (see §c)
- `main.rs` no longer owns the game loop; macroquad's `#[macroquad::main]` replaces it
- Signal handling (SIGINT/SIGTERM) must integrate with macroquad's async context instead of `signal_hook::flag` in a sync loop
- Harder to unit-test the renderer in isolation — macroquad requires a window and GPU context
- The `Renderer` trait (`draw(&[Vec<char>], &Viewport)`) is character-grid based; macroquad draws primitives — a new trait or adapter is needed regardless

**Option (b) — main.rs drives fixed tick, macroquad as drawing adapter:**

PROS:
- Preserves the existing fixed-timestep architecture in `main.rs` (10 Hz ticks, `Instant`-based)
- Simulation stays in control of when ticks occur; renderer is a passive consumer
- Easier to reason about tick determinism — tick happens, then draw, exactly as today
- `GraphicsRenderer` trait can mirror the existing `Renderer` trait's object safety and read-only contract

CONS:
- **Fundamental mismatch**: macroquad's `next_frame().await` is async and must run inside `#[macroquad::main]`. It cannot be called from a synchronous `main.rs` loop. There is no clean way to "drive" macroquad from an external sync loop.
- Would require running macroquad's async loop on a separate Tokio task and coordinating frame boundaries via channels — complex, fragile, and not supported by macroquad's design
- Essentially forces option (a) anyway, just with extra indirection

### Recommendation Justification

**Option (a) is the only viable choice for macroquad.** macroquad is a framework, not a library. Its `#[macroquad::main]` macro generates an async `main` that runs the user's async function in a loop calling `next_frame().await`. You cannot call `next_frame().await` from outside that context, and you cannot drive macroquad's frame loop from an external synchronous loop.

Therefore Plan C adopts **option (a)**: `#[macroquad::main]` drives the loop, and fixed-tick logic is layered inside it (detailed in §c). A `GraphicsRenderer` trait is still defined (for abstraction and testability of the drawing logic), but it is implemented by `MacroquadRenderer` and called from within macroquad's frame loop, not from `main.rs`.

---

## (c) Macroquad Loop Integration Strategy (THE KEY RISK)

This is the differentiator and biggest risk of Plan C. It must be addressed in detail.

### The Problem

Starstrata's current architecture (from `main.rs`):
1. Fixed 10 Hz tick loop using `Instant` + `thread::sleep`
2. `engine.tick()` advances simulation one discrete step
3. Renderer draws after each tick
4. `poll_input(0)` non-blocking input between ticks
5. Signal handlers set an atomic `SHUTDOWN` flag checked at loop top

macroquad's architecture:
1. `#[macroquad::main]` generates an async entry point
2. User's async function runs in a loop: `loop { ...; next_frame().await; }`
3. `next_frame().await` waits for the next display refresh (typically ~16.67 ms at 60 FPS)
4. macroquad handles window events, input, and GPU presentation internally
5. There is no way to pause or throttle `next_frame().await` to a custom rate

The two timing models are fundamentally incompatible:
- Starstrata: **simulation-driven** fixed 10 Hz ticks; rendering is a post-tick side effect
- macroquad: **display-driven** variable frame rate; simulation would be a sub-task inside each frame

### Integration Options

#### Option C1: Fixed tick inside macroquad's frame loop (RECOMMENDED)

Structure:
```rust
#[macroquad::main]
async fn main() {
    let mut engine = GameEngine::new_with_test_room();
    let mut renderer = MacroquadRenderer::new();
    let tick_duration = Duration::from_secs_f64(1.0 / 10.0);
    let mut last_tick = Instant::now();
    let mut accumulator = Duration::ZERO;

    loop {
        // macroquad drives frame timing (~60 FPS)
        let frame_time = // measure time since last frame
        accumulator += frame_time;

        // Fixed tick: simulate as many ticks as needed
        while accumulator >= tick_duration {
            // Poll input (macroquad input API or crossterm — see below)
            engine.tick();
            accumulator -= tick_duration;
        }

        // Build snapshot from post-tick state
        let snapshot = build_snapshot(&engine);

        // Draw with macroquad immediate-mode API
        renderer.draw(&snapshot);

        next_frame().await;
    }
}
```

PROS:
- macroquad's frame loop runs naturally; `next_frame().await` works as designed
- Automatic geometry batching within each macroquad frame
- Fixed 10 Hz simulation preserved via accumulator pattern (standard game dev technique)
- Render draws every frame (~60 FPS), but simulation ticks at fixed 10 Hz — matches the determinism report's finding that repeated draws of the same snapshot are idempotent if read-only
- Interpolation between snapshots is possible (sub-tick rendering for smooth movement) though not required for MVP

CONS:
- **Input handling conflict**: macroquad has its own input API (`is_key_pressed`, `get_char_pressed`). Starstrata currently uses crossterm `poll_input`. Cannot use both simultaneously on the same terminal/window. Must choose macroquad input for the graphics build.
- **Signal handling**: `signal_hook::flag::register(SIGINT)` sets an atomic flag, but macroquad's `next_frame().await` is a blocking async wait. The signal handler sets the flag, but the loop won't check it until `next_frame()` returns (up to ~16 ms delay — acceptable).
- **No `thread::sleep` between ticks**: macroquad's frame loop runs at display refresh rate, not at tick rate. The accumulator handles this, but the loop spins at 60 FPS even when only ticking at 10 Hz. This is normal for game loops and not a problem.
- **Snapshot staleness**: between ticks, the same `RenderSnapshot` is drawn multiple times. This is fine (idempotent, read-only) but means the renderer holds a snapshot that may be up to 100 ms stale.

#### Option C2: Run macroquad loop as a sub-task; external sync loop drives ticks

Structure:
- `main.rs` runs the fixed-tick sync loop as today
- macroquad runs on a separate Tokio task, rendering whatever snapshot is latest
- Communication via `Arc<Mutex<Option<RenderSnapshot>>>` or a channel

PROS:
- Preserves `main.rs` architecture unchanged
- Fixed tick timing is exactly as today

CONS:
- **Not supported by macroquad**: `next_frame().await` must be called from the `#[macroquad::main]` async context. Spawning macroquad on a separate task is not how macroquad is designed to work.
- Frame synchronization between the sync tick loop and async render loop is complex and race-prone
- Would require a custom async runtime inside `main()`, fighting macroquad's `#[macroquad::main]`
- Effectively re-implements option C1 with more complexity and less reliability

**Verdict: Option C2 is not viable.** macroquad does not support being driven from an external synchronous loop. Option C1 is the only practical path.

### Detailed Integration Design for Option C1

**File:** `src/main.rs` (graphics build, feature-gated)

```rust
#[macroquad::main]
async fn main() {
    // ... init engine, renderer, tick timing ...
    loop {
        // 1. Poll input via macroquad API
        // 2. Fixed tick with accumulator
        // 3. Build RenderSnapshot
        // 4. renderer.draw(&snapshot)
        // 5. next_frame().await
    }
}
```

**Input handling:** Replace crossterm `poll_input` with macroquad's `is_key_pressed(KeyCode::W)` etc. The `StarstrataInput` enum stays; only the polling mechanism changes. crossterm is dropped entirely for the graphics build.

**Signal handling:** Keep `signal_hook::flag` atomic flag. Check at top of macroquad loop. `next_frame().await` delay of up to ~16 ms before shutdown is noticed — acceptable for a game loop.

**Tick determinism:** The accumulator pattern with `engine.tick()` called exactly when `accumulator >= tick_duration` preserves deterministic tick ordering. Between ticks, `RenderSnapshot` is rebuilt from `&self` getters (Rule #1 compliant — read-only, no `&mut` to game state).

**Interpolation (future, not MVP):** For smooth sub-tick movement, store `previous_snapshot` and `current_snapshot`, interpolate player position by `accumulator / tick_duration`. This is a Phase 2 enhancement.

---

## (d) File Creation / Modification List

### New files

| File | Purpose |
|------|---------|
| `src/render/snapshot.rs` | `RenderSnapshot` struct + `build_snapshot(&engine) -> RenderSnapshot` function. Row-major tile data, player position, tick count, entity list sorted by layer+id. |
| `src/render/macroquad_renderer.rs` | `MacroquadRenderer` struct implementing `GraphicsRenderer` trait. Wraps macroquad `draw_rectangle`, `draw_text`, `draw_texture`, `draw_line`, `draw_circle`. Texture atlas loading and management. |
| `src/render/graphics.rs` | `GraphicsRenderer` trait definition (`draw(&RenderSnapshot)`, `resize`, `width`, `height`). Object-safe trait mirroring `Renderer` but for immediate-mode 2D. |
| `src/render/mod.rs` (modified) | Add `pub mod snapshot;`, `pub mod graphics;`, `pub mod macroquad_renderer;`. Re-export `GraphicsRenderer`, `RenderSnapshot`, `MacroquadRenderer`. |
| `assets/fonts/default.ttf` | OFL-licensed font for `draw_text` (macroquad can load TTF at runtime via `load_font`). |
| `assets/sprites/tiles/wall.png` | Wall tile sprite (32×32 placeholder). |
| `assets/sprites/tiles/floor.png` | Floor tile sprite (32×32 placeholder). |
| `assets/sprites/entities/player.png` | Player `@` sprite (32×32 placeholder). |

### Modified files

| File | Change |
|------|--------|
| `Cargo.toml` | Add `macroquad = "0.4"` dependency; add `graphics` feature gate |
| `src/main.rs` | Add `#[macroquad::main]` async main (feature-gated behind `graphics`), replace crossterm loop with macroquad frame loop + fixed-tick accumulator |
| `src/lib.rs` | No change (render module already public) |

### Not created (out of scope for Plan C)
- No `src/graphics/` directory — render code stays in `src/render/` alongside existing terminal renderer
- No `RenderBackend` trait abstraction (that's Plan B's approach)
- No offscreen/image-buffer backend (macroquad has no headless mode — see §g)

---

## (e) Step-by-Step Implementation Order

### Step 1 — Add macroquad dependency and feature gate
- Add `macroquad = "0.4"` to `Cargo.toml`
- Add `graphics = ["macroquad"]` feature; `default = []`
- Verify `cargo build` (no features) still compiles headless
- Verify `cargo build --features graphics` compiles with macroquad

### Step 2 — Create `RenderSnapshot` (`src/render/snapshot.rs`)
- Define `RenderSnapshot` with: `tile_map: &TileMap` (or cloned `Vec<TileKind>`), `player_position: Option<Position>`, `tick_count: u64`, `entities: Vec<RenderEntity>`
- Define `RenderEntity`: `kind: EntityKind` (Wall/Floor/Player), `position: Position`, `layer: u8`
- Implement `build_snapshot(engine: &GameEngine) -> RenderSnapshot` — iterates tile map row-major, adds player entity, sorts entities by `(layer, entity_id)`
- Add unit test: snapshot determinism (two runs → identical snapshot)

### Step 3 — Define `GraphicsRenderer` trait (`src/render/graphics.rs`)
- Trait: `draw(&mut self, snapshot: &RenderSnapshot)`, `resize(w, h)`, `width()`, `height()`
- Object-safe (no `async` methods, no `Self: Sized` restrictions)
- Kept separate from `macroquad_renderer.rs` for abstraction

### Step 4 — Create `MacroquadRenderer` (`src/render/macroquad_renderer.rs`)
- `new()` — loads textures: wall.png, floor.png, player.png via `macroquad::texture::load_texture`
- `draw(&mut self, snapshot)` — for each entity: `draw_texture` (tiles) or `draw_texture_ex` (player); `draw_text` for debug overlay
- `resize` / `width` / `height` — track window dimensions
- Use macroquad's `clear_background()`, `draw_rectangle`, `draw_circle`, `draw_line`, `draw_text` for MVP shapes

### Step 5 — Rewrite `main.rs` for macroquad (`#[macroquad::main]`)
- Feature-gate the macroquad main behind `#[cfg(feature = "graphics")]`
- Keep existing crossterm main as the default (non-graphics) build
- macroquad main: `loop { poll input; accumulator tick; build_snapshot; renderer.draw; next_frame().await }`
- Fixed 10 Hz tick via accumulator pattern inside macroquad loop
- Signal handler checks `SHUTDOWN` flag at loop top

### Step 6 — MVP shape drawing
- Rect: `draw_rectangle(x, y, w, h, color)` for walls/floors
- Circle: `draw_circle(x, y, radius, color)` for debug highlights
- Line: `draw_line(x1, y1, x2, y2, thickness, color)` for grid lines / selection
- Text: `draw_text(text, x, y, font_size, color)` for debug overlay (tick count, position)
- Tile atlas: wall.png / floor.png loaded once, drawn per tile via `draw_texture`
- Player sprite: player.png drawn at `player_position` via `draw_texture_ex`

### Step 7 — Headless test stub
- Since macroquad has no headless mode, create `tests/headless_graphics.rs` that is `#[cfg(not(feature = "graphics"))]` — i.e., it compiles and runs only when macroquad is NOT present, verifying the simulation layer alone is headless-viable
- Document that graphics tests require a display/CI runner with X11/Wayland/Windows/macOS

### Step 8 — Verification
- `cargo test` (default features) — all existing simulation tests pass, no macroquad
- `cargo build --features graphics` — compiles with macroquad
- `cargo clippy --features graphics -- -D warnings` — clean
- `cargo fmt --check` — clean
- Manual: run `cargo run --features graphics`, verify window opens, player moves with WASD at 10 Hz ticks

---

## (f) MVP Scope

| Feature | macroquad API | Status |
|---------|--------------|--------|
| Rect (filled) | `draw_rectangle(x, y, w, h, color)` | MVP |
| Circle | `draw_circle(x, y, radius, color)` | MVP |
| Line | `draw_line(x1, y1, x2, y2, thickness, color)` | MVP |
| Text | `draw_text(text, x, y, font_size, color)` | MVP (built-in font) |
| Tile atlas (Wall/Floor) | `load_texture("wall.png")`, `draw_texture` | MVP (2 tiles) |
| Player @ sprite | `load_texture("player.png")`, `draw_texture_ex` | MVP |
| Fixed 10 Hz tick | Accumulator inside macroquad loop | MVP |
| WASD input | `is_key_pressed(KeyCode::W)` etc. | MVP (macroquad input) |
| Window resize | `screen_width()`, `screen_height()` | Basic |
| Sub-tick interpolation | — | Deferred (Phase 2) |
| Multiple sprite atlases | — | Deferred (Phase 2) |
| Z-order layers | Simple layer field in RenderEntity | MVP (basic sort) |

Not in MVP: rich text layout, glyph atlas, hot-reloading, compute shaders, offscreen rendering, multiple viewport layers beyond basic tile/entity separation.

---

## (g) Headless Test Strategy

### Critical limitation: macroquad has NO headless mode

macroquad is designed exclusively for windowed display with a GPU context. It creates a window via winit and requires a display server (X11/Wayland on Linux, Windows, or macOS). There is no offscreen buffer, no software renderer, no headless backend.

### Strategy

| Test Category | Approach | Viable with macroquad? |
|---------------|----------|----------------------|
| Simulation determinism (existing) | `cargo test` default features, no macroquad | ✅ Yes |
| Snapshot determinism | Build `RenderSnapshot` from engine getters, serialize, compare | ✅ Yes (no macroquad needed) |
| Renderer output comparison | Render same snapshot twice, compare pixel buffers | ❌ No — macroquad requires window/GPU |
| Headless graphics test | Offscreen render, assert no panic, buffer not zeros | ❌ No — macroquad requires window/GPU |
| Render idempotence | Draw same snapshot M times, assert sim unchanged | ⚠️ Partial — needs window |
| `cargo test` on CI | Default features (no `graphics`) | ✅ Yes |

### Recommended CI matrix

```yaml
# Job 1: Headless simulation tests (always runs)
test-headless:
  runs-on: ubuntu-latest
  steps:
    - run: cargo test           # default features: no macroquad
    - run: cargo clippy -- -D warnings
    - run: cargo fmt --check

# Job 2: Graphics build (only compiles, doesn't run windowed tests)
test-graphics-compile:
  runs-on: ubuntu-latest
  steps:
    - run: cargo build --features graphics   # verifies compilation only

# Job 3: Windowed graphics test (optional, runners with display)
test-windowed:
  runs-on: ubuntu-latest
  if: runner.has-display
  steps:
    - run: cargo test --features graphics   # requires Xvfb or real display
```

For job 3 on Linux, use `xvfb-run` (virtual framebuffer) so macroquad can create a window without a physical display:
```bash
xvfb-run -a cargo test --features graphics
```

### Documentation of the limitation

Plan C must explicitly document that macroquad-based graphics tests cannot run on headless CI without a virtual framebuffer (Xvfb) or a real display. This is a fundamental limitation of macroquad vs. softbuffer (Plan B) which has zero-GPU headless support.

---

## (h) Risks & Mitigations

| Risk | Severity | Mitigation |
|------|----------|------------|
| **macroquad owns the frame loop; fixed 10 Hz tick must be layered inside `next_frame().await`** | High | Use accumulator pattern inside macroquad loop. Document clearly. Test that `tick_count` advances deterministically. |
| **macroquad has no headless mode — breaks headless CI** | High | Feature-gate `graphics` so `cargo test` (default) stays headless. Use Xvfb for windowed graphics CI jobs. Accept that macroquad graphics tests need a display. |
| **Input handling: crossterm vs macroquad conflict** | Medium | Drop crossterm for graphics build. Use macroquad's `is_key_pressed` API. `StarstrataInput` enum stays; only polling mechanism changes. |
| **Signal handling during `next_frame().await`** | Medium | `SHUTDOWN` atomic flag checked at loop top. Max delay ~16 ms (one frame). Acceptable for game loop. |
| **Terminal left in raw mode on crash** | Low (graphics build doesn't use crossterm raw mode) | macroquad manages its own window; no terminal raw mode involved. |
| **macroquad dependency bloat** | Medium | macroquad pulls miniquad, winit, platform backends. Feature-gated so default build is unaffected. |
| **Texture loading path at runtime** | Low | Assets loaded via `load_texture` at startup. Provide clear error messages if assets missing. |
| **Snapshot staleness (drawn up to 100 ms behind tick)** | Low | Read-only, idempotent. Documented in determinism report. Sub-tick interpolation deferred to Phase 2. |

---

## (i) Comparison Matrix vs Plan A (wgpu) and Plan B (softbuffer)

| Criterion | Plan C: macroquad | Plan A: wgpu | Plan B: softbuffer |
|-----------|-------------------|--------------|-------------------|
| **Primary role** | Full game framework (window + loop + renderer) | GPU abstraction only (renderer) | CPU window presentation only |
| **Owns frame loop?** | **Yes** (`#[macroquad::main]`, `next_frame().await`) | No — user drives loop | No — user drives loop |
| **Fixed 10 Hz tick integration** | Accumulator inside macroquad loop | Natural — user's sync loop calls `engine.tick()` then `renderer.draw()` | Natural — user's sync loop calls `engine.tick()` then `renderer.draw()` |
| **Renderer trait compatibility** | Difficult — macroquad's loop conflicts with external sync `Renderer` trait | Natural — `Renderer` trait, user calls `draw()` after tick | Natural — `Renderer` trait, user calls `draw()` after tick |
| **Immediate-mode API** | Yes (`draw_rectangle`, `draw_text`, etc.) | No — requires manual vertex buffers, shaders, render passes | No — CPU pixel buffer manipulation |
| **Built-in text** | Yes (`draw_text` with built-in font) | No — needs glyph_brush/glyphon + wgpu integration | No — needs fontdue + CPU rasterization |
| **Built-in shapes** | Yes (rect, circle, line) | No — must implement via triangles/lines in shaders | No — CPU pixel drawing |
| **Headless CI** | ❌ No — requires window/GPU/display | ❌ No — needs llvmpipe/headless EGL | ✅ Yes — pure CPU, no GPU |
| **Windowing** | Built-in (winit via macroquad) | Must add winit separately | Built-in (softbuffer handles window) |
| **Dependency tree** | Large (miniquad + winit + platform backends) | Largest (wgpu + naga + winit + ash + ...) | Small (softbuffer only) |
| **Compilation time** | Moderate | High | Low |
| **GPU required?** | Yes | Yes | No |
| **Cross-platform** | Yes (Windows, Linux, macOS, Web, Android, iOS) | Yes (desktop) | Yes (desktop) |
| **Best for** | Rapid MVP, immediate-mode simplicity, single developer | Maximum GPU control, complex shaders, multiple backends | Headless CI, low-end hardware, zero-GPU |
| **Rule #1 compliance** | ✅ Rendering outside `game/` module | ✅ Rendering outside `game/` module | ✅ Rendering outside `game/` module |
| **Rule #2 compliance** | ✅ Fixed tick via accumulator | ✅ Natural fixed tick | ✅ Natural fixed tick |

### Summary recommendation

Plan C (macroquad) is the **fastest path to a working visual MVP** — immediate-mode API means no shader code, no vertex buffer management, no render pass setup. Built-in `draw_text`, `draw_rectangle`, `draw_circle`, `draw_line` cover the full MVP scope out of the box.

The **trade-off** is macroquad's ownership of the frame loop. This makes the fixed 10 Hz tick integration more complex (accumulator pattern inside `next_frame().await`) and eliminates headless CI testing without Xvfb. Compared to Plan A (wgpu), macroquad is far simpler but less GPU-flexible. Compared to Plan B (softbuffer), macroquad provides immediate-mode primitives and built-in fonts but sacrifices headless CI viability.

**Plan C is recommended when:** the team wants a working visual prototype quickly, is comfortable with macroquad owning the frame loop, and can accommodate Xvfb for graphics CI.

**Plan C is NOT recommended when:** headless CI without Xvfb is a hard requirement, or when the team needs fine-grained GPU control (shaders, compute, multiple render targets).

---

## GitHub Posting Instructions

Post the full contents of this document as a comment on GitHub issue #17 at https://github.com/BenAgentCodingAccount/starstrata/issues/17, with the label:

```
[subagent: fixer, plan-C-macroquad]
```

No GitHub credentials are available in this environment, so posting must be done manually.

---

**End of Plan C.** No source files were modified during the preparation of this document.