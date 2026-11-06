# Adversarial Review — Plan B (CPU Softbuffer Renderer), Issue #17 — Phase 2 Deep-Dive

**Arbiter role:** Adversarial review arbiter  
**Label for GitHub posting:** `[subagent: arbiter, plan-b-review-1]`  
**Repo:** https://github.com/BenAgentCodingAccount/starstrata (local: `C:\devel\starstrata`)  
**Date:** Fri Nov 06 2026  
**Status:** Review only — NO source files modified. No GitHub credentials available; report saved locally for manual posting.

---

## 8 Reports Under Review

| # | Role | File | Focus |
|---|------|------|-------|
| 1 | Explorer (Industry Standards) | `ISSUE_17_EXPLORER_REPORT.md` | Plan B normalcy, CPU rendering prevalence |
| 2 | Oracle (Softbuffer / Architecture Risk) | `docs/ADVERSARIAL_REVIEW_ORACLE_2.md` | Softbuffer crate, per-plan risk scores, prerequisites |
| 3 | Janitor (Codebase Health) | *(findings cross-referenced across reports)* | `src/graphics/` module, feature-gating, duplication risks |
| 4 | Fixer (Performance) | `PLAN_B_PERFORMANCE_REPORT.md` | <4ms/frame at 1080p, tick budget headroom |
| 5 | Hunter (Security) | `SECURITY_AUDIT_ISSUE_17.md` | P0 signal handling, path traversal, decompression bombs, resource caps |
| 6 | Designer (UX/Experience) | `docs/PLAN_B_UX_REPORT.md` | Dual-backend switching, input parity, graceful degradation |
| 7 | Observer (Determinism & Testing) | `DETERMINISM_TESTING_IMPACT_ISSUE_17.md` | Post-tick read-only consumer, canonical hash |
| 8 | Explorer (Licensing) | `LICENSING_COMPLIANCE_REPORT_ISSUE_17.md` + `PLAN_B_LICENSING_REPORT_ISSUE_17.md` | MIT/Apache-2.0 compatibility, no LICENSE file |

Supplementary: `ADVERSARIAL_FAILURE_PATH_AUDIT_ISSUE_17.md` (Round 1 adversarial audit, hunter role) and `docs/ADVERSARIAL_REVIEW_ARBITER_1.md` (Round 1 arbiter review).

---

## (a) Executive Summary

**Overall finding: Plan B (CPU softbuffer renderer) is the correct technical choice for the MVP, but the 2.5/10 risk score assigned by the Oracle report is NOT justified given the P0 findings across all 8 reports.** All reports agree Plan B is the lowest-risk of the three plans, yet every report independently identifies P0/Critical issues that none of the plans address. The risk score of 2.5/10 treats Plan B as if it were implementable today, when in reality at least 6 P0/P1 prerequisites must land first (signal handling, canonical hash, renderer switch mechanism, size-type unification, asset path confinement, LICENSE file).

**Key conclusion:** Plan B should proceed as the MVP, but the risk score should be revised upward (to ~5.5/10 pre-prerequisites, ~2.5/10 post-prerequisites), and the final report must explicitly list the blocking prerequisites rather than implying Plan B is ready to implement.

---

## (b) Per-Report Consistency Analysis

### (b1) Agreements (all 8 reports concur)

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

### (b2) Contradictions

| # | Contradiction | Reports Involved | Severity |
|---|--------------|------------------|----------|
| **C1** | **Risk score vs. P0 findings**: Oracle assigns Plan B 2.5/10 ("lowest risk") while Hunter identifies P0 signal-handling blockers. A P0 blocker is incompatible with a 2.5/10 score. | Oracle (2.5/10) vs. Hunter (P0 signal handling) | **Critical** |
| **C2** | **Softbuffer maintenance status**: Explorer calls softbuffer "well-maintained, production-ready"; Oracle calls maintenance "Moderate (softbuffer less active)." | Explorer vs. Oracle | Medium |
| **C3** | **Missing LICENSE treated as non-blocking**: Licensing reports flag missing LICENSE as P0, but no plan lists it as a prerequisite to adding graphics deps. | Licensing (P0) vs. all plans (silent) | High |
| **C4** | **Canonical hash not in any plan**: Observer and Oracle identify canonical hash (`tests/determinism_hash.rs`) as P0 prerequisite, but none of the three implementation plans include it. | Observer/Oracle (P0) vs. all plans (silent) | High |
| **C5** | **Signal handling not a plan prerequisite**: All reports identify signal handling as P0/Critical, but no plan addresses it before adding graphics contexts. | All reports (P0) vs. all plans (silent) | **Critical** |
| **C6** | **Input conflict unaddressed in all plans**: CP2 identified by Adversarial Audit, Oracle, Designer, Arbiter Round 1 — yet no plan specifies how crossterm and winit events reconcile into `StarstrataInput`. | All reports vs. all plans | High |
| **C7** | **Resource caps missing from all plans**: CP3 (no caps on texture memory, atlas size, glyph cache) flagged by Security and Adversarial Audit; no plan enforces caps. | Security/Adversarial vs. all plans | High |
| **C8** | **`Renderer` vs `GraphicsRenderer` trait split**: All plans define separate traits with different method names (`draw` vs `draw_snapshot`) and size types (`u16` vs `u32`); no unification specified. | Oracle, Arbiter Round 1 vs. all plans | Critical |

