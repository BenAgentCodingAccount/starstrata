# Adversarial Review Round 2 — Architecture Risk Focus
## Issue #17: Custom 2D Graphics Engine

**Label for posting:** `[subagent: oracle, adversarial-review-2]`  
**Repo:** https://github.com/BenAgentCodingAccount/starstrata/issues/17  
**Status:** Review only — no source files modified.

---

## (a) Executive Summary

All three plans are design-only and honor AGENTS.md Rules #1–#3 at the module level: rendering lives in `src/render/` (or `src/render/graphics/`), outside `game/`, and `game/` has zero rendering dependencies in Cargo.toml today (bevy_ecs, clap, crossterm, ron, serde, toml, signal-hook — no wgpu/winit/macroquad/softbuffer).

**However**, all three plans hand-wave the `main.rs` integration — specifically how the terminal `Renderer` and the new `GraphicsRenderer` coexist and how the user selects between them. No plan specifies a renderer enum, trait-object dispatch, or cfg-gated branch. No plan addresses the P0 prerequisites already identified in `docs/PHASE1_ASSESSMENT.md` (SIGINT handler, SystemSchedule v2, canonical determinism-hash CI gate). All three plans are silent on security-hardening items (asset path confinement, decode bombs, resource caps) from the security audit.

**Bottom line:** Plan B (softbuffer) remains the lowest-risk MVP. Plan A (wgpu) is a credible Phase 2D GPU follow-up but is not an MVP. Plan C (macroquad) is architecturally incompatible with Starstrata's simulation-driven fixed-tick model and should not be adopted for this codebase.

---

## (b) Per-Plan Architecture Risk Score (1-10, lower = safer)

| Plan | Score | Justification |
|------|-------|---------------|
| **Plan B — softbuffer CPU** | **2.5 / 10** | Pure CPU, no GPU context, genuinely headless CI via `image::RgbaImage`, smallest dep tree, respects the simulation-driven sync loop, cleanest `DrawSurface` abstraction separating rasterization from presentation. Risks: unresolved input conflict (crossterm vs winit), signal handling not addressed, no resource caps, no partial-failure degradation. All are fixable without redesign. |
| **Plan A — wgpu GPU** | **5.5 / 10** | Credible GPU backend with a real offscreen headless path, but heavy dep tree (wgpu+naga+winit+ash+glyphon), llvmpipe-dependent headless CI on GPU-less runners, shader/driver security surface, signal-cleanup coordination, `ignore()` swallowed failures explicitly mentioned, no resource caps, compile times/binary bloat. Capable long-term, not an MVP. |
| **Plan C — macroquad** | **8.0 / 10** | **Highest risk.** macroquad owns the frame loop via `#[macroquad::main]` + `next_frame().await`, forcing architectural inversion of Starstrata's simulation-driven model. Replaces `main.rs` and the crossterm input path wholesale. **No headless mode** — graphics tests cannot run on headless CI without Xvfb. Panic-on-failure drawing (no `Result`). State-based `is_key_pressed` input mismatches the event-based tick model. Runtime asset loading without sandboxing. |

---

## (c) Rule #1 / #2 / #3 Compliance Analysis Per Plan

### Rule #1: `game/` free of rendering deps

**Plan A — Compliant, but enforcement is weak.**
- `GraphicsRenderer` trait and `WgpuRenderer` live in `src/render/wgpu_renderer.rs`, outside `game/`. `game/` imports zero wgpu/winit/glyphon/glam.
- **Risk:** `main.rs` imports both `game::*` and graphics types. If someone adds `wgpu` as an uncategorized dependency (not behind the `graphics` feature), `game/` could indirectly pull it in through shared code. Cargo features are the only enforcement; there is no compile-time guard in `game/` module code that panics if rendering deps are present.
- **Enforceability:** Medium. `default = []` keeps `cargo build`/`cargo test` clean. Could add a CI gate: `cargo build --no-default-features` must succeed. Could add a `#[cfg(not(feature = "graphics"))]` compile-fail in `game/` if rendering types leak in, but none of the plans specify this.

