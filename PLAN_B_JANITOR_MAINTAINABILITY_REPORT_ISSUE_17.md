# Starstrata — Plan B Maintainability Report (Revised) — Issue #17

**Role:** Janitor / Codebase Health (Plan B: CPU Softbuffer Renderer)  
**Repo:** https://github.com/BenAgentCodingAccount/starstrata (local: `C:\devel\starstrata`)  
**Date:** Fri Nov 06 2026  
**Label for GitHub posting:** `[subagent: janitor, plan-b-revised]`  
**Status:** Revised per arbiter round 1 feedback — NO source files modified.  
**GitHub posting:** No `gh` CLI / `GITHUB_TOKEN` available in this environment. Report committed locally for manual posting to issue #17.

---

## 1. Executive Summary

**Plan B (CPU softbuffer renderer) remains the lowest-risk MVP path for Issue #17,** but it is **not ready to implement today**. All 8 adversarial review reports independently agree Plan B is the safest of the three plans (Plan A wgpu deferred to Phase 2D; Plan C macroquad rejected), yet every report identifies P0/Critical prerequisites that none of the plans address.

### Corrected risk score

| Stage | Risk Score | Justification |
|-------|-----------|---------------|
| **Pre-prerequisites (today)** | **5.5/10** | Plan B is technically sound (pure CPU, headless-viable, smallest dep tree), but P0 signal handling, missing canonical determinism hash, missing renderer switch in `main.rs`, missing LICENSE file, unresolved crossterm/winit input conflict, and size-type/method-name divergences make it unimplementable without significant prior work. |
| **Post-prerequisites (after all P0/P1 fixed)** | **2.5/10** | Matches the Oracle's original assessment — Plan B is genuinely low-risk once the prerequisites land. The 2.5/10 score is only valid **post-prerequisites**; publishing it without that qualifier is misleading. |

**Key conclusion:** Proceed with Plan B as the recommended MVP, but explicitly list the blocking prerequisites and state that Plan B cannot ship without a LICENSE file. The missing LICENSE is a P0 shipping blocker, not a non-blocking nicety.

---

## 2. Module Placement — `src/graphics/` vs `src/render/`

### Recommendation: create `src/graphics/` for the new 2D graphics engine; keep `src/render/` terminal-only

**Finding:** `src/graphics/` does **not** exist. Only `src/render/` exists (`mod.rs`, `input.rs`, `terminal.rs`, `viewport.rs`). Any Plan B implementation creates `src/graphics/` from scratch, including `mod.rs`. No prior report addressed this new-module creation.

**Trade-offs:**

| Criterion | `src/graphics/` (recommended) | `src/render/graphics/` (alternative) |
|-----------|------------------------------|-------------------------------------|
| **Separation of concerns** | Clean: `src/render/` = terminal/ASCII (crossterm), `src/graphics/` = pixel/2D (softbuffer/fontdue/tiny-skia). No mixing of char-grid and pixel abstractions. | Risk of conflating two unrelated renderer generations in one module tree. |
| **AGENTS.md Rule #1** | Easy to enforce: `game/` imports zero from `src/graphics/`. Feature-gate `src/graphics/` behind `graphics = []` feature. | Same enforceability, but namespace muddle makes audit harder. |
| **Trait unification** | `Renderer` (char-grid, `src/render/terminal.rs`) and `GraphicsRenderer` (pixel, `src/graphics/`) live in separate modules; unification (if any) happens at `main.rs` or `src/lib.rs` re-export layer, not by forced co-location. | Temptation to force a shared trait prematurely before size-type and method-name unification (P0-4, P0-5) is done. |
| **Headless CI** | `src/graphics/` compiles with zero windowing deps under default features; offscreen `image::RgbaImage` path lives here naturally. | Same, but clearer when the module name doesn't imply terminal. |
| **Discoverability** | New contributors immediately see `src/graphics/` = the new 2D engine. | Requires digging into `src/render/` submodules to find graphics code. |

**Original finding kept:** Place the new 2D graphics engine in `src/graphics/` (new module, new `mod.rs`), separate from `src/render/` which remains the crossterm terminal renderer. Do not fold graphics into `src/render/` until the `Renderer`/`GraphicsRenderer` trait unification (P0-5) is designed.

---

## 3. Duplication Risk Matrix

Three duplication risks were identified in the original report and remain valid:

| Risk | Location | Severity | Mitigation |
|------|----------|----------|------------|
| **TileKind → SpriteId mapping centralization** | `src/main.rs:119-124` (Wall→`#`, Floor→`.`) would be duplicated in graphics layer | **High** | Centralize the `TileKind → SpriteId` (or `TileKind → texture/atlas-rect`) mapping in ONE place — either a pure function in `src/game/world.rs` (simulation-owned, zero render deps) or a single `SpriteRegistry` in `src/graphics/`. Never scatter tile-to-sprite logic across `main.rs` and the renderer. |
| **Player overlay (`@` placement)** | `src/main.rs:129-135` places `@` at `engine.player_position()` | **Medium** | The graphics renderer should consume a `RenderSnapshot` containing player position as data, not re-query the engine. Avoid duplicating the "find player, place glyph" logic in both terminal and graphics paths. |
| **Grid bounds / clamp logic** | `src/render/viewport.rs:64-71` (`set_width`/`set_height` clamp to `u16::MAX`); `Viewport::new` clamps min 1 | **Medium** | If `GraphicsRenderer` uses `u32` dimensions while `Viewport`/`Renderer` use `u16`, bounds-checking logic will be duplicated and may diverge. Unify size types (P0-4) before implementing graphics bounds checks. |

**Original finding kept:** Centralize TileKind→SpriteId mapping; avoid duplicating player-overlay and grid-bounds logic between terminal and graphics renderers.

---

## 4. Feature Flag / Quality Gate Impact

**Original findings kept:**

- Add a `graphics` feature in `Cargo.toml` with `default = []` so `cargo build` / `cargo test` pull **zero** graphics/windowing dependencies (softbuffer, fontdue, tiny-skia, winit, image).
- `cargo clippy -- -D warnings` must pass in **both** configurations:
  - `cargo clippy` (default features, no graphics deps) — existing code must stay clean.
  - `cargo clippy --features graphics` — new graphics code must be clippy-clean with zero warnings.