### (b3) Cross-Report Cross-Reference Failures

The reports identify related findings but never cross-reference them:

- **Licensing** finds no LICENSE file (P0) but does not flag it as blocking the addition of new dependencies or shipping.
- **Security** finds P0 signal handling but does not connect it to the risk score or the "2.5/10" assessment.
- **Determinism** finds the canonical hash needs to be added but does not flag it as blocking graphics work.
- **No report** connects the missing LICENSE to the legal requirement that MIT/Apache-2.0 dependencies require attribution notices — without a LICENSE, the project itself has no license to offer, creating a cascading compliance gap.

---

## (c) Critical Gaps Missed by ALL 8 Reports

These issues were not identified by any of the 8 reports:

### G1: `src/graphics/` module does not exist
The janitor report's finding ("src/graphics/ module recommended") implies a new module is needed, but **no report verifies whether `src/graphics/` already exists**. It does not — only `src/render/` exists (`mod.rs`, `input.rs`, `terminal.rs`, `viewport.rs`). Any implementation plan must create `src/graphics/` from scratch, including `mod.rs`, which no report addresses.

### G2: `cli.rs` rejects unknown flags
The UX report mentions `cli.rs` rejects unknown flags (lines 82-85) but **no report reads `src/launcher/cli.rs` to confirm the exact rejection mechanism** or to design how `--renderer` would be added. Adding a renderer mode switch requires clap derive changes that no report specifies.

### G3: `render/mod.rs` exports don't include a graphics path
`src/render/mod.rs` (lines 11-18) re-exports `Renderer`, `TerminalRenderer`, `Viewport`, and input items. **No report examines what changes are needed to `mod.rs`** when adding a `GraphicsRenderer` — the re-export surface, module declarations, and trait unification all need explicit design.

### G4: `starstrata.toml` existence and contents unverified
No report checks whether `starstrata.toml` already exists in the repo root or what options it contains. The UX report proposes adding `renderer = "auto"` to it, but no one verifies the file exists or its current schema.

### G5: `assets/` directory existence unverified
The licensing and asset pipeline reports propose `assets/fonts/` and `assets/sprites/` but **no report checks whether `assets/` already exists** in the repo. If it doesn't, the first PR must create the directory structure.

### G6: Windows signal handling not considered
`signal-hook` on Windows has limited signal support (SIGINT via console Ctrl handler, SIGTERM often unavailable). **No report addresses Windows-specific signal behavior**, which is critical since the P0 signal-handling fix must work cross-platform.

### G7: `cargo clippy -- -D warnings` gate impact unexamined
The project enforces zero clippy warnings (`AGENTS.md` Command Reference). **No report analyzes whether adding softbuffer/fontdue/tiny-skia/winit/image will introduce clippy warnings** in the new graphics code or in existing code that interacts with it.

### G8: No CI configuration checked
The determinism report proposes a GitHub Actions matrix but **no report checks whether `.github/workflows/` exists** or what CI currently runs. Adding graphics deps with feature-gating requires CI changes that no report specifies.

### G9: Backward compatibility for terminal users unaddressed
No report considers how existing terminal-only users are affected by adding graphics. The UX report's `renderer = "auto"` default partially addresses this, but no report analyzes the migration path or documents that terminal remains the default.

### G10: Cross-reference gap — licensing + security + determinism findings not aggregated
No single report aggregates the P0/P1 findings across all three domains (security: signal handling; licensing: no LICENSE; determinism: no canonical hash) into a single "must-fix-before-graphics" checklist. The Oracle report comes closest (section g) but still misses items G1-G9 above.

---

## (d) Verification of Key Claims Against Source Code

All claims below verified against actual source. File:line references provided.

### Verified: TRUE