**Plan B — Compliant, same enforcement caveat as A.**
- Same structure: `src/render/graphics/*` outside `game/`. Zero GPU deps.
- **Enforceability:** Same as A — feature-gating only, no deep guard.

**Plan C — Compliant at module level, but `main.rs` is replaced.**
- macroquad code lives in `src/render/macroquad_renderer.rs`, outside `game/`. `game/` untouched.
- **Risk:** Because `#[macroquad::main]` replaces `main.rs`, the integration boundary shifts. The existing `main.rs` fixed-tick sync loop is discarded for the graphics build. This doesn't violate Rule #1 (game/ is still pure) but it does violate the spirit of "simulation drives rendering" — rendering now drives the loop.

### Rule #2: No delta time into simulation

**Plan A — Compliant.** Fixed 10 Hz tick preserved. `GraphicsRenderer` is a post-tick, read-only consumer, never a `TickSystem`, never receives `&mut` to game state, never enqueues `MoveIntent`. ✅

**Plan B — Compliant.** Same as A. ✅

**Plan C — ⚠️ Marginally compliant, more fragile.**
- The accumulator pattern inside macroquad's `next_frame().await` loop preserves the fixed 10 Hz tick *in principle* (`while accumulator >= tick_duration { engine.tick(); }`).
- **However:** `next_frame().await` runs at display refresh (~60 FPS) regardless of tick rate. The loop spins at 60 FPS even when only ticking at 10 Hz. Simulation timing is now coupled to display refresh rate — if the display stalls, ticks stall. This is not "delta time in core" (the simulation still steps discretely), but it is frame-gated tick advancement, which is more fragile than the native sync loop used by Plans A and B.
- **Additional risk:** macroquad's `is_key_pressed` is state-based (key held down = pressed every frame). If input is polled per-frame and converted to `MoveIntent` per frame instead of per tick, a held key could generate multiple intents per tick. The plan acknowledges crossterm is dropped but doesn't specify key-repeat/debounce semantics aligned to the 10 Hz tick. This could introduce frame-based timing into input → simulation.

### Rule #3: ECS data-driven, system isolation

**All three plans — Compliant.** None register the renderer as a `TickSystem`. None mutate the ECS world. None enqueue intents from the render path. ✅

---

## (d) 2D→3D Evolution Path Analysis

### Plan A (wgpu) — Claim is partially credible, but overstated
- wgpu *as a technology* supports 3D (depth buffers, 3D projections, compute shaders). The claim that wgpu is the path to 3D is technically true at the API level.
- **But:** The `GraphicsRenderer` trait as designed (`draw_snapshot(&RenderSnapshot)`, rect/circle/line/text primitives) is **2D-specific**. To do 3D, you need a fundamentally different pipeline: 3D meshes, camera matrices, lighting, depth testing, model loading. The trait would need significant extension or replacement — likely a `RenderCommand`/`Mesh` abstraction rather than `draw_snapshot`.
- **Verdict:** wgpu is a capable 3D target, but the *trait design* in Plan A does not credibly extend to 3D without a rewrite of the abstraction layer. The 2D→3D path is "wgpu makes it possible" not "Plan A's design makes it easy."

### Plan B (softbuffer) — Explicitly no 3D path
- CPU pixel blitting cannot do 3D efficiently. The plan honestly states this.
- **Acceptable for MVP?** Yes. The project's architecture design doc explicitly states "Immediate 3D Graphics" is a non-goal; 3D is a future viewport upgrade. Plan B is an honest MVP that can be replaced wholesale when 3D is needed.
- **Replaceability:** High. Because Plan B is simple CPU code with a clean `DrawSurface` abstraction, replacing it with a GPU backend later is a contained rewrite, not a refactor entanglement.