- No `let _ =`, no `unwrap()`, no `ignore()` in production graphics paths. Define `GraphicsError` enum with explicit error propagation (P1-8).
- CI gate: `cargo build --no-default-features` must succeed (proves `game/` compiles with zero rendering deps, enforcing AGENTS.md Rule #1 at compile time).

---

## 5. Dependency Impact

**Original findings kept — transitive weight estimate for Plan B stack (softbuffer + fontdue + tiny-skia + winit + image):**

| Crate | Role | License | Transitive weight |
|-------|------|---------|-------------------|
| softbuffer | CPU window presentation | MIT OR Apache-2.0 | Low — small, rust-windowing org |
| fontdue | CPU TTF/OTF rasterizer (headless) | MIT OR Apache-2.0 OR Zlib | Low — no_std, minimal deps |
| tiny-skia | CPU 2D vector rendering | BSD-3-Clause | Low-Medium — pure Rust Skia subset |
| winit | Cross-platform window creation | Apache-2.0 | Medium — platform backend surface |
| image | PNG/sprite decode | MIT OR Apache-2.0 | Medium — substantial decode/encode machinery |

**Aggregate:** The Plan B dependency tree is the **smallest** of the three plans (per Oracle dependency matrix). Compared to Plan A (wgpu+naga+winit+ash+glyphon+cosmic-text+etc.), Plan B adds roughly 5 direct crates with modest transitive weight. Binary size and compile-time impact are low.

**Risk:** All five crates are permissive (no copyleft), but each adds CVE surface — `cargo audit` should run in CI (P2). Pin exact versions in `Cargo.toml`.

---

## 6. Public API Surface — Visibility Recommendations

**Original findings kept:**

| Item | Recommended Visibility | Rationale |
|------|----------------------|-----------|
| `RenderSnapshot` | `pub` (data struct, read-only fields) | Consumed by renderers; constructed from simulation getters. Must be `Clone` + `Debug` for snapshot-comparison tests. |
| `GraphicsRenderer` | `pub trait` | The graphics backend abstraction. Object-safe (dyn-compatible) to allow trait-object dispatch in `main.rs`. |
| `SpriteId` | `pub` (opaque newtype over `u32` or `usize`) | Handle into the sprite atlas. Users construct via `SpriteRegistry`, not raw integers. |
| `AtlasEntry` | `pub(crate)` or `pub` (read-only fields) | Internal atlas bookkeeping. `pub` only if external tools need to query atlas layout; otherwise `pub(crate)`. |
| `Layer` | `pub` (enum or newtype) | Z-order/painter's algorithm layer. Part of the public snapshot contract so callers can order entities deterministically. |

**Critical note:** Do not unify `Renderer` (char-grid) and `GraphicsRenderer` (pixel) under one trait until P0-5 (method-name unification: `draw` vs `draw_snapshot`) and P0-4 (size-type unification: `u16` vs `u32`) are resolved. Premature unification creates a leaky abstraction.

---

## 7. Test Infrastructure — Offscreen Renderer for CI

**Original findings kept:**

- Implement an **offscreen/in-memory renderer** backend that renders into an `image::RgbaImage` (or `Vec<u8>` RGBA buffer) with **no window, no winit, no GPU**. This is the headless CI path.
- The same rasterization code serves both offscreen and windowed backends; only the target buffer differs.
- CI job matrix:
  - `test-headless`: `cargo test` (default features) — simulation determinism + offscreen renderer tests.
  - `test-windowed` (optional, runners with display): `cargo test --features graphics`.
- New test categories needed: snapshot serialization determinism, renderer output comparison (byte-for-byte pixel buffer equality), headless graphics test, render idempotence, read-only renderer enforcement (renderer is not a `TickSystem`).
- `cargo clippy -- -D warnings` and `cargo fmt --check` run in CI for all feature configurations.

---

## 8. Documentation Sync Strategy

### Fix PHASE1_ASSESSMENT.md drift BEFORE adding graphics docs

**Two verified drifts in `docs/PHASE1_ASSESSMENT.md` (Section 3, Open Technical Debt):**

| Doc claim (PHASE1_ASSESSMENT.md) | Actual state in source | Drift type |
|----------------------------------|------------------------|------------|
| Rank 1 (Critical): "No SIGINT/Ctrl-C handler — RawGuard/TerminalRenderer Drop doesn't run on signal" (§3, line 52) | Signal handler **exists** in `src/main.rs:24-26`: `flag::register(SIGINT, ...)` and `flag::register(SIGTERM, ...)` set the `SHUTDOWN` flag; main loop checks it at `:72`. RawGuard/TerminalRenderer Drop run on clean break. | **Stale doc** — handler exists but doc says none. |
| Rank 2 (High): "`SystemSchedule` is minimal — no dynamic registration, no per-system config, no parallelism" (§3, line 53) | `SystemSchedule` v2 **already exists** in `src/game/engine.rs:96-203` with `register(name, system, config)`, `SystemConfig { run_condition, parallelizable, phase }`, `RunCondition::{EveryTick, FixedInterval, EventDriven}`, sequential + parallel phases. | **Stale doc** — v2 exists but doc says minimal. |

**Correction required before any graphics documentation is added:**

1. Update `docs/PHASE1_ASSESSMENT.md` §3 to reflect that SIGINT handling exists (though coordinated GPU/window cleanup on signal still needs work — the current handler sets a flag but does not coordinate renderer/window/resource teardown).
2. Update `docs/PHASE1_ASSESSMENT.md` §3 to reflect that SystemSchedule v2 already exists (though parallel execution is reserved for future phases — the flag exists but is not yet used for actual parallelism).
3. Only after these corrections are committed should new graphics documentation be added (module placement, feature-gating, dependency notes, API surface).

### Missing LICENSE file is a P0 blocker

Confirmed by both licensing reports (`LICENSING_COMPLIANCE_REPORT_ISSUE_17.md` and `PLAN_B_LICENSING_REPORT_ISSUE_17.md`): **No `LICENSE` file exists at repo root.** Without a LICENSE, the project itself has no license to offer, creating a cascading compliance gap — MIT/Apache-2.0 dependencies require attribution, but without a project LICENSE there is no license under which to distribute Starstrata itself. This is P0 and must land before any graphics dependencies are added or any graphics code ships.

**Pre-dependency legal steps (P0):**
- [ ] Add `LICENSE` file at repo root (MIT or Apache-2.0; consider dual `LICENSE-MIT`/`LICENSE-APACHE` to match dependency ecosystem convention).
- [ ] Add `THIRD_PARTY_NOTICES.md` listing all crates (current + proposed) with licenses and copyright holders.
- [ ] Add attribution section to `README.md` pointing to `THIRD_PARTY_NOTICES.md`.
- [ ] Choose OFL 1.1 font for `assets/fonts/default.ttf`; commit font + `OFL.txt` + copyright notice.
- [ ] Apply project license header to all new source files (including `src/graphics/`).

---

## 9. File / Commit Organization

**Original finding kept:** Use **separate commits** for documentation changes vs. code changes:

| Commit type | Contents | Example |
|-------------|----------|---------|
| Docs-only commit | `docs/PHASE1_ASSESSMENT.md` drift corrections; new graphics documentation | `docs: fix Phase 1 assessment drift (SIGINT handler exists, SystemSchedule v2 present)` |
| Code commit | `src/graphics/` module, `Cargo.toml` `graphics` feature, `GraphicsError`, renderer switch | `feat: add src/graphics/ module behind graphics feature flag` |
| Legal commit | `LICENSE`, `THIRD_PARTY_NOTICES.md`, `README.md` attribution | `legal: add LICENSE and THIRD_PARTY_NOTICES (P0 blocker)` |
| Test commit | Offscreen renderer tests, snapshot determinism, headless graphics tests | `test: add headless offscreen renderer tests` |

Never bundle doc fixes, license files, and new graphics code in a single commit — this makes review and reverts harder.

---

## 10. Corrections to Original Report

This section documents the corrections made relative to the original Plan B janitor report:

| # | Original claim | Corrected claim | Source |
|---|---------------|-----------------|--------|
| 1 | Missing LICENSE file was treated as non-blocking / a nice-to-have | **Missing LICENSE is a P0 blocker** — the project has no license to offer, creating a cascading compliance gap with MIT/Apache-2.0 dependencies. Must land before any graphics deps or code ships. | `LICENSING_COMPLIANCE_REPORT_ISSUE_17.md`; `PLAN_B_LICENSING_REPORT_ISSUE_17.md`; arbiter review C3 |
| 2 | Risk score of 2.5/10 presented as current/immediate risk | **Risk score is 5.5/10 pre-prerequisites → 2.5/10 post-prerequisites.** The 2.5/10 is only valid after all P0/P1 prerequisites land. Publishing 2.5/10 without that qualifier is misleading and incompatible with P0/Critical blockers. | Arbiter review §(e) "Revised risk scoring" |
| 3 | PHASE1_ASSESSMENT.md drift noted but not corrected | **Drift must be corrected before adding graphics docs:** (a) SIGINT handler exists in `src/main.rs:24-26` though doc says none; (b) SystemSchedule v2 exists in `src/game/engine.rs:96-203` though doc says minimal. Update doc first. | Verified against source: `src/main.rs:24-26`, `src/game/engine.rs:96-203` |
| 4 | No aggregated P0/P1 prerequisite list | **10 P0/P1 prerequisites aggregated** (see §10a below) — none of the 8 reports aggregated them into a single "must-fix-before-graphics" checklist. | Arbiter review §(e) prerequisite table |

### 10a. Aggregated P0/P1 Prerequisites (must land before any graphics code)

Aggregated from the arbiter review section (e), combining findings from security, licensing, determinism, and adversarial audits:

| Rank | Prerequisite | Severity | Source | Addressed by any plan? |
|------|-------------|----------|--------|----------------------|
| P0-1 | Fix SIGINT/Ctrl-C handler — coordinated terminal + GPU/window cleanup on signal | P0 / Critical | PHASE1_ASSESSMENT rank 1; Security #11; Adversarial CP1; Designer §i | No |
| P0-2 | Canonical determinism-hash CI gate (`tests/determinism_hash.rs`, two 1000-tick runs) | P0 / Critical | PHASE1_ASSESSMENT §6.4; Determinism #11-12; Oracle P0-2 | No |
| P0-3 | `main.rs` renderer-switch mechanism (terminal vs graphics; user selection) | P0 / Critical | Arbiter Round 1 #3; all plans hand-wave this | No |
| P0-4 | Unify size types (`u16` vs `u32`) across `Renderer`, `GraphicsRenderer`, `DrawSurface`, `Viewport` | P0 / Critical | Arbiter Round 1 #4; all plans | No |
| P0-5 | Unify snapshot/trait method names — one canonical `RenderSnapshot`, one method name (`draw` vs `draw_snapshot`) | P0 / Critical | Arbiter Round 1 #5; all plans | No |
| P1-6 | Asset path confinement — canonicalize, reject `..`, confine to `assets/` | P1 / High | Security #3 (High); Adversarial CP3 | No |
| P1-7 | Decode limits / resource caps — max image dimensions, max decoded bytes, max atlas size, max sprite count, max glyph cache | P1 / High | Security #4, #9 (High/Medium); Adversarial CP3 | No |
| P1-8 | `GraphicsError` enum + no swallowed errors — explicit error propagation, no `let _ =`, no `unwrap()` in production | P1 / High | Adversarial CP4; Designer §e | No |
| P1-9 | Partial-failure degradation — per-asset error isolation, render without missing font/sprite | P1 / High | Adversarial CP5; Designer §e | No |
| P2-10 | Add `LICENSE` + `THIRD_PARTY_NOTICES.md` + OFL font bundling | P0 / High (licensing) | Licensing report P0 | No |

**Total: 10 P0/P1 prerequisites, none addressed by any plan.**

---

## Bottom Line

Plan B is the recommended MVP for Issue #17, but it is **not implementable today**. The revised risk score is **5.5/10 pre-prerequisites → 2.5/10 post-prerequisites**. The missing LICENSE file is a P0 shipping blocker. PHASE1_ASSESSMENT.md drift (SIGINT handler exists; SystemSchedule v2 exists) must be corrected before graphics documentation is added. All 10 aggregated P0/P1 prerequisites must land before any graphics code is written.

---

**To post:** Copy this report into a comment on https://github.com/BenAgentCodingAccount/starstrata/issues/17 and apply the label `[subagent: janitor, plan-b-revised]`. No GitHub credentials are available in this environment; report is saved locally at `PLAN_B_JANITOR_MAINTAINABILITY_REPORT_ISSUE_17.md`. **No source files were modified.**
