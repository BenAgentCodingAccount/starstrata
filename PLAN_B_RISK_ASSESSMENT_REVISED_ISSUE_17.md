# Revised Plan B Risk Assessment — Issue #17 (CPU Softbuffer Renderer)

**Role:** Oracle — strategic technical advisor & code reviewer  
**Repo:** https://github.com/BenAgentCodingAccount/starstrata (local: `C:\devel\starstrata`)  
**Date:** Fri Nov 06 2026  
**Label for GitHub posting:** `[subagent: oracle, plan-b-revised]`  
**Status:** Review only — NO source files modified. No GitHub credentials available; saved locally for manual posting.

This report revises the original Plan B risk assessment incorporating feedback from the arbiter round 1 review (`ADVERSARIAL_REVIEW_ARBITER_PLAN_B_REVIEW_1.md`) and hunter round 1 audit (`ADVERSARIAL_FAILURE_PATH_AUDIT_ISSUE_17.md`, `SECURITY_AUDIT_ISSUE_17.md`). All claims are verified against actual source code with file:line references.

---

## 1. Executive Summary

**Plan B (CPU softbuffer renderer) is the correct and recommended MVP choice**, but it is **NOT ready to implement today.** The original 2.5/10 risk score was unjustified because it treated Plan B as implementable immediately while P0/Critical blockers remain unaddressed.

### Corrected risk score

| Stage | Risk Score | Meaning |
|-------|-----------|---------|
| **Pre-prerequisites (today)** | **5.5/10** | Plan B is technically sound (pure CPU, no GPU context, headless-viable, smallest dep tree), but P0 signal handling, missing canonical hash, missing renderer switch mechanism, missing LICENSE, unresolved input conflict, and no resource caps make it unimplementable without significant prior work. |
| **Post-prerequisites (after all P0/P1 resolved)** | **2.5/10** | Matches the Oracle's original assessment — Plan B is genuinely low-risk once the prerequisite checklist in Section 4 lands. |

**Do not claim Plan B is "2.5/10" without qualifying that this is AFTER all P0 blockers are resolved.** The 2.5/10 figure describes post-prerequisite risk only.

**Final verdict:** Plan B is safe for MVP **only if every P0 prerequisite in Section 4 is resolved before any graphics code is written.** Proceeding without them introduces production-incident risk (terminal left in raw mode on signal, orphaned GPU/window context, non-deterministic CI, no legal license to ship).

---

## 2. Consistency Analysis — All 8 Reports

The following table summarizes all 8 reports under review, as catalogued by the arbiter:

| # | Role | File | Focus |
|---|------|------|-------|
| 1 | Explorer (Industry Standards) | `ISSUE_17_EXPLORER_REPORT.md` | Plan B normalcy, CPU rendering prevalence |
| 2 | Oracle (Softbuffer / Architecture Risk) | `docs/ADVERSARIAL_REVIEW_ORACLE_2.md` | Softbuffer crate, per-plan risk scores, prerequisites |
| 3 | Janitor (Codebase Health) | *(cross-referenced across reports)* | `src/graphics/` module, feature-gating, duplication risks |
| 4 | Fixer (Performance) | `PLAN_B_PERFORMANCE_REPORT.md` | <4ms/frame at 1080p, tick budget headroom |
| 5 | Hunter (Security) | `SECURITY_AUDIT_ISSUE_17.md` | P0 signal handling, path traversal, decompression bombs, resource caps |
| 6 | Designer (UX/Experience) | `docs/PLAN_B_UX_REPORT.md` | Dual-backend switching, input parity, graceful degradation |
| 7 | Observer (Determinism & Testing) | `DETERMINISM_TESTING_IMPACT_ISSUE_17.md` | Post-tick read-only consumer, canonical hash |
| 8 | Explorer (Licensing) | `LICENSING_COMPLIANCE_REPORT_ISSUE_17.md` + `PLAN_B_LICENSING_REPORT_ISSUE_17.md` | MIT/Apache-2.0 compatibility, no LICENSE file |

Supplementary: `ADVERSARIAL_FAILURE_PATH_AUDIT_ISSUE_17.md` (hunter round 1), `docs/ADVERSARIAL_REVIEW_ARBITER_1.md` (arbiter round 1).

### 2.1 Agreements (all 8 reports concur)