### Plan C (macroquad) — Poor 3D path
- macroquad has limited 3D support (`draw_3d`, `set_camera_3d`) but it's minimal compared to wgpu. More importantly, macroquad's immediate-mode API and frame-loop ownership make 3D integration awkward — you'd still be fighting the framework's frame loop.
- **Verdict:** Not a clean 3D path. Framework lock-in compounds the problem.

---

## (e) Backend-Swappability Analysis

### Is `GraphicsRenderer` + `RenderSnapshot` + `DrawSurface` sufficient to make backends swappable?

**Partially, but not as currently designed across all three plans.**

| Issue | Severity | Detail |
|-------|----------|--------|
| **Method-name divergence** | High | Plan A: `draw_snapshot()`; Plans B & C: `draw()`. If the project wants to swap backends via feature flag (as Plan B claims: "Swapping Plan A ↔ Plan B is a feature flag + renderer construction change"), call sites in `main.rs` differ between backends. Not a clean swap. |
| **Size-type mismatch** | High | Existing `Renderer::resize(u16, u16)`, `width() -> u16`, `height() -> u16`; `Viewport` is `u16`-based. All three graphics plans use `u32`. Mixing `u16` (terminal) and `u32` (graphics) in `main.rs` requires conversions and invites bugs. |
| **No unified super-trait** | Critical | None of the plans propose unifying `Renderer` (char-grid) and `GraphicsRenderer` (geometry) under a common trait, an enum wrapper, or trait-object dispatch. `main.rs` must maintain two entirely separate render paths with no shared abstraction specified. This is the single biggest contract gap across all plans. |
| **`DrawSurface` (Plan B only)** | Positive | Plan B's `DrawSurface::pixels_mut() -> &mut [u8]` cleanly separates rasterization from presentation. This is the only plan with a real abstraction boundary that makes backend swapping genuinely feasible. Plans A and C have no equivalent. |

### Swap cost estimates:
- **Plan B → Plan A:** Medium. Same `GraphicsRenderer`/`RenderSnapshot` shape, but method name differs (`draw` vs `draw_snapshot`), size types differ (u32 both, OK), and wgpu needs device/queue lifecycle management that softbuffer doesn't. Requires updating `main.rs` call sites and adding device init/cleanup.
- **Plan B → Plan C:** High. Not just a backend swap — `main.rs` must be rewritten from sync loop to `#[macroquad::main]` async. crossterm input replaced. Not swappable via feature flag.
- **Plan A → Plan B:** Medium. Reverse of B→A. Same issues.
- **Any → terminal renderer:** High. Different input types (`&[Vec<char>]` vs `&RenderSnapshot`). Would need a common snapshot→grid conversion or a unified trait.

**Conclusion:** The abstraction is *directionally* correct but *insufficiently specified* to make backends truly swappable today. All three plans need to agree on one canonical `RenderSnapshot` definition, one method name, and one size type before any backend is implemented.

---

## (f) Dependency Risk Matrix

| Criterion | Plan A: wgpu | Plan B: softbuffer | Plan C: macroquad |
|-----------|-------------|-------------------|-------------------|
| **Dep tree size** | Largest (wgpu, naga, winit, ash, glyphon, cosmic-text, rustbuzz, etagere, parking_lot, futures, log, etc.) | Smallest (softbuffer, fontdue, tiny-skia, winit, image) | Large (macroquad, miniquad, winit, platform backends, wgpu-derived GPU stack) |
| **Maintenance activity** | Very active (wgpu org) | Moderate (softbuffer less active) | Active (macroquad/miniquad) |
| **Breaking-change frequency** | High (wgpu has frequent breaking releases) | Low (softbuffer API is stable) | Moderate (macroquad versioned but framework-level changes possible) |
| **GPU required?** | Yes | No | Yes |
| **Headless CI without display** | Only with llvmpipe/headless EGL (fragile) | Yes (pure CPU `image::RgbaImage`) | No — requires window/GPU/display or Xvfb |
| **VM / old hardware friendly** | No (needs GPU or software adapter) | Yes | No |
| **Framework lock-in** | Low (wgpu is an abstraction, not a framework) | None | **High** (macroquad owns the frame loop, input, windowing) |
| **Binary size / compile time** | Heavy | Low | Moderate-Heavy |
| **License** | MIT OR Apache-2.0 (permissive) | MIT OR Apache-2.0 (permissive) | MIT OR Apache-2.0 (permissive) |

