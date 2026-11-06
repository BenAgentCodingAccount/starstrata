# Adversarial Review Round 1 — Issue #17 Custom 2D Graphics Engine

**Arbiter role:** Adversarial review arbiter  
**Repo:** https://github.com/BenAgentCodingAccount/starstrata (local: `C:\devel\starstrata`)  
**Label for GitHub posting:** `[subagent: arbiter, adversarial-review-1]`  
**Date:** Fri Nov 06 2026  
**Status:** Review only — NO source files modified. Posting to GitHub issue #17 must be done manually (no `gh` CLI / `GITHUB_TOKEN` available, consistent with all prior subagent reports).

---

## (a) Executive Summary

All three plans are **design-only** documents (no source modified). Each proposes a separate `GraphicsRenderer` trait distinct from the existing `Renderer` trait, each feature-gated behind a `graphics` Cargo feature, each placing rendering outside `game/` (honoring AGENTS.md Rule #1 at module level).

**Bottom line:** Plan B (softbuffer) is the lowest-risk, most architecturally sound MVP. Plan C (macroquad) is the highest risk — it fundamentally conflicts with Starstrata's simulation-driven fixed-tick loop and cannot be headless-tested. Plan A (wgpu) is a capable GPU target but carries heavy dependency, headless-CI, and signal-cleanup risk; it is a reasonable Phase 2D follow-up, not an MVP.

No plan addresses the P0 prerequisites already identified in `docs/PHASE1_ASSESSMENT.md` (SIGINT handler, SystemSchedule v2, canonical determinism-hash CI gate), nor the security/licensing action items. All three plans hand-wave the `main.rs` integration — specifically, how the terminal `Renderer` and the new `GraphicsRenderer` coexist and switch.

**Current quality-gate baseline (verified):** 47 tests pass; `cargo clippy -- -D warnings` clean; `cargo fmt --check` clean. All three plans must preserve this, not regress it.

---

## (b) Per-Plan Critique

### Plan A — wgpu GPU backend (`plan_a_wgpu.md`)

**Architecture correctness (Rules #1–#3):**
- Rule #1: ✅ Rendering lives in `src/render/wgpu_renderer.rs`, outside `game/`. `game/` has zero rendering deps.
- Rule #2: ✅ Fixed tick preserved; `GraphicsRenderer` is a post-tick read-only consumer, never a `TickSystem`.
- Rule #3: ✅ ECS isolation maintained; renderer never mutates ECS world or enqueues intents.

**Contract correctness:**
- ⚠️ **`GraphicsRenderer` does not compose with the existing `Renderer` trait.** Different method names (`draw_snapshot` vs `draw`), different size types (`u32` vs `u16` for `resize`/`width`/`height`), different argument types (`&RenderSnapshot` vs `&[Vec<char>], &Viewport`). No common super-trait, no enum wrapper specified.
- ⚠️ **`main.rs` integration unspecified.** Plan says "Construct both renderers, select via CLI/config, build `RenderSnapshot` post-tick" but gives no code sketch for how the existing char-grid building (main.rs:109–138) co-exists with or is replaced by snapshot construction. The two renderer paths would need a cfg/if-else or enum dispatch that is not designed.
- `RenderSnapshot<'a>` borrows `&'a TileMap` — Plan acknowledges lifetime complexity and suggests starting with cloned data. Reasonable, but the borrowed version ties snapshot lifetime to engine borrow, complicating `main.rs`.

**Testing adequacy:**
- ✅ Headless via wgpu offscreen texture + staging-buffer readback — genuinely no window/surface. This is the strongest GPU headless story.
- ⚠️ Headless on CI requires a software adapter (llvmpipe/headless EGL). Plan says "try hardware, then software/llvmpipe, then `GraphicsError::NoAdapter`; test `ignore()`s gracefully" — gracefully ignoring a missing adapter means the headless test may silently pass without rendering anything. Weak assertion.
- ✅ `tests/snapshot_determinism.rs` proposed. 
- ❌ No canonical state hash test (`tests/determinism_hash.rs`).

**Risk assessment — MEDIUM-HIGH:**
- Largest dependency tree (wgpu + naga + winit + ash + glyphon + glyph_brush transitive). Supply-chain / CVE surface multiplies (security audit #12).
- GPU driver attack surface, shader compilation, texture memory exhaustion (security audit #6, #9, #10).
- Signal handler + GPU/window cleanup coordination on SIGINT (existing Critical debt, exacerbated).
- Compile times; binary bloat.
- **Hidden risk downplayed:** `garasu::headless` pattern referenced but `garasu` is not an established crates.io crate — this is a hand-wavy offscreen reference with no dependency listed in Cargo.toml additions. wgpu offscreen-without-surface + texture readback is non-trivial and unproven in this codebase.

**Quality gate impact:**
- `cargo clippy --features graphics -- -D warnings`: new wgpu/glyphon code must be warning-free; plausible but unproven.
- `cargo test` (default features): unaffected ✅.
- `cargo test --features graphics`: headless graphics test depends on llvmpipe on CI runners that lack a GPU — flaky risk.

---

### Plan B — CPU softbuffer renderer (`plan_b_softbuffer.md`)

**Architecture correctness (Rules #1–#3):**
- Rule #1: ✅ Rendering in `src/render/graphics/*`, outside `game/`. Zero GPU deps.
- Rule #2: ✅ Fixed tick preserved; renderer is post-tick, read-only.
- Rule #3: ✅ ECS isolation; renderer never mutates simulation.

**Contract correctness:**
- ✅ Cleanest trait design. `GraphicsRenderer` + `DrawSurface` separation is genuinely well thought out: all drawing code (`shapes.rs`, `text.rs`, `atlas.rs`) operates on `&mut dyn DrawSurface`, never touches winit/softbuffer directly. This is the only plan with a real abstraction boundary between rasterization and presentation.
- ⚠️ Same composition problem as Plan A: `GraphicsRenderer` is separate from existing `Renderer` trait, different method names/size types (`u32` vs `u16`). No unification or main.rs switching mechanism specified.
- `DrawSurface::pixels_mut() -> &mut [u8]` RGBA8 row-major is a clean, testable contract.

**Testing adequacy:**
- ✅✅ **Best headless story.** `OffscreenRenderer` renders into `image::RgbaImage` — pure CPU, no window, no GPU, no display. Runs on any headless CI.
- ✅ `tests/renderer_output.rs` (byte-for-byte pixel comparison) and `tests/snapshot_determinism.rs` proposed — directly address determinism.
- ✅ `tests/headless_graphics.rs` proposes "buffer not all zeros; player sprite color at expected pixel" — concrete assertions.
- ❌ No canonical state hash test.

**Risk assessment — LOW (lowest of the three):**
- Pure CPU, tiny dep tree (softbuffer, fontdue, tiny-skia, winit, image — all permissive, actively maintained).
- Works on VMs, old hardware, headless CI.
- softbuffer + winit is a known working combination.
- **Hidden risk downplayed:** CPU blitting at high resolution (mitigated to 32px/tile = 320x320 for MVP, but no scaling strategy if resolution grows). fontdue unexpected glyphs mitigated by ASCII-first testing but no font fallback specified.

**Quality gate impact:**
- `cargo clippy --features graphics -- -D warnings`: small, auditable code; most likely to stay clean.
- `cargo test` default: unaffected ✅.
- `cargo test --features graphics`: runs fully headless ✅.

---

### Plan C — macroquad immediate-mode renderer (`IMPLEMENTATION_PLAN_C_MACROQUAD.md`)

**Architecture correctness (Rules #1–#3):**
- Rule #1: ✅ Rendering outside `game/` (macroquad in `src/render/`).
- Rule #2: ⚠️ Fixed tick preserved **only** via accumulator pattern inside macroquad's `next_frame().await` loop. This works but layering a fixed 10 Hz tick inside a display-driven ~60 FPS loop is inherently more fragile than the native sync loop used by Plans A and B. Plan acknowledges this.
- Rule #3: ✅ ECS isolation; macroquad never mutates ECS.

**Contract correctness — MAJOR BREAK:**
- ❌ **macroquad owns the frame loop.** `#[macroquad::main]` REPLACES `main.rs`'s `run_game_loop`. The existing fixed-timestep sync loop (main.rs:50–139), crossterm `poll_input`, `RawGuard`, alternate-screen handling are all discarded for the graphics build.
- ❌ **Input path replaced.** crossterm `poll_input`/`map_key`/`StarstrataInput` dropped for the graphics build; macroquad's `is_key_pressed` used instead. `StarstrataInput` enum survives but its polling mechanism and all `input.rs` tests are bypassed in the graphics build.
- ❌ `next_frame().await` cannot be driven from an external sync loop (Plan correctly rejects Option b / C2). This means `main.rs` no longer drives ticks — the simulation is subservient to macroquad's frame rate. This is an architectural inversion of Starstrata's simulation-driven model.
- ⚠️ `GraphicsRenderer` trait method named `draw` (vs `draw_snapshot` in A/B) — minor cross-plan inconsistency.
- ⚠️ `u32` vs `u16` size mismatch with existing `Renderer`/`Viewport`.

**Testing adequacy — CRITICAL GAP:**
- ❌ **macroquad has NO headless mode.** Plan C's "headless test stub" is `#[cfg(not(feature = "graphics"))]` — i.e. it only runs when macroquad is **disabled**. When `graphics` IS enabled, **there is no headless graphics test at all.** `cargo test --features graphics` on headless CI cannot validate the renderer.
- ⚠️ Xvfb workaround suggested but not a substitute: pixel-buffer comparison / renderer-output tests are impossible with macroquad (no readback API exposed in plan).
- ❌ No canonical state hash test.
- Runtime texture loading via `load_texture` from disk — no path-traversal hardening, no decode limits (security audit #3, #4).

**Risk assessment — HIGH (highest of the three):**
- Fundamental incompatibility with Starstrata's simulation-driven fixed-tick architecture; macroquad is a framework, not a library.
- No headless graphics CI — breaks the project's headless determinism story.
- Signal handling during blocking `next_frame().await` (up to ~16 ms shutdown delay — acceptable but sloppy).
- Texture/font asset loading from disk without sandboxing.
- **Hidden risk downplayed:** The plan frames option (a) as "recommended" but it is effectively the *only* viable path, and it requires rewriting `main.rs` into an async macroquad entry point — a much larger, more invasive change than Plans A or B acknowledge.

**Quality gate impact:**
- `cargo clippy --features graphics -- -D warnings`: macroquad immediate-mode code can be clippy-clean, but the async main restructuring is unproven.
- `cargo test` default: unaffected ✅.
- `cargo test --features graphics`: compile-only on headless CI; no graphics assertions run. Weak gate.

---

### Severity rating summary (per plan)

| Area | Plan A (wgpu) | Plan B (softbuffer) | Plan C (macroquad) |
|------|---------------|---------------------|--------------------|
| Architecture (Rules #1–#3) | Low | Low | Medium (loop inversion) |
| Contract / trait composition | High | High | Critical (main.rs replacement) |
| main.rs integration | High (unspecified) | High (unspecified) | Critical (replaced) |
| Headless testing | Medium (llvmpipe dep) | Low (pure CPU) | Critical (impossible) |
| Determinism tests | Medium | Medium | Low |
| Security surface | High (GPU/shaders) | Low (CPU) | High (runtime assets, no sandbox) |
| Quality gates | Medium | Low | Medium |
| **Overall risk** | **Medium-High** | **Low** | **High** |

---

## (c) Cross-Plan Consistency Issues

1. **No unified renderer trait.** All three plans define a separate `GraphicsRenderer` trait distinct from the existing `Renderer` trait (`draw(&[Vec<char>], &Viewport)`). None propose unifying them under a common trait, an enum wrapper, or a trait-object dispatch. `main.rs` must maintain two entirely separate render paths with no shared abstraction specified. This is the single biggest contract gap across all plans.

2. **Size-type mismatch.** Existing `Renderer::resize(u16, u16)`, `width() -> u16`, `height() -> u16`; `Viewport` is `u16`-based. All three graphics plans use `u32` for dimensions. Mixing `u16` (terminal) and `u32` (graphics) in `main.rs` will require conversions and invites bugs.

3. **Method-name divergence.** Plan A: `draw_snapshot`; Plans B & C: `draw`. If the project ever wants to switch backends via feature flag (as Plan B suggests: "Swapping Plan A ↔ Plan B is a feature flag + renderer construction change"), call sites in `main.rs` differ between backends — not a clean swap.

4. **All three plans target the same new file paths** (`src/render/snapshot.rs`, `src/render/graphics.rs` or equivalent, `tests/headless_graphics.rs`, `tests/snapshot_determinism.rs`). They are mutually exclusive implementations; mixing them would cause duplicate definitions. The project must choose one.

5. **Feature-flag name is consistent** (`graphics`, `default=[]`) across all three — this is the one area of genuine cross-plan alignment and is correct.

6. **`RenderSnapshot` design is roughly consistent** (tile map, player position, tick count) but Plan A borrows `&'a TileMap` while B/C lean toward cloned/owned data; no single canonical snapshot definition is agreed upon.

---

## (d) Critical Gaps All Three Plans Miss

Every plan is silent on the following P0/P1 items already identified in the supporting research:

| # | Gap | Source | Severity |
|---|-----|--------|----------|
| 1 | **Canonical state hash CI gate** (`tests/determinism_hash.rs`, two 1000-tick runs) — not addressed by any plan. PHASE1_ASSESSMENT §6.4 lists this as a P0 prerequisite *before* graphics work. | PHASE1_ASSESSMENT §6.4; Determinism report | Critical |
| 2 | **SIGINT/Ctrl-C handler** — terminal left in raw mode / alternate screen on signal. Existing Critical debt (PHASE1_ASSESSMENT rank 1); adding GPU/window cleanup makes it worse. Not addressed by any plan. | PHASE1_ASSESSMENT rank 1; Security audit #11 | Critical |
| 3 | **`main.rs` renderer switching mechanism** — how terminal `Renderer` and graphics `GraphicsRenderer` coexist, and how the user selects between them. No enum wrapper, trait object, or cfg dispatch specified in any plan. | All plans (hand-waved) | Critical |
| 4 | **Asset path-traversal hardening** — runtime asset loading (Plan C `load_texture`; Plan A glyphon glyphs; Plan B fontdue/image) with no `..` rejection, no `STARSTRATA_ASSETS_DIR` confinement, no canonicalize + prefix check. | Security audit #3 (High) | High |
| 5 | **Decode-bomb / resource limits** — no max image dimensions, max decoded bytes, max atlas size, max framebuffer caps. | Security audit #4, #9 (High/Medium) | High |
| 6 | **LICENSE file + THIRD_PARTY_NOTICES + OFL font bundling** — licensing P0 actions (repo has no LICENSE, no notices). Not addressed by any plan. | Licensing report (P0) | High |
| 7 | **Multi-entity deterministic render ordering** — bevy_ecs query iteration order may vary; only Plan B/C mention sorting entities by `(layer, entity_id)`; Plan A's snapshot only handles single-player (deferred multi-entity). | Determinism report #25; Asset pipeline §(d) | Medium |
| 8 | **`Register renderer as TickSystem` guard** — no compile-time or test enforcement that a renderer can never be registered as a `TickSystem`. | Determinism report test #4 | Medium |

---

## (e) Ranking Recommendation

| Rank | Plan | Verdict | Rationale |
|------|------|---------|-----------|
| **1 (Pursue)** | **Plan B — softbuffer** | **Adopt as MVP** | Lowest risk. Pure CPU, genuinely headless CI, cleanest `DrawSurface` abstraction, smallest dep tree, respects the simulation-driven sync loop, no GPU/display dependency. Best aligned with `ASSET_PIPELINE_PLAN.md` §(e) recommendation (softbuffer + fontdue MVP; wgpu deferred). |
| **2 (Fallback / Phase 2D)** | **Plan A — wgpu** | **Keep as GPU follow-up** | Capable GPU backend with a real offscreen path, but heavy deps, llvmpipe-dependent headless CI, shader/security surface, and signal-cleanup coordination. Suitable for Phase 2D once MVP ships. |
| **3 (Reject for now)** | **Plan C — macroquad** | **Do not pursue** | Highest risk. macroquad owns the frame loop (inverts Starstrata's simulation-driven architecture), replaces `main.rs` and the crossterm input path, cannot do headless graphics testing at all, and runtime asset loading lacks sandboxing. The plan itself concedes option (b) is impossible and option (a) forces loop inversion. Reject unless the team later decides macroquad's frame-loop ownership is acceptable. |

**Recommendation:** Implement Plan B for the MVP, with Plan A as a clearly-separated Phase 2D GPU backend that can share the same `GraphicsRenderer` trait / `RenderSnapshot` contract (once that contract is finalized and unified with the existing `Renderer` trait). Reject Plan C for this codebase.

---

## (f) Specific Fixes Required Before Implementation

### Before any graphics code lands (P0 — blockers)

1. **Fix SIGINT/Ctrl-C handler** (`src/main.rs`): ensure `RawGuard::leave()` / `disable_raw_mode()` and any GPU/window resources are cleaned up on signal. Do not perform blocking GPU/window init after entering raw mode. (PHASE1_ASSESSMENT rank 1; Security audit #11.)

2. **Add canonical determinism-hash CI gate** (`tests/determinism_hash.rs`): two 1000-tick runs with identical input, `canonical_hash(a) == canonical_hash(b)`, simulation state only (tile_map, ECS, tick_count, input_buffer length). Renderer excluded. (PHASE1_ASSESSMENT §6.4; Determinism report #11–12.)

3. **Design the main.rs renderer switch:** define how terminal `Renderer` and graphics `GraphicsRenderer` coexist — e.g. a renderer enum, trait-object dispatch, or cfg-gated branch — and specify how `RenderSnapshot` replaces (or supplements) the char-grid building at main.rs:109–138.

4. **Unify size types:** decide `u16` vs `u32` for `resize`/`width`/`height` across `Renderer`, `GraphicsRenderer`, `DrawSurface`, and `Viewport`; add explicit conversions where they cross.

5. **Unify snapshot / trait method names:** choose one canonical `RenderSnapshot` definition and one method name (`draw` vs `draw_snapshot`) so backends are swappable.

### Security hardening (P0/P1 — before runtime asset loading)

6. **Asset path confinement:** canonicalize all asset paths, reject `..` components, confine to `assets/` root, strictly validate or ignore `STARSTRATA_ASSETS_DIR`. Prefer embedded assets (`include_bytes!`) for MVP to eliminate traversal entirely. (Security audit #3.)

7. **Decode limits:** max image dimensions, max decoded bytes, max atlas size, max sprite/atlas entry count, max framebuffer resolution; reject before allocation. (Security audit #4, #9.)

8. **Font validation before parsing; bundle only OFL fonts with `OFL.txt` + copyright.** (Security audit #10; Licensing report.)

### Quality gates (P1 — keep green)

9. Verify `cargo clippy -- -D warnings`, `cargo fmt --check`, `cargo test` all pass in **every** feature configuration (`default`, `--features graphics`, plus any per-backend flags) after graphics code is added.

10. Add `cargo audit` to CI; pin exact versions of all new graphics crates. (Licensing report P2; Security audit #12.)

### Licensing (P0 — project hygiene, not code-blocking)

11. Add `LICENSE` (MIT or Apache-2.0) at repo root.
12. Add `THIRD_PARTY_NOTICES.md` listing all crates and bundled fonts with licenses/copyright holders.
13. Add attribution section to `README.md`.
14. Choose OFL 1.1 font; commit font file + `OFL.txt` + copyright notice under `assets/fonts/`. (Licensing report.)

### Determinism / test hardening

15. Enforce read-only renderer at compile level (or via test): renderer type never implements `TickSystem`, never registered via `register_system`, never receives `&mut` to game state, never enqueues `MoveIntent`. (Determinism report test #4.)
16. Renderer output comparison test: render same snapshot twice through offscreen backend, compare byte-for-byte (Plan B `tests/renderer_output.rs`). Plan C cannot do this — another reason to reject C for MVP.

---

**Posting note:** No GitHub credentials (`gh`, `GITHUB_TOKEN`, git creds) are available in this environment, consistent with all prior subagent reports. This review is committed locally at `docs/ADVERSARIAL_REVIEW_ARBITER_1.md` and should be posted as a comment on GitHub issue #17 with the label `[subagent: arbiter, adversarial-review-1]` once credentials are configured.

**No source files were modified during this review.**