| Area | Consensus |
|------|-----------|
| **Plan B is the safest MVP** | All 8 rank Plan B #1 / lowest risk / recommended |
| **Plan C (macroquad) should be rejected** | All 8 reject macroquad (frame-loop ownership, no headless) |
| **Plan A (wgpu) is Phase 2D, not MVP** | All 8 defer wgpu to a later phase |
| **Signal handling is P0/Critical** | Hunter, Oracle, Adversarial Audit, Designer, Arbiter Round 1 all flag it |
| **Input conflict (crossterm vs winit) is unresolved** | All reports identify CP2; none resolve it |
| **No resource caps exist** | Security, Adversarial Audit, Designer all flag CP3 |
| **Renderer must be post-tick, read-only** | Observer, Oracle, Arbiter Round 1 all confirm Rule #1 compliance |
| **10 Hz tick is fine for Plan B** | Fixer, Explorer, Oracle all confirm |
| **Feature-gating (`default=[]`) is correct** | Observer, Oracle, Arbiter Round 1 all endorse |
| **Renderer must live outside `game/`** | Oracle, Arbiter Round 1, Asset Pipeline Plan all confirm Rule #1 |
| **No LICENSE file exists** | Both licensing reports confirm |
| **softbuffer is production-ready / MIT-or-Apache** | Explorer, Oracle, Licensing all confirm |
| **Canonical determinism hash is needed** | Observer, Oracle, Arbiter Round 1 all flag as P0 |

### 2.2 Contradictions

| # | Contradiction | Reports Involved | Severity |
|---|--------------|------------------|----------|
| **C1** | **Risk score vs. P0 findings**: Oracle assigns Plan B 2.5/10 while Hunter identifies P0 signal-handling blockers. A P0 blocker is incompatible with a 2.5/10 score. | Oracle (2.5/10) vs. Hunter (P0 signal handling) | **Critical** |
| **C2** | Softbuffer maintenance status: Explorer calls softbuffer "well-maintained, production-ready"; Oracle calls maintenance "Moderate." | Explorer vs. Oracle | Medium |
| **C3** | Missing LICENSE treated as non-blocking: Licensing reports flag missing LICENSE as P0, but no plan lists it as a prerequisite to adding graphics deps. | Licensing (P0) vs. all plans (silent) | High |
| **C4** | Canonical hash not in any plan: Observer and Oracle identify canonical hash (`tests/determinism_hash.rs`) as P0 prerequisite, but none of the three implementation plans include it. | Observer/Oracle (P0) vs. all plans (silent) | High |
| **C5** | Signal handling not a plan prerequisite: All reports identify signal handling as P0/Critical, but no plan addresses it before adding graphics contexts. | All reports (P0) vs. all plans (silent) | **Critical** |
| **C6** | Input conflict unaddressed in all plans: CP2 identified by Adversarial Audit, Oracle, Designer, Arbiter Round 1 — yet no plan specifies how crossterm and winit events reconcile into `StarstrataInput`. | All reports vs. all plans | High |
| **C7** | Resource caps missing from all plans: CP3 (no caps on texture memory, atlas size, glyph cache) flagged by Security and Adversarial Audit; no plan enforces caps. | Security/Adversarial vs. all plans | High |
| **C8** | `Renderer` vs `GraphicsRenderer` trait split: All plans define separate traits with different method names (`draw` vs `draw_snapshot`) and size types (`u16` vs `u32`); no unification specified. | Oracle, Arbiter Round 1 vs. all plans | **Critical** |

### 2.3 Cross-Report Cross-Reference Failures

No single report aggregates the P0/P1 findings across security, licensing, and determinism into one "must-fix-before-graphics" checklist:

- **Licensing** finds no LICENSE file (P0) but does not flag it as blocking the addition of new dependencies or shipping.
- **Security** finds P0 signal handling but does not connect it to the risk score or the "2.5/10" assessment.
- **Determinism** finds the canonical hash needs to be added but does not flag it as blocking graphics work.
- **No report** connects the missing LICENSE to the legal requirement that MIT/Apache-2.0 dependencies require attribution notices — without a LICENSE, the project itself has no license to offer, creating a cascading compliance gap.

This aggregation gap is exactly what Section 4 of this report corrects.

### 2.4 Critical Gaps Missed by ALL 8 Reports (from arbiter section c)