### Safest long-term bet: **Plan B (softbuffer)**
- Zero GPU, works everywhere, smallest attack surface, easiest to replace, no framework lock-in.
- wgpu (Plan A) is the better *capability* bet long-term but the higher *risk* bet.
- macroquad (Plan C) is the worst long-term bet due to framework lock-in and frame-loop ownership.

---

## (g) Prerequisites That Must Land BEFORE Any Graphics Code (Ranked)

All three plans, and all six supporting reports, agree: **none of the P0 prerequisites from `docs/PHASE1_ASSESSMENT.md` are addressed by any graphics plan.** These must land first:

| Rank | Prerequisite | Source | Why it blocks graphics |
|------|-------------|--------|----------------------|
| **P0-1** | **Fix SIGINT/Ctrl-C handler** — coordinated terminal + GPU/window cleanup on signal | PHASE1_ASSESSMENT rank 1 (Critical); Security audit #11; Round-1 audit CP1 | Adding GPU/window context makes raw-mode-on-signal worse. A signal during `request_device`/`create_surface`/window creation leaves terminal in raw mode and GPU context orphaned. |
| **P0-2** | **Canonical determinism-hash CI gate** (`tests/determinism_hash.rs`, two 1000-tick runs) | PHASE1_ASSESSMENT §6.4 (P0); Determinism report #11-12 | Must gate simulation determinism *before* adding a renderer so regressions are caught. Renderer excluded from hash. |
| **P0-3** | **`main.rs` renderer-switch mechanism** — how terminal `Renderer` and graphics `GraphicsRenderer` coexist; user selection | Round-1 arbiter #3 (Critical); all three plans hand-wave this | Without a defined enum/trait-object/cfg dispatch, `main.rs` integration is unspecified. Two renderer paths with no shared abstraction. |
| **P0-4** | **Unify size types (`u16` vs `u32`)** across `Renderer`, `GraphicsRenderer`, `DrawSurface`, `Viewport` | Round-1 arbiter #4 (Critical) | Mixing u16/u32 in `main.rs` invites conversion bugs. |
| **P0-5** | **Unify snapshot/trait method names** — one canonical `RenderSnapshot`, one method name (`draw` vs `draw_snapshot`) | Round-1 arbiter #5 (Critical) | Backends not swappable if call sites differ per backend. |
| **P1-6** | **Asset path confinement** — canonicalize, reject `..`, confine to `assets/`, validate/ignore `STARSTRATA_ASSETS_DIR` | Security audit #3 (High) | Path traversal via asset loading is a High-severity security finding. |
| **P1-7** | **Decode limits / resource caps** — max image dimensions, max decoded bytes, max atlas size, max sprite count, max glyph cache, max framebuffer resolution | Security audit #4, #9 (High/Medium) | Decompression bombs and unbounded texture memory are High-severity findings. No plan caps anything. |
| **P1-8** | **`GraphicsError` enum + no swallowed errors** — explicit error propagation, no `let _ =`, no `unwrap()` in production | Round-1 audit CP4, section (e) patterns | All three plans mention error types but none define them. Swallowed failures (Plan A explicitly mentions `ignore()`) hide degradation. |
| **P1-9** | **Partial-failure degradation** — per-asset error isolation, render without missing font/sprite | Round-1 audit CP5 | Missing one asset should not crash the whole renderer. |
| **P2-10** | **Add `LICENSE` + `THIRD_PARTY_NOTICES.md` + OFL font bundling** | Licensing report P0 | Project has no LICENSE file; legal hygiene before shipping dependencies. |
| **P2-11** | **SystemSchedule v2** (dynamic registration API) | PHASE1_ASSESSMENT rank 2 (High) | Blocks Phase 2 systems; not strictly graphics-blocking but needed before renderer-as-system considerations. |