| Claim | Source | Verification |
|-------|--------|--------------|
| Fixed 10 Hz tick | `Cargo.toml` N/A; `src/main.rs:65-66` | `tick_rate = options.tick_rate.max(1); tick_duration = Duration::from_secs_f64(1.0 / tick_rate as f64);` Default 10 from `options.rs:25-27`. |
| Signal handler sets flag only | `src/main.rs:20-26` | `static SHUTDOWN: LazyLock<Arc<AtomicBool>>`; `flag::register(SIGINT, ...)` and `flag::register(SIGTERM, ...)` set the flag; loop checks it at `:72`. |
| RawGuard Drop swallows errors | `src/render/input.rs:78-85` | `impl Drop for RawGuard` calls `let _ = crossterm::terminal::disable_raw_mode();` — errors swallowed. |
| TerminalRenderer Drop swallows errors | `src/render/terminal.rs:102-107` | `impl Drop for TerminalRenderer` calls `let _ = self.leave();` — errors swallowed. |
| `renderer.draw()` called every loop iteration | `src/main.rs:137-139` | `renderer.draw(&grid, &viewport)?;` inside the main loop, after tick/sleep. |
| Grid built from `engine.tile_map()` | `src/main.rs:110-126` | Row-major iteration over `TileMap`, `TileKind::Wall` → `'#'`, `TileKind::Floor` → `'.'`. |
| Player placed at `engine.player_position()` | `src/main.rs:128-135` | Single entity lookup by ID, `@` placed at grid position. |
| No GPU/windowing deps in Cargo.toml | `Cargo.toml:6-13` | Only `bevy_ecs`, `clap`, `crossterm`, `ron`, `serde`, `toml`, `signal-hook`. **Confirmed: zero softbuffer, wgpu, winit, fontdue, tiny-skia, image.** |
| `Renderer` trait is `draw(&[Vec<char>], &Viewport)` | `src/render/terminal.rs:16-34` | Confirmed: `fn draw(&mut self, grid: &[Vec<char>], viewport: &Viewport) -> io::Result<()>`. |
| `Viewport` is `u16`-based | `src/render/viewport.rs:11-15, 54-61` | `width: u16`, `height: u16`, `width() -> u16`, `height() -> u16`. |
| `StarstrataInput` enum is engine-agnostic | `src/render/input.rs:9-23` | `Up`, `Down`, `Left`, `Right`, `Quit`, `Skip` — no rendering coupling. |
| `map_key` ignores release/repeat | `src/render/input.rs:31-33, 232-243` | `if key.kind != KeyEventKind::Press { return None; }`; tests confirm Release and Repeat return `None`. |
| `poll_input` is non-blocking with timeout | `src/render/input.rs:53-60` | `event::poll(Duration::from_millis(timeout_ms))` then `event::read()`. |
| PHASE1_ASSESSMENT ranks signal handling #1 Critical | `docs/PHASE1_ASSESSMENT.md:50-52` | Rank 1 (Critical): "No SIGINT/Ctrl-C handler — RawGuard/TerminalRenderer Drop doesn't run on signal." |
| PHASE1_ASSESSMENT ranks SystemSchedule v2 #2 High | `docs/PHASE1_ASSESSMENT.md:50-52` | Rank 2 (High): no dynamic registration. |
| PHASE1_ASSESSMENT §6.4 specifies canonical hash test | `docs/PHASE1_ASSESSMENT.md:167-183` | `tests/determinism_hash.rs`: two 1000-tick runs, `canonical_hash(a) == canonical_hash(b)`. |
| PHASE1_ASSESSMENT Phase 2D is 2D tilemap viewport | `docs/PHASE1_ASSESSMENT.md:90-91` | Ticket 11: "2D Tilemap Viewport — Optional pixels/wgpu renderer." |

### Verified: NOT YESTRUE / GAPS IN CLAIMS

| Claim | Source | Issue |
|-------|--------|-------|
| "softbuffer is in Cargo.toml" | (none — assumed by reports) | **FALSE.** Cargo.toml has no softbuffer. All reports assume it will be added but none verify current absence. |
| "pixels/wgpu are in Cargo.toml" | (none — assumed) | **FALSE.** Confirmed absent. Security audit correctly notes this. |
| "src/graphics/ module exists" | (none — assumed by janitor) | **FALSE.** Only `src/render/` exists. No `src/graphics/` directory or module. |
| "Renderer trait unified with GraphicsRenderer" | (claimed by plans) | **FALSE.** No unification exists. `Renderer` (char-grid) and any future `GraphicsRenderer` are entirely separate. |
| "main.rs has renderer switching mechanism" | (claimed by plans) | **FALSE.** `main.rs:59` constructs `TerminalRenderer::new()` directly. No enum, no trait object, no cfg dispatch. |
| "CLI has --renderer flag" | (proposed by UX report) | **FALSE.** `cli.rs` rejects unknown flags; no `--renderer` exists. |
| "starstrata.toml exists" | (assumed by options.rs) | **UNVERIFIED.** `options.rs:61` calls `load_default_file()` which creates the file if missing. No report checks if it currently exists in the repo. |
| "assets/ directory exists" | (proposed by asset pipeline) | **UNVERIFIED.** No report checks. |

---

## (e) Overall Risk Re-Assessment