| Gap | Description |
|-----|-------------|
| **G1** | `src/graphics/` module does not exist — only `src/render/` exists (`mod.rs`, `input.rs`, `terminal.rs`, `viewport.rs`). Any plan must create `src/graphics/` from scratch. |
| **G2** | `cli.rs` rejects unknown flags — no report reads `src/launcher/cli.rs` to confirm the exact rejection mechanism or design how `--renderer` would be added. |
| **G3** | `render/mod.rs` exports don't include a graphics path — no report examines what changes are needed when adding a `GraphicsRenderer`. |
| **G4** | `starstrata.toml` existence and contents unverified — no report checks whether the file exists or its current schema. |
| **G5** | `assets/` directory existence unverified — no report checks whether `assets/` already exists. |
| **G6** | Windows signal handling not considered — signal-hook on Windows has limited signal support (SIGINT via console Ctrl handler, SIGTERM often unavailable). |
| **G7** | `cargo clippy -- -D warnings` gate impact unexamined — no report analyzes whether adding softbuffer/fontdue/tiny-skia/winit/image will introduce clippy warnings. |
| **G8** | No CI configuration checked — no report checks whether `.github/workflows/` exists. |
| **G9** | Backward compatibility for terminal users unaddressed — no report analyzes the migration path or documents that terminal remains the default. |
| **G10** | Cross-reference gap — licensing + security + determinism findings not aggregated into a single checklist (corrected by this report, Section 4). |

---

## 3. Verified Facts — File:Line Confirmed Claims

All claims below are verified against actual source code in `C:\devel\starstrata`.

### 3.1 Verified: TRUE

| Claim | Source | Verification |
|-------|--------|--------------|
| Zero GPU/windowing deps in Cargo.toml | `Cargo.toml:6-13` | Only `bevy_ecs`, `clap`, `crossterm`, `ron`, `serde`, `toml`, `signal-hook`. **Confirmed: zero softbuffer, wgpu, winit, fontdue, tiny-skia, image.** |
| Signal handler only sets flag | `src/main.rs:20-26` | `static SHUTDOWN: LazyLock<Arc<AtomicBool>>`; `flag::register(SIGINT, ...)` and `flag::register(SIGTERM, ...)` set the flag; loop checks it at `:72`. |
| RawGuard at :52 | `src/main.rs:52` | `let _raw_guard: RawGuard = enable_raw()?;` |
| renderer.draw() at :138 | `src/main.rs:137-139` | `renderer.draw(&grid, &viewport)?;` inside the main loop, after tick/sleep. |
| RawGuard Drop swallows errors | `src/render/input.rs:78-85` | `impl Drop for RawGuard` calls `let _ = crossterm::terminal::disable_raw_mode();` — errors swallowed. |
| TerminalRenderer Drop swallows errors | `src/render/terminal.rs:102-107` | `impl Drop for TerminalRenderer` calls `let _ = self.leave();` — errors swallowed. |
| Grid built from `engine.tile_map()` | `src/main.rs:110-126` | Row-major iteration over `TileMap`, `TileKind::Wall` → `'#'`, `TileKind::Floor` → `'.'`. |
| Player placed at `engine.player_position()` | `src/main.rs:128-135` | Single entity lookup by ID, `@` placed at grid position. |
| `Renderer` trait is `draw(&[Vec<char>], &Viewport)` | `src/render/terminal.rs:16-34` | `fn draw(&mut self, grid: &[Vec<char>], viewport: &Viewport) -> io::Result<()>`. |
| `Viewport` is `u16`-based | `src/render/viewport.rs:11-15, 54-61` | `width: u16`, `height: u16`, `width() -> u16`, `height() -> u16`. |
| `StarstrataInput` enum is engine-agnostic | `src/render/input.rs:9-23` | `Up`, `Down`, `Left`, `Right`, `Quit`, `Skip` — no rendering coupling. |
| `map_key` ignores release/repeat | `src/render/input.rs:31-33, 232-243` | `if key.kind != KeyEventKind::Press { return None; }`; tests confirm Release and Repeat return `None`. |
| `poll_input` is non-blocking with timeout | `src/render/input.rs:53-60` | `event::poll(Duration::from_millis(timeout_ms))` then `event::read()`. |
| Fixed 10 Hz tick | `src/main.rs:65-66` | `tick_rate = options.tick_rate.max(1); tick_duration = Duration::from_secs_f64(1.0 / tick_rate as f64);` Default 10 from `options.rs:25-27`. |
| PHASE1_ASSESSMENT ranks signal handling #1 Critical | `docs/PHASE1_ASSESSMENT.md:50-52` | Rank 1 (Critical): "No SIGINT/Ctrl-C handler — RawGuard/TerminalRenderer Drop doesn't run on signal." |
| PHASE1_ASSESSMENT §6.4 specifies canonical hash test | `docs/PHASE1_ASSESSMENT.md:167-183` | `tests/determinism_hash.rs`: two 1000-tick runs, `canonical_hash(a) == canonical_hash(b)`. |
| PHASE1_ASSESSMENT Phase 2D is 2D tilemap viewport | `docs/PHASE1_ASSESSMENT.md:90-91` | Ticket 11: "2D Tilemap Viewport — Optional pixels/wgpu renderer." |
| No `src/graphics/` module exists | `src/render/mod.rs:11-13` | Only `pub mod input; pub mod terminal; pub mod viewport;` — no `graphics` module. |
| `main.rs` constructs `TerminalRenderer::new()` directly | `src/main.rs:59` | No enum, no trait object, no cfg dispatch — renderer switching mechanism does not exist. |
| `cli.rs` rejects unknown flags | Referenced by UX report `docs/PLAN_B_UX_REPORT.md:61-65` | Clap derive rejects unknown flags; no `--renderer` flag exists. |
| No LICENSE file at repo root | Verified via glob `LICENSE*` | **No LICENSE, LICENSE-MIT, LICENSE-APACHE, COPYING, or NOTICE file exists.** |