---

## (h) Final Architectural Recommendation

### 1. Do not adopt Plan C (macroquad) for this codebase.

The frame-loop ownership is the fundamental flaw. macroquad is a **framework**, not a library. Starstrata's architecture is simulation-driven: `main.rs` owns the fixed-tick sync loop, and rendering is a post-tick side effect. Plan C inverts this — macroquad owns the loop, and the simulation becomes a sub-task inside each frame. This is not a minor integration detail; it is an architectural inversion that:
- Breaks headless CI (no offscreen mode, no Xvfb-free path),
- Replaces the proven crossterm input path with a state-based API that risks per-frame input duplication,
- Requires rewriting `main.rs` into `#[macroquad::main]`,
- Makes the renderer impossible to swap later without another `main.rs` rewrite.

The accumulator pattern (Plan C's recommended integration) is standard game-dev technique, but it couples tick advancement to display refresh rate — more fragile than Starstrata's native sync loop.

### 2. Adopt Plan B (softbuffer) for the MVP.

Plan B is the lowest-risk path:
- Pure CPU, no GPU context, headless-viable on any CI runner,
- Cleanest abstraction (`DrawSurface` separates rasterization from presentation),
- Smallest dep tree, easiest to replace when 3D or GPU acceleration is needed,
- Respects the simulation-driven sync loop (no frame-loop inversion),
- Honest about its limitations (no 3D path — acceptable for MVP per architecture design doc).

### 3. Keep Plan A (wgpu) as a clearly-separated Phase 2D GPU backend.

wgpu is the right technology for eventual 3D, but **not** as the MVP. When Phase 2D arrives, Plan A can share the same `GraphicsRenderer` trait / `RenderSnapshot` contract with Plan B — but only after items P0-3 through P0-5 unify the contract. Do not implement wgpu now.

### 4. Mandatory pre-implementation checklist (do not write graphics code until these are done):

1. **Fix SIGINT handler** — coordinated cleanup of terminal + any GPU/window resources on signal. Do not perform blocking graphics init after entering raw mode.
2. **Add canonical determinism-hash CI gate** (`tests/determinism_hash.rs`).
3. **Design `main.rs` renderer switch** — enum/trait-object/cfg dispatch for terminal vs graphics renderer; specify how `RenderSnapshot` replaces the char-grid building at `main.rs:109-138`.
4. **Unify size types** (`u16` vs `u32`) and method names (`draw` vs `draw_snapshot`) across all renderer traits.
5. **Define `GraphicsError`** with explicit error propagation; no `let _ =` / `unwrap()` in production graphics paths.
6. **Add asset path confinement + decode limits** (security audit #3, #4, #9).
7. **Add `LICENSE` + `THIRD_PARTY_NOTICES.md` + OFL font** (licensing report P0).

### 5. Rule #1 enforceability recommendation

Cargo feature-gating (`default = []`) is necessary but not sufficient. Add a CI gate: `cargo build --no-default-features` must succeed (proving `game/` compiles with zero rendering deps). Consider a `#[cfg(not(feature = "graphics"))]` compile-fail assertion in `game/` module code if any rendering type leaks in — this makes Rule #1 a compile-time guarantee, not a convention.

---

**To post:** Copy this review to a comment on GitHub issue #17 (https://github.com/BenAgentCodingAccount/starstrata/issues/17) with the label `[subagent: oracle, adversarial-review-2]`. No GitHub credentials are available in this environment, so posting must be done manually. No source files were modified.