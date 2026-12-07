# Determinism & Testing Impact Report — Custom 2D Graphics Engine (Issue #17)

**Project:** Starstrata (local: `C:\devel\starstrata`, repo: `https://github.com/BenAgentCodingAccount/starstrata`)
**Subagent role:** Observer — determinism & testing analysis
**Label for GitHub comment:** `[subagent: observer, determinism-testing]`
**Date:** Fri Nov 06 2026
**Status:** Research & analysis only — NO source files modified.

---

## Executive Summary

Introducing a custom 2D graphics engine per issue #17 **does not inherently break simulation tick determinism**, provided the renderer remains a strictly post-tick, read-only consumer of simulation snapshots (AGENTS.md Rule #1). The determinism risk is **not** in the renderer's drawing code, but in (a) any feedback path from renderer → input/game state, (b) non-deterministic snapshot construction (entity iteration order, TileMap clone order), and (c) headless CI breakage if the graphics backend requires a GPU context or display server.

Existing determinism tests (`deterministic_100_tick_sequence`, `headless_dry_run_20_ticks`, `fixed_interval_run_condition`) exercise only the simulation layer and remain valid unchanged. New test categories are needed for snapshot serialization determinism, renderer output comparison, and headless graphics testing.

---

## (a) Threat Model for Determinism Regression