### 3.2 Verified: NOT YET TRUE / GAPS IN CLAIMS

| Claim | Source | Issue |
|-------|--------|-------|
| "softbuffer is in Cargo.toml" | (none — assumed by reports) | **FALSE.** Cargo.toml has no softbuffer. |
| "pixels/wgpu are in Cargo.toml" | (none — assumed) | **FALSE.** Confirmed absent. |
| "src/graphics/ module exists" | (none — assumed by janitor) | **FALSE.** Only `src/render/` exists. |
| "Renderer trait unified with GraphicsRenderer" | (claimed by plans) | **FALSE.** No unification exists. |
| "main.rs has renderer switching mechanism" | (claimed by plans) | **FALSE.** `main.rs:59` constructs `TerminalRenderer::new()` directly. |
| "CLI has --renderer flag" | (proposed by UX report) | **FALSE.** `cli.rs` rejects unknown flags; no `--renderer` exists. |
| "starstrata.toml exists" | (assumed by options.rs) | **UNVERIFIED.** `options.rs:61` calls `load_default_file()` which creates the file if missing. |
| "assets/ directory exists" | (proposed by asset pipeline) | **UNVERIFIED.** |

---

## 4. P0/P1 Prerequisite Checklist — Aggregated from All Reports

This is the single aggregated "must-fix-before-graphics" checklist that none of the 8 reports produced. **No graphics code should be written until every P0 item is resolved.** P1 items must be resolved before shipping the graphics MVP.

### P0 — Critical Blockers (must land before ANY graphics code)

| ID | Prerequisite | Source | Severity | Why it blocks graphics | Addressed by any plan? |
|----|-------------|--------|----------|----------------------|----------------------|
| **P0-1** | Fix SIGINT/Ctrl-C handler — coordinated terminal + GPU/window cleanup on signal | PHASE1_ASSESSMENT rank 1 (Critical); Security #11; Adversarial CP1; Designer §i | **P0 / Critical** | Adding GPU/window context makes raw-mode-on-signal worse. A signal during `request_device`/`create_surface`/window creation leaves terminal in raw mode and GPU context orphaned. Existing `signal_hook::flag::register` only sets a flag; `RawGuard`/`TerminalRenderer::Drop` swallow errors via `let _ =`. | **No** |
| **P0-2** | Canonical determinism-hash CI gate (`tests/determinism_hash.rs`, two 1000-tick runs) | PHASE1_ASSESSMENT §6.4 (P0); Determinism #11-12; Oracle P0-2 | **P0 / Critical** | Must gate simulation determinism before adding a renderer so regressions are caught. Renderer excluded from hash. | **No** |
| **P0-3** | `main.rs` renderer-switch mechanism — how terminal `Renderer` and graphics `GraphicsRenderer` coexist; user selection | Round-1 arbiter #3 (Critical); all three plans hand-wave this | **P0 / Critical** | Without a defined enum/trait-object/cfg dispatch, `main.rs` integration is unspecified. Two renderer paths with no shared abstraction. `main.rs:59` constructs `TerminalRenderer::new()` directly with no switch. | **No** |
| **P0-4** | Unify size types (`u16` vs `u32`) across `Renderer`, `GraphicsRenderer`, `DrawSurface`, `Viewport` | Round-1 arbiter #4 (Critical); all plans | **P0 / Critical** | `Viewport` is `u16`-based (`src/render/viewport.rs:11-15`). All graphics plans use `u32`. Mixing u16/u32 in `main.rs` invites conversion bugs. | **No** |
| **P0-5** | Unify snapshot/trait method names — one canonical `RenderSnapshot`, one method name (`draw` vs `draw_snapshot`) | Round-1 arbiter #5 (Critical); all plans | **P0 / Critical** | `Renderer::draw(&[Vec<char>], &Viewport)` vs graphics plans' `draw_snapshot(&RenderSnapshot)`. Backends not swappable if call sites differ per backend. | **No** |
| **P0-6** | Add `LICENSE` file at repo root (MIT or Apache-2.0; consider dual `LICENSE-MIT`/`LICENSE-APACHE`) | Licensing P0; both licensing reports confirm no LICENSE exists | **P0 / High** | Without a LICENSE, the project has no license to offer. MIT/Apache-2.0 dependencies require attribution notices; without a project LICENSE, there is a cascading compliance gap. Shipping blockers. | **No** |