### Why 2.5/10 is not justified

The Oracle report assigns Plan B a 2.5/10 risk score. This score treats Plan B as implementable today, but the following P0/P1 findings from across all 8 reports are **unaddressed prerequisites** that must land before any graphics code:

| Prerequisite | Source | Severity | Addressed by any plan? |
|-------------|--------|----------|----------------------|
| Fix SIGINT handler (terminal + GPU/window cleanup on signal) | PHASE1_ASSESSMENT rank 1; Security #11; Adversarial CP1; Designer §i | **P0 / Critical** | No |
| Canonical determinism-hash CI gate (`tests/determinism_hash.rs`) | PHASE1_ASSESSMENT §6.4; Determinism #11-12; Oracle P0-2 | **P0 / Critical** | No |
| `main.rs` renderer switching mechanism (terminal vs graphics) | All plans hand-wave; Oracle P0-3; Arbiter Round 1 | **P0 / Critical** | No |
| Unify size types (`u16` vs `u32`) | Oracle P0-4; Arbiter Round 1; all plans | **P0 / Critical** | No |
| Unify snapshot/trait method names (`draw` vs `draw_snapshot`) | Oracle P0-5; Arbiter Round 1; all plans | **P0 / Critical** | No |
| Asset path confinement (reject `..`, confine to `assets/`) | Security #3 (High); Adversarial CP3 | **P1 / High** | No |
| Decode limits / resource caps | Security #4, #9 (High/Medium); Adversarial CP3 | **P1 / High** | No |
| `GraphicsError` enum + no swallowed errors | Adversarial CP4; Designer §e | **P1 / High** | No |
| Partial-failure degradation | Adversarial CP5; Designer §e | **P1 / High** | No |
| Add `LICENSE` + `THIRD_PARTY_NOTICES.md` + OFL font | Licensing P0 | **P0 / High** | No |

### Revised risk scoring

| Stage | Risk Score | Justification |
|-------|-----------|---------------|
| **Pre-prerequisites (today)** | **5.5/10** | Plan B is technically sound, but P0 signal handling, missing canonical hash, missing renderer switch, missing LICENSE, and unresolved input conflict make it unimplementable without significant prior work. |
| **Post-prerequisites (after all P0/P1 fixed)** | **2.5/10** | Matches Oracle's assessment — Plan B is genuinely low-risk once the prerequisites land. |

### Consistency verdict

The 2.5/10 score is **only valid post-prerequisites**. As currently published, it is misleading because it implies Plan B can be implemented immediately. All 8 reports identify P0 issues that none address, yet none of them adjust the risk score accordingly. This is a cross-report consistency failure.

---

## (f) Specific Corrections Needed Before Final Report Compilation

### Corrections to the Oracle report (risk score)

1. **Revise Plan B risk score from 2.5/10 to 5.5/10 (pre-prerequisites)**, with a note that it drops to 2.5/10 after all P0/P1 prerequisites land.
2. **Clarify softbuffer maintenance status**: Reconcile Explorer's "well-maintained" with Oracle's "moderate/less active." The softbuffer crate (rust-windowing org) is actively maintained but has lower release frequency than wgpu — characterize as "stable, production-ready, moderate release cadence."
3. **Add the missing prerequisites table** (from section e above) as a required pre-implementation checklist.

### Corrections to be applied across all reports

4. **Cross-reference the P0 findings**: Each report should reference the others' P0 findings (security's signal handling, licensing's missing LICENSE, determinism's missing canonical hash) rather than treating them in isolation.
5. **Add verification section**: Each report should include file:line verification against actual source code (as done in section d above).
6. **Address the janitor gap**: Confirm whether `src/graphics/` exists (it does not) and specify what new files/modules are needed.
7. **Add Windows signal handling note**: signal-hook behavior on Windows differs; the P0 fix must be cross-platform.

### Corrections to the final compiled report

8. **The final report must state explicitly**: "Plan B is the recommended MVP, but it is NOT ready to implement today. The following P0 prerequisites must land first: [list]."
9. **The final report must include a single aggregated "must-fix-before-graphics" checklist** combining all P0/P1 items from security, licensing, determinism, and the adversarial audits.
10. **The final report must not claim Plan B can ship without a LICENSE file** — the licensing P0 is a shipping blocker, not a nice-to-have.

---

## Posting Instructions

No GitHub credentials (`gh` CLI, `GITHUB_TOKEN`, or stored git credentials) are available in this environment. To post:

1. Copy the contents of `C:\devel\starstrata/ADVERSARIAL_REVIEW_ARBITER_PLAN_B_REVIEW_1.md`.
2. Post as a comment on https://github.com/BenAgentCodingAccount/starstrata/issues/17.
3. Apply the label: `[subagent: arbiter, plan-b-review-1]`.

**No source files were modified during this review.**