| Threat vector | Determinism impact | Likelihood | Mitigation |
|---------------|-------------------|------------|------------|
| Renderer writes back to simulation state or input buffer | **Breaks** tick determinism (divergent runs) | Low if Rule #1 honored; High if feedback added | Keep renderer read-only; no `TickSystem` registration for rendering; never enqueue intents from render path |
| Non-deterministic snapshot construction (entity iteration order, hash map traversal) | **Breaks** snapshot equality across runs | Medium (bevy_ecs query order may vary) | Sort render entities by stable key (layer, then entity id / y-position); document deterministic order |
| TileMap clone order non-deterministic | **No impact** — row-major `Vec<TileKind>` is deterministic | Low | Already deterministic (row-major `y * width + x`) |
| Renderer runs more often than tick (60 FPS at 10 TPS) | **No state drift** if read-only; repeated draws of same snapshot are idempotent | Low | Enforce read-only snapshot; no mutable state in renderer between frames |
| Graphics backend requires GPU/display in CI | **Breaks headless CI** (test can't start) | High if wgpu/winit used without offscreen path | Use CPU offscreen backend (softbuffer + fontdue + image buffer) for CI; gate GPU backend behind feature flag |
| `debug!` / `println!` in tick path interleaved with render | Minor (output ordering, not state) | Low | Keep debug logging out of deterministic assertion path, or gate behind `--debug` flag |
| Signal during GPU/window init leaves terminal/raw mode dirty | UX breakage, not determinism | Medium (exacerbated by GPU) | Fix SIGINT handler (PHASE1_ASSESSMENT P0) before adding graphics layer |

**Key invariant:** The renderer must **never** be a `TickSystem`, must **never** receive `&mut` to game state, and must **never** enqueue `MoveIntent` or otherwise influence `input_buffer`. If any of these invariants are violated, `deterministic_100_tick_sequence` and `headless_dry_run_20_ticks` will fail intermittently.

---

## (b) Detailed Findings Table

### Existing determinism tests (src/game/engine.rs)

| # | Test | Lines | What it verifies | Relevance to graphics engine |
|---|------|-------|-----------------|------------------------------|
| 1 | `deterministic_100_tick_sequence` | 555–583 | Two engines, identical input sequence, 100 ticks each → identical final position (8,5), identical tick_count | Baseline: unchanged by graphics. Must still pass after renderer added. Renderer not involved. |
| 2 | `headless_dry_run_20_ticks` | 586–623 | Single engine, 20 ticks with synthetic input → final position (6,3), tick_count 20. No crossterm calls. | Proves headless sim determinism. Adding GPU/windowing deps must not break this test's ability to compile/run headless. |
| 3 | `fixed_interval_run_condition` | 657–693 | `RunCondition::FixedInterval(3)` system runs on correct ticks; 5 ticks complete | Unchanged by graphics. Registering a renderer as a system with FixedInterval would violate Rule #1. |

### Renderer / snapshot determinism (src/main.rs, src/render/)

| # | File:line | Observation | Determinism implication |
|---|-----------|-------------|------------------------|
| 4 | `src/main.rs:92` | `engine.tick()` called once per fixed timestep; renderer draws after every tick (and on every loop iteration via `renderer.draw`) | Renderer draws **after** tick; if loop renders multiple times per tick (60 FPS vs 10 TPS), same snapshot drawn repeatedly — idempotent if read-only. |
| 5 | `src/main.rs:110-138` | Grid built from `engine.tile_map()` (row-major) and `engine.player_position()` (single entity lookup by ID) | Snapshot construction is deterministic: row-major tile iteration + single position lookup. No hash-map ordering dependence. |
| 6 | `src/render/terminal.rs:16-34` | `Renderer` trait: `draw(&[Vec<char>], &Viewport)`, `resize`, `width`, `height` | Trait is object-safe and side-effect-free w.r.t. simulation. New 2D backend should implement same trait (or a `RenderSnapshot`-consuming trait). |
| 7 | `src/render/viewport.rs:12-15` | `Viewport { width, height }` derives `Debug, Clone, Copy, PartialEq, Eq` | Viewport is a plain value type — deterministic, no hidden state. |
| 8 | `src/game/world.rs:16-20` | `TileMap { width, height, tiles: Vec<TileKind> }`, row-major `index = y * width + x` | Clone/serialization order is deterministic (row-major). Safe for canonical hashing. |
| 9 | `src/game/engine.rs:390-394` | `player_position()`: `self.player.and_then(|e| self.ecs.get::<Position>(e)).copied()` | Direct entity-ID lookup — deterministic, no iteration. |
| 10 | `src/game/engine.rs:269-272` | MovementSystem queries `world.query::<(Entity, &mut Position, &Player)>().iter_mut(world).next()` | ECS query iteration order may not be guaranteed across runs; but only one player exists, so `.next()` is deterministic. Multi-entity rendering would need stable sort. |

### Canonical state hash (docs/PHASE1_ASSESSMENT.md §6.4)

| # | Location | Proposal | Renderer placement |
|---|----------|----------|-------------------|
| 11 | `docs/PHASE1_ASSESSMENT.md:167-181` | `tests/determinism_hash.rs`: two 1000-tick runs → `canonical_hash(&a) == canonical_hash(&b)` | **Renderer excluded.** Hash computed over simulation state only (tile_map + ecs + tick_count + input_buffer length). Renderer output is a derived view, not part of canonical state. |
| 12 | `docs/PHASE1_ASSESSMENT.md:168` | New integration test file `tests/determinism_hash.rs` | Renderer has no role in hash. If snapshot serialization is tested, it is a separate test category, not part of canonical hash. |

### Headless testability (Cargo.toml, ASSET_PIPELINE_PLAN.md)

| # | Location | Observation | CI impact |
|---|----------|-------------|-----------|
| 13 | `Cargo.toml:6-13` | Current deps: bevy_ecs, clap, crossterm, ron, serde, toml, signal-hook. **Zero GPU/windowing deps.** | `cargo test` runs headless today. Adding wgpu/winit/naga/glyphon would add GPU/display requirements unless gated. |
| 14 | `docs/ASSET_PIPELINE_PLAN.md:175-194` | Headless/offscreen strategy: abstract `RenderBackend`, offscreen `image::RgbaImage` buffer, CPU path via softbuffer + fontdue | Recommended MVP path keeps CI headless-viable. wgpu deferred to Phase 2D. |
| 15 | `docs/ASSET_PIPELINE_PLAN.md:186` | Backend matrix: offscreen (image buffer) = headless CI viable; wgpu/pixels need llvmpipe/headless EGL | CI should use offscreen/CPU path, not GPU path. |

---

## (c) Headless Testing Strategy

### Goal
Run all determinism and graphics tests on CI machines **without a display server, without a GPU context, and without crossterm terminal I/O**.

### Layers

1. **Simulation tests (already headless)** — `deterministic_100_tick_sequence`, `headless_dry_run_20_ticks`, `fixed_interval_run_condition`. No changes needed. These compile and run with zero rendering deps.

2. **Offscreen / in-memory renderer (new)** — Implement a `RenderBackend` trait with:
   - `OffscreenBackend`: renders into an `image::RgbaImage` (or `Vec<u8>` RGBA buffer). No window, no winit, no GPU.
   - `WindowedBackend`: softbuffer/pixels/wgpu presentation to a window (gated behind feature flag).

   The same rasterization code path serves both; only the target buffer differs. This satisfies ASSET_PIPELINE_PLAN §(e).

3. **CI job matrix** —
   - `test-headless`: `cargo test` with default features (no GPU). Runs simulation determinism tests + offscreen renderer tests.
   - `test-windowed` (optional, Linux/macOS runners with display): `cargo test --features gpu` if wgpu backend added later.

4. **No crossterm in graphics tests** — `headless_dry_run_20_ticks` already avoids crossterm. New headless graphics tests must not call `enable_raw()`, `poll_input()`, or `TerminalRenderer::draw()` (which enters alternate screen). Use the `Renderer` trait via an offscreen mock instead.

### Feature-gating recommendation

Add a `graphics` feature in Cargo.toml:
```toml
[features]
default = []
graphics = ["softbuffer", "fontdue", "image"]  # CPU/offscreen, no GPU
gpu = ["wgpu", "winit", "glyph_brush"]          # deferred to Phase 2D
```

`cargo test` (default features) runs headless. `cargo test --features gpu` runs GPU tests only on capable runners.

---

## (d) Canonical Hash Placement — Simulation-Only

Per PHASE1_ASSESSMENT §6.4, the determinism hash CI check runs two 1000-tick simulations with identical input and asserts `canonical_hash(a) == canonical_hash(b)`.

**Renderer is excluded from the hash.** Rationale:

1. Renderer output is a **derived view** of simulation state, not state itself. Two runs with identical simulation state produce identical renderer input, but renderer output may include non-state data (frame timing, GPU handles, window size) that should not influence the determinism verdict.

2. Hashing renderer output would couple the determinism gate to rendering implementation details (font rasterization, atlas packing, GPU driver version), causing false failures unrelated to simulation divergence.

**Canonical hash inputs (simulation state only):**
- `tile_map` (row-major `Vec<TileKind>` — deterministic serialization)
- ECS world contents (Position components, entity IDs — must serialize in deterministic order; bevy_ecs entity IDs are stable)
- `tick_count`
- `input_buffer` length (remaining queued intents)

**Renderer snapshot comparison is a separate test** (see §e below), not part of the canonical hash gate.

---

## (e) New Test Categories Needed

| # | Test category | Description | Where | Determinism relevance |
|---|---------------|-------------|-------|----------------------|
| 1 | **Snapshot serialization determinism** | Build a `RenderSnapshot` from engine getters after `tick()`; serialize to bytes; assert identical bytes across two runs with identical inputs. | `tests/snapshot_determinism.rs` or `engine.rs` tests | Verifies snapshot construction (tile iteration, entity ordering) is deterministic. |
| 2 | **Renderer output comparison** | Render same snapshot through offscreen backend twice; compare pixel buffers byte-for-byte. | `tests/renderer_output.rs` | Verifies renderer is a pure function of snapshot (no hidden state, no RNG, no clock). |
| 3 | **Headless graphics test** | Construct offscreen renderer, run N ticks, render each frame, assert no panic and buffer not all zeros; optionally compare against stored baseline PNG. | `tests/headless_graphics.rs` | Verifies graphics backend works without display/GPU; catches headless CI breakage early. |
| 4 | **Read-only renderer enforcement** | Compile-time check: renderer type does not implement `TickSystem`; cannot be registered via `register_system`. | Unit test or doc test | Prevents future regression where someone accidentally makes rendering a tick system. |
| 5 | **Frame-rate vs tick-rate idempotence** | Render the same snapshot M times between ticks; assert simulation state unchanged after M renders. | `tests/render_idempotence.rs` | Verifies repeated rendering of same snapshot introduces no state drift. |
| 6 | **Canonical hash CI gate** | Two 1000-tick runs; `canonical_hash` equal. | `tests/determinism_hash.rs` (per PHASE1_ASSESSMENT §6.4) | Primary determinism CI gate. Simulation state only. |

### Snapshot design note

A `RenderSnapshot` should be constructed from `&self` getters:
```rust
pub struct RenderSnapshot<'a> {
    tile_map: &'a TileMap,          // or cloned Vec<TileKind>
    player_position: Option<Position>,
    tick_count: u64,
    entities: Vec<RenderEntity>,    // sorted by (layer, entity_id) for determinism
}
```
`RenderEntity` fields must be `Copy` or `Clone` with deterministic ordering. Within a layer, sort by entity id (stable) then y-position (painter's algorithm) — both deterministic.

---

## (f) CI Configuration Recommendations

### 1. GitHub Actions workflow (recommended)

```yaml
jobs:
  test-headless:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: cargo test               # default features: no GPU, headless
      - run: cargo clippy -- -D warnings
      - run: cargo fmt --check

  test-determinism-hash:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: cargo test --test determinism_hash   # PHASE1_ASSESSMENT §6.4 gate

  test-graphics-offscreen:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: cargo test --test headless_graphics --test renderer_output --test snapshot_determinism

  # Optional: only on runners with display/GPU
  test-windowed:
    runs-on: ubuntu-latest
    if: matrix.include-gpu
    steps:
      - uses: actions/checkout@v4
      - run: cargo test --features gpu
```

### 2. Dependency hygiene

- Pin exact versions for any new graphics crates (wgpu, winit, naga, softbuffer, fontdue, image).
- Run `cargo audit` in CI; fail on advisories (new dependency surface multiplies CVE exposure — see SECURITY_AUDIT_ISSUE_17.md §c).
- Keep `default = []` so `cargo test`/`cargo build` pull zero GPU/windowing deps.

### 3. Before adding any graphics code (prerequisites)

Per PHASE1_ASSESSMENT and AGENTS.md:
1. **Fix SIGINT handler (P0)** — raw mode / alternate screen / GPU resource cleanup on signal. GPU context makes this more critical (two cleanup systems to coordinate).
2. **SystemSchedule v2 (P0)** — dynamic `register_system()` API. Do **not** register a renderer as a `TickSystem`; rendering stays outside the schedule.
3. **Canonical hash CI gate** — add `tests/determinism_hash.rs` per §6.4 before graphics so determinism is already gated.

---

## (g) Bottom Line

| Question | Answer |
|----------|--------|
| Does a 2D renderer break tick determinism? | **No**, if it stays a post-tick, read-only consumer (Rule #1). It must not be a `TickSystem`, must not mutate game state, must not enqueue intents. |
| Do existing determinism tests still pass? | **Yes** — `deterministic_100_tick_sequence`, `headless_dry_run_20_ticks`, `fixed_interval_run_condition` exercise only simulation and are unaffected. |
| Does adding a graphics backend break headless CI? | **Only if** the backend requires a GPU/display. Mitigate with offscreen/CPU backend (softbuffer + fontdue + image buffer) and feature-gate GPU deps. |
| Where does rendering fit in canonical hash? | **Nowhere.** Hash is simulation state only (tile_map, ECS, tick_count, input_buffer length). Renderer output is a derived view. |
| Is `RenderSnapshot` deterministic given same inputs? | **Yes**, if tile iteration is row-major (it is) and entity ordering is stable (sort by layer + entity id). Currently single-player lookup makes this trivially deterministic. |
| Does 60 FPS rendering at 10 TPS cause state drift? | **No**, if rendering is read-only and idempotent. Same snapshot drawn repeatedly produces identical output. |
| New test categories needed? | **Yes** — snapshot serialization determinism, renderer output comparison, headless graphics test, render idempotence, read-only renderer enforcement, canonical hash CI gate. |

---

**No source files were modified during this analysis.** To post to GitHub issue #17: copy this report's contents as a comment on issue #17 and apply the label `[subagent: observer, determinism-testing]`. No GitHub credentials are available in this environment, so posting must be done manually.