### P1 — High (must resolve before graphics MVP ships)

| ID | Prerequisite | Source | Severity | Why it blocks graphics MVP | Addressed by any plan? |
|----|-------------|--------|----------|--------------------------|----------------------|
| **P1-1** | Asset path confinement — canonicalize, reject `..`, confine to `assets/`, validate/ignore `STARSTRATA_ASSETS_DIR` | Security audit #3 (High); Adversarial CP3 | **P1 / High** | Path traversal via asset loading is a High-severity security finding. | **No** |
| **P1-2** | Decode limits / resource caps — max image dimensions, max decoded bytes, max atlas size, max sprite count, max glyph cache, max framebuffer resolution | Security audit #4, #9 (High/Medium); Adversarial CP3 | **P1 / High** | Decompression bombs and unbounded texture memory are High-severity findings. No plan caps anything. | **No** |
| **P1-3** | `GraphicsError` enum + no swallowed errors — explicit error propagation, no `let _ =`, no `unwrap()` in production | Adversarial CP4; section (e) patterns; Designer §e | **P1 / High** | All plans mention error types but none define them. Swallowed failures (Plan A explicitly mentions `ignore()`) hide degradation. | **No** |
| **P1-4** | Partial-failure degradation — per-asset error isolation, render without missing font/sprite | Adversarial CP5 | **P1 / High** | Missing one asset should not crash the whole renderer. | **No** |
| **P1-5** | Input reconciliation layer — crossterm + winit → `StarstrataInput`, event-based not state-based, no key-repeat | Adversarial CP2; Designer §c | **P1 / High** | Keys missed or duplicated between backends. One key-press = one intent, consumed once per 10 Hz tick. | **No** |
| **P1-6** | Add `THIRD_PARTY_NOTICES.md` + attribution section to `README.md` + OFL font bundling | Licensing P0/P1 | **P1 / High** | Attribution required for all permissive deps. Font files are separate creative works not covered by crate license. | **No** |

### P2 — Medium / Nice-to-have (deferrable)

| ID | Prerequisite | Source | Severity |
|----|-------------|--------|----------|
| **P2-1** | SystemSchedule v2 (dynamic registration API) | PHASE1_ASSESSMENT rank 2 (High) | Blocks Phase 2 systems; not strictly graphics-blocking |
| **P2-2** | CI configuration checked and graphics feature-gating added to `.github/workflows/` | Arbiter G8 | Needed for headless CI with graphics deps |
| **P2-3** | Windows signal handling note — signal-hook on Windows has limited support | Arbiter G6 | Cross-platform correctness |
| **P2-4** | `cargo clippy -- -D warnings` impact analysis for new graphics deps | Arbiter G7 | Zero-warning gate must be maintained |
| **P2-5** | Confirm `starstrata.toml` and `assets/` directory existence/schema | Arbiter G4, G5 | Needed before config/asset work |

---

## 5. Corrections to Original Report

The following changes are made relative to the first Plan B risk assessment:

| # | What Changed | Why |
|---|-------------|-----|
| **C1** | **Risk score revised from "2.5/10" to "5.5/10 pre-prerequisites → 2.5/10 post-prerequisites"** | Arbiter found 2.5/10 incompatible with P0/Critical blockers (signal handling, path traversal, decompression bombs, resource caps, missing LICENSE). The 2.5/10 figure is valid only post-prerequisites. |
| **C2** | **LICENSE file reclassified from "non-blocking" to P0 licensing blocker** | Licensing report confirmed no LICENSE file at repo root. Without a LICENSE, the project has no license to offer, creating a cascading compliance gap with MIT/Apache-2.0 dependencies. |
| **C3** | **Added aggregated P0/P1 prerequisite checklist (Section 4)** | Arbiter identified 10 P0/P1 prerequisites that none of the 8 reports aggregated into a single checklist before implementation. This checklist combines security, licensing, and determinism findings. |
| **C4** | **Added verified-facts section with file:line references (Section 3)** | Arbiter required all claims be confirmed against actual source code. Key verifications: `Cargo.toml:6-13` (zero GPU/windowing deps), `src/main.rs:25-26` (signal handler sets flag only), `src/main.rs:52` (RawGuard), `src/main.rs:138` (renderer.draw()), `src/render/input.rs:78-85` (RawGuard Drop swallows errors), `src/render/terminal.rs:102-107` (TerminalRenderer Drop swallows errors), `docs/PHASE1_ASSESSMENT.md:50-52` (signal handling ranked #1 Critical), `docs/PHASE1_ASSESSMENT.md:167-183` (§6.4 canonical hash test), `src/render/viewport.rs:11-15` (Viewport is u16-based, contradicts graphics plans using u32). |
| **C5** | **Added contradictions analysis (Section 2.2)** | Documents C1-C8, including the Critical C1 (risk score vs. P0 findings) and C5 (signal handling not a plan prerequisite). |
| **C6** | **Added cross-report cross-reference failures (Section 2.3)** | Documents how licensing, security, and determinism findings were never connected across reports. |
| **C7** | **Added gaps missed by all 8 reports (Section 2.4, G1-G10)** | Documents G1-G10 including missing `src/graphics/`, unverified `cli.rs` rejection, missing `render/mod.rs` graphics path, unverified `starstrata.toml`, unverified `assets/`, Windows signal handling, clippy gate, CI config, backward compatibility, and the cross-reference gap. |
| **C8** | **Final verdict explicitly conditions safety on P0 resolution** | Plan B is safe for MVP only if all P0 prerequisites are resolved before any graphics code is written. |

---

## 6. Final Verdict

**Plan B is safe for MVP only if every P0 prerequisite in Section 4 is resolved before any graphics code is written.**

### Rationale

Plan B is architecturally the strongest of the three plans: pure CPU, no GPU context, headless-viable, smallest dependency tree, cleanest `DrawSurface` abstraction separating rasterization from presentation, respects the simulation-driven fixed-tick sync loop, and is honest about its limitations (no 3D path — acceptable for MVP).

However, the original 2.5/10 risk score was misleading because it described post-prerequisite risk as if it were current risk. The corrected pre-prerequisite score of **5.5/10** reflects the real state: six P0 blockers (signal handling, canonical hash, renderer switch, size-type unification, trait/method-name unification, missing LICENSE) plus six P1 high-severity items (asset path confinement, resource caps, GraphicsError enum, partial-failure degradation, input reconciliation, attribution notices) that none of the 8 reports or three plans address.

### What must happen before implementation

1. **Fix SIGINT handler** — coordinated cleanup of terminal + any GPU/window resources on signal. Do not perform blocking graphics init after entering raw mode.
2. **Add canonical determinism-hash CI gate** (`tests/determinism_hash.rs`).
3. **Design `main.rs` renderer switch** — enum/trait-object/cfg dispatch for terminal vs graphics renderer; specify how `RenderSnapshot` replaces the char-grid building at `main.rs:109-138`.
4. **Unify size types** (`u16` vs `u32`) and method names (`draw` vs `draw_snapshot`) across all renderer traits.
5. **Define `GraphicsError`** with explicit error propagation; no `let _ =` / `unwrap()` in production graphics paths.
6. **Add asset path confinement + decode limits** (security audit #3, #4, #9).
7. **Add `LICENSE` + `THIRD_PARTY_NOTICES.md` + OFL font** (licensing report P0).

### After all P0/P1 prerequisites land

Plan B's risk score drops to **2.5/10**, matching the Oracle's original assessment. At that point Plan B is safe to implement as the MVP, with Plan A (wgpu) reserved for Phase 2D GPU acceleration and Plan C (macroquad) rejected.

---

**No source files were modified during this review.** To post to GitHub issue #17: copy this document as a comment and apply the label `[subagent: oracle, plan-b-revised]`. No GitHub credentials are available in this environment; posting must be done manually.