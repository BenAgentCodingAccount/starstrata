# Adversarial Failure-Path Audit — Issue #17 Custom 2D Graphics Engine (Round 1)

**Project:** Starstrata (`https://github.com/BenAgentCodingAccount/starstrata`)  
**Auditor role:** hunter / adversarial-review  
**Label:** `[subagent: hunter, adversarial-review-1]`  
**Date:** Fri Nov 06 2026  
**Status:** Research & analysis only — NO source files modified.  
**Scope:** Review of Plans A, B, C plus security audit report, asset pipeline plan, determinism/testing report, UX report.

---

## (a) Executive Summary

All three implementation plans for issue #17 (custom 2D graphics engine) are **design-only deliverables with no code written yet**. This audit reviews them adversarially for failure-path safety: swallowed failures, retry exhaustion, error conversion, resource exhaustion, partial failure, signal handling, headless CI, thread safety, and input handling.

### Overall verdict

| Rank | Plan | Failure-path safety | Primary weakness |
|------|------|---------------------|------------------|
| 1 (safest) | **Plan B** (softbuffer CPU) | Moderate | Input conflict (crossterm vs winit), signal handling not addressed, no resource caps |
| 2 | **Plan A** (wgpu GPU) | Moderate-Low | `ignore()` swallowed failures, no error conversion details, no resource caps, GPU complexity, signal handling not addressed |
| 3 (riskiest) | **Plan C** (macroquad) | Low | **No headless mode** (critical), macroquad owns frame loop (architectural mismatch), panic-on-failure drawing, input replaced wholesale (key loss/duplication), signal handling during blocking `next_frame().await` |

### Cross-cutting finding

**All three plans fail to address the pre-existing signal-handling debt (PHASE1_ASSESSMENT P0, "Critical") before introducing graphics contexts.** The existing `main.rs` uses `signal_hook::flag::register(SIGINT/SIGTERM)` + `RawGuard` RAII, but:
- `TerminalRenderer::Drop` swallows errors via `let _ = self.leave()` (`src/render/terminal.rs:104`)
- `RawGuard::Drop` swallows errors via `let _ = disable_raw_mode()` (`src/render/input.rs:82`)
- If a signal arrives during GPU/window init (blocking call), the `SHUTDOWN` flag is set but the blocking call does not check it → terminal left in raw mode, orphaned GPU context.

**This must be fixed before ANY graphics layer is added.** Adding GPU/windowing makes it worse (two cleanup systems to coordinate: terminal + GPU/window).

### Cross-cutting finding #2

**All three plans have an unresolved input conflict.** The existing code uses crossterm terminal input (`poll_input` → `map_key`). Plans A and B keep `input.rs` untouched (crossterm) but their graphics backends need winit window events. Plan C replaces crossterm entirely with macroquad's state-based `is_key_pressed`. None of the plans reconcile how key events flow from the windowing layer into the `StarstrataInput` enum without keys being missed or duplicated.

---

## (b) Per-Plan Failure Mode Tables

### Plan A — wgpu GPU backend (`plan_a_wgpu.md`)

| # | Failure mode | Severity | Likelihood | Detection | Mitigation (as proposed) | Gap / Audit concern |
|---|-------------|----------|------------|-----------|--------------------------|---------------------|
| A1 | wgpu adapter/device creation fails (no GPU, driver issues, headless without llvmpipe) | High | Medium | Renderer construction fails; window never opens | "Try hardware adapter, then software/llvmpipe, then `GraphicsError::NoAdapter`" | No retry with backoff. No definition of "software/llvmpipe" in wgpu terms (wgpu has no direct llvmpipe equivalent; needs Vulkan software adapter or DX12 WARP). `GraphicsError` enum not defined in plan. |
| A2 | wgpu surface configuration fails (size 0, unsupported format, present mode unavailable) | High | Medium | `surface.configure()` returns error; first frame fails | Not addressed in plan | No error conversion strategy. No fallback resolution. No user-facing message. |
| A3 | Swallowed failures: `let _ =` / `ignore()` in adapter selection and tests | Medium | High | Errors silently ignored; degraded behavior with no diagnostics | Plan explicitly says "test `ignore()`s gracefully" | **Swallowed-failure risk.** `ignore()` in production code hides adapter failures. No logging of which adapter was selected or why fallback occurred. |
| A4 | glyphon/fontdue font load failure (missing TTF, corrupt font, missing glyphs) | Medium | Medium | Text renders as boxes or not at all; no error surfaced | Not addressed in plan | No error conversion. No fallback font. No degradation path (text just missing). |
| A5 | wgpu `DeviceLost` / `OutOfMemory` / `Timeout` during frame | High | Low-Medium | Frame fails; panic or silent skip | Not addressed in plan | wgpu device loss is common (driver reset, power management). No device-lost handling, no recreation path, no user-facing error. |
| A6 | Unbounded GPU memory: texture atlas growth, glyph atlas (glyphon dynamic LRU), framebuffers | High | Medium | GPU OOM; driver eviction; slowdown | Not addressed in plan | **No caps anywhere.** No max texture memory, no max atlas dimensions, no max glyph cache entries, no LRU eviction policy. Security audit Finding 9 explicitly flags this. |
| A7 | Partial failure: tile atlas loads but font loading fails (or vice versa) | Medium | Medium | Renderer construction fails entirely OR text missing silently | Not addressed in plan | No per-asset error isolation. No graceful degradation (e.g., render without text). |
| A8 | Signal (SIGINT/SIGTERM) during wgpu device/window init | High | Medium | `SHUTDOWN` flag set but blocking `request_device`/`create_surface` continues; terminal left in raw mode; orphaned GPU context | Not addressed in plan | **Critical pre-existing debt.** Existing `main.rs` signal handler only sets a flag. Blocking GPU init never checks it. `RawGuard`/`TerminalRenderer::Drop` swallow errors. No coordinated cleanup of terminal + GPU on signal. |
| A9 | Headless CI: offscreen wgpu texture path fails (no Vulkan/Metal/DX12, no llvmpipe) | Medium | Medium | Headless test fails to construct renderer | "Try hardware, then software/llvmpipe, then `GraphicsError::NoAdapter`" | `ignore()` swallows failures in tests. No clear definition of software adapter for wgpu. |
| A10 | Input: crossterm terminal input vs winit window events — keys missed or duplicated | Medium | High | Player doesn't move; double-movement; keys stuck | `input.rs` "untouched" per plan | **Unresolved.** Plan A leaves crossterm input in place but wgpu renderer needs winit events. No reconciliation layer. Keys polled from terminal won't reach graphics window; window keys won't reach crossterm. |
| A11 | Thread safety: save/load (#5) on background thread while rendering | Low (deferred in MVP) | Low | Data race if added later | Save/load "Deferred" in MVP scope | wgpu `Queue`/`Device` are `Send + Sync` but textures are not `Sync`. No mutex/arc strategy described for cross-thread renderer access. |
| A12 | `main.rs` integration: two renderer traits (`Renderer` + `GraphicsRenderer`) — selection logic errors | Medium | Medium | Wrong renderer constructed; panic on unsupported feature | Enum wrapper or `if/else` with `cfg`; plan acknowledges this risk | No error path if both features enabled or neither. No validation of `--renderer` flag against compiled-in backends. |

### Plan B — CPU softbuffer renderer (`plan_b_softbuffer.md`)

| # | Failure mode | Severity | Likelihood | Detection | Mitigation (as proposed) | Gap / Audit concern |
|---|-------------|----------|------------|-----------|--------------------------|---------------------|
| B1 | softbuffer `Buffer::present()` fails (misconfigured driver, window lost) | High | Medium | Frame not displayed; renderer returns `Err` | "Offscreen path uses same drawing code" | Mitigation only helps headless. Windowed-mode present failure has **no fallback, no retry, no user-facing error**. `io::Result` return type is good but no conversion strategy documented. |
| B2 | softbuffer buffer creation fails (window size 0, invalid pixel format) | High | Medium | Renderer construction fails | Not addressed | No fallback resolution. No retry. |
| B3 | fontdue font load failure (missing TTF, corrupt font) | Medium | Medium | Text missing; renderer construction may fail | "Bundle known OFL font; test ASCII range first" | No fallback font. No graceful degradation (render without text). No error conversion to user-facing message. |
| B4 | tiny-skia rasterization error (invalid path, transform overflow) | Medium | Low | Shape not drawn; silent skip or panic | Not addressed | tiny-skia functions return `Result` in some cases; plan does not describe error handling. |
| B5 | Swallowed failures: existing `let _ =` patterns in terminal cleanup (`TerminalRenderer::Drop`, `RawGuard::Drop`) | Medium | High | Terminal left in raw mode on crash/signal | Not addressed | **Carried over from existing codebase.** `let _ = self.leave()` and `let _ = disable_raw_mode()` swallow errors during drop. |
| B6 | Unbounded CPU memory: sprite atlas growth, image buffers | Medium | Medium | Memory growth; OOM on long sessions | MVP uses small resolution (320x320) | **No caps.** No max atlas size, no max sprite count, no CPU memory budget. Resolution cap is incidental (MVP scope), not architectural. |
| B7 | Partial failure: tile atlas loads but font loading fails | Medium | Medium | Renderer construction may fail entirely | Not addressed | No per-asset error isolation. No graceful degradation. |
| B8 | Signal during softbuffer window init | High | Medium | `SHUTDOWN` flag set; blocking window creation continues; terminal left in raw mode | Not addressed | Same critical pre-existing debt as Plan A. `main.rs` enters raw mode before renderer construction; signal during init leaves terminal dirty. |
| B9 | Headless CI: offscreen path via `image::RgbaImage` | Low (good) | Low | N/A | `DrawSurface` trait abstracts windowed/offscreen; headless uses `OffscreenRenderer` | **Strength.** Plan B is headless-viable. No GPU, no display needed. |
| B10 | Input: crossterm terminal input vs winit window events — keys missed or duplicated | Medium | High | Player doesn't move; double-movement | `input.rs` "untouched" per plan | **Unresolved.** Same as Plan A. softbuffer needs winit events for window; crossterm polls terminal. No reconciliation. |
| B11 | Thread safety: save/load (#5) on background thread while rendering | Low (deferred in MVP) | Low | Data race if added later | Save/load "Deferred" (Phase 2) | softbuffer `Buffer` is typically not `Send`/`Sync`. No cross-thread access strategy described. |

### Plan C — macroquad immediate-mode renderer (`IMPLEMENTATION_PLAN_C_MACROQUAD.md`)

| # | Failure mode | Severity | Likelihood | Detection | Mitigation (as proposed) | Gap / Audit concern |
|---|-------------|----------|------------|-----------|--------------------------|---------------------|
| C1 | **macroquad has NO headless mode — requires window/GPU/display** | **Critical** | **Certain** (on headless CI) | Graphics tests cannot start; `cargo test --features graphics` hangs or fails on headless runners | "Use Xvfb (virtual framebuffer)" | **Critical failure.** Xvfb is a workaround, not a solution. Adds dependency on X11 libraries in CI. Plan C's own headless test is `#[cfg(not(feature = "graphics"))]` — i.e., it tests simulation only, NOT graphics. |
| C2 | macroquad owns frame loop (`#[macroquad::main]`, `next_frame().await`) — incompatible with existing fixed-tick sync loop | High | Certain | Architecture mismatch; `main.rs` must be rewritten; fixed 10 Hz tick via accumulator inside macroquad loop | Accumulator pattern (Option C1 recommended) | **Architectural risk.** Option C2 (external sync loop driving macroquad) explicitly declared "not viable." Accumulator pattern is standard but couples simulation timing to display refresh. `next_frame().await` runs at ~60 FPS regardless of tick rate. |
| C3 | macroquad drawing functions panic on failure (no `Result` return) | High | Medium | Crash on invalid texture, invalid coordinates, GPU error | Not addressed | macroquad immediate-mode API (`draw_rectangle`, `draw_text`, etc.) does not return `Result`. Failures panic or silently corrupt frame. No error conversion to user-facing message. |
| C4 | `load_texture` failure (missing PNG, corrupt PNG, path traversal) | Medium | Medium | Startup crash; missing tiles/sprites | "Provide clear error messages if assets missing" | `load_texture` returns `Result` — good. But plan does not describe partial asset loading degradation. If player.png missing but wall.png loads: crash or missing player? Not specified. |
| C5 | Signal during `next_frame().await` (blocking ~16 ms) | Medium | Medium | Up to 16 ms shutdown delay; `SHUTDOWN` flag checked at loop top | "Max delay ~16 ms — acceptable for game loop" | **Marginal.** 16 ms is acceptable for a game, but if macroquad's window blocks longer (driver stall, vsync wait), shutdown delay grows. No terminal raw mode in graphics build (marked Low), BUT Plan C replaces `main.rs` entirely — existing `signal_hook` + `RawGuard` setup is removed and not re-established in the macroquad main. |
| C6 | Input: crossterm replaced by macroquad `is_key_pressed` (state-based vs event-based) | Medium | High | Keys stuck (held across frames), missed key releases, duplicated movement | "Drop crossterm for graphics build. `StarstrataInput` enum stays; only polling mechanism changes." | **Semantic mismatch.** crossterm `poll_input` is event-based (key press/release). macroquad `is_key_pressed` is state-based (key held down this frame). A key held down generates continuous "pressed" state — could cause repeated movement per frame instead of per tick. No key-repeat handling, no debounce, no event→intent queue bridging. |
| C7 | Resource exhaustion: macroquad manages GPU resources internally — no user control | Medium | Medium | GPU memory growth; driver eviction | Not addressed | No caps on texture memory, no atlas limits, no control over macroquad's internal batching/buffer growth. |
| C8 | Partial failure: some textures load, others fail | Medium | Medium | Missing sprites/tiles; silent or crash | Not addressed | No per-asset error isolation. No graceful degradation. |
| C9 | Thread safety: save/load (#5) on background thread while macroquad renders | Low (deferred in MVP) | Low | Data race if added later | macroquad is single-threaded by design | macroquad types (`Texture2D`, `Font`) are generally not `Send`/`Sync`. Cannot share renderer state across threads. No strategy described. |
| C10 | Snapshot staleness: same `RenderSnapshot` drawn up to 100 ms behind tick | Low | Medium | Visual lag; not a correctness issue | Documented as acceptable | Read-only, idempotent — not a failure, but worth noting. |

---

## (c) Cross-Plane Failure Patterns

The following failure patterns appear in **all three plans** and must be addressed regardless of which plan is selected:

### CP1: Signal handling + GPU/window init (Critical, pre-existing)
All three plans build on `main.rs` which:
- Installs `signal_hook::flag::register(SIGINT/SIGTERM)` before raw mode entry
- Enters raw terminal mode via `RawGuard` (errors swallowed on drop)
- Constructs renderer after raw mode entry

If a signal arrives during graphics context creation (blocking wgpu `request_device`, softbuffer window creation, or macroquad init), the `SHUTDOWN` flag is set but the blocking call never checks it. The `RawGuard`/`TerminalRenderer::Drop` both swallow errors via `let _ =`. Result: terminal left in raw mode, alternate screen not restored, GPU context orphaned.

**Must fix before any graphics code:** Implement a coordinated signal handler that restores terminal state AND drops GPU/window resources on signal. Do not perform blocking graphics init after entering raw mode without signal-aware wrapping.

### CP2: Input conflict — crossterm terminal vs graphics windowing
- **Plan A:** Keeps crossterm `input.rs` untouched; wgpu renderer needs winit events. No reconciliation.
- **Plan B:** Keeps crossterm `input.rs` untouched; softbuffer needs winit events for window. No reconciliation.
- **Plan C:** Replaces crossterm entirely with macroquad state-based `is_key_pressed`. Semantic mismatch (event-based vs state-based).

All three risk **missed keys** (input polled from wrong source) or **duplicated keys** (input polled from both sources, or state-based holding causing per-frame repetition instead of per-tick).

### CP3: No resource exhaustion caps
None of the plans cap:
- GPU texture memory (Plan A) / CPU memory (Plan B)
- Sprite atlas dimensions or entry count
- Glyph cache size (Plan A: glyphon dynamic LRU; Plan B/C: no glyph cache described)
- Framebuffer dimensions

Security audit Findings 4, 9, and 10 explicitly flag unbounded texture memory, sprite atlas growth, and malicious font/PNG as high-severity risks.

### CP4: No error conversion strategy
None of the plans define how low-level backend errors are converted to meaningful user-facing errors:
- wgpu: `DeviceLost`, `OutOfMemory`, surface configuration errors
- softbuffer: `present()` failure
- fontdue: font load failure, glyph rasterization failure
- tiny-skia: rasterization error
- macroquad: panic-on-failure drawing functions

All three plans mention `GraphicsError` or `io::Result` but none define the error enum, error variants, or user-facing messages.

### CP5: No partial-failure degradation
None of the plans describe what happens when:
- Tile atlas loads but font loading fails
- Player sprite loads but wall texture fails
- Some assets are corrupt, others valid

The default behavior across all three appears to be: **fail hard or silently skip**, with no graceful degradation (e.g., render without text, render with placeholder colors).

---

## (d) Critical Failure Paths That Must Be Addressed Before Implementation

These are blocking issues. Any implementation that proceeds without addressing them will have production incidents:

1. **Signal handling + graphics context coordination (P0 blocker).** Fix the existing `main.rs` signal-handling debt before adding GPU/windowing. A signal during `request_device`/`create_surface`/window creation must restore the terminal AND drop GPU resources. Blocking graphics init must not occur after entering raw mode without signal-aware wrapping.

2. **Input reconciliation layer.** Define how key events flow from crossterm (terminal) and/or winit/macroquad (window) into `StarstrataInput` without keys being missed or duplicated. If using state-based input (macroquad), add key-repeat/debounce semantics matching the 10 Hz tick model.

3. **`GraphicsError` error type with user-facing conversion.** Define a `GraphicsError` enum wrapping wgpu/softbuffer/fontdue/tiny-skia/macroquad errors. Every backend init function must return `Result<_, GraphicsError>`. No `unwrap()`, no `let _ =` in production code paths.

4. **Resource exhaustion caps.** Define and enforce: max texture memory budget, max atlas dimensions, max sprite/atlas entry count, max glyph cache size with LRU eviction, max framebuffer resolution. Reject assets exceeding limits before allocation (Security audit Findings 4, 9).

5. **Partial-failure degradation.** Define per-asset error isolation: if font fails, render without text (placeholder); if one sprite fails, render with fallback color. Never let a single missing asset crash the whole renderer.

6. **Headless CI strategy per plan.** Plan C cannot run graphics tests headless (no offscreen mode). Must either use Xvfb in CI (adds X11 dependency) or accept that graphics tests are compile-only on headless runners. Plans A and B have offscreen paths but Plan A's `ignore()` swallowing must be replaced with explicit error reporting.

---

## (e) Specific Error-Handling Code Patterns Required

The following patterns should be mandated in all three plans before implementation:

### 1. No swallowed errors in production code
```rust
// BAD — swallowed failure
let _ = adapter.request_device(...);
let _ = self.leave();  // in Drop

// GOOD — explicit error propagation
let device = adapter.request_device(...)
    .map_err(|e| GraphicsError::WgpuDeviceCreation { source: e })?;
```

### 2. `GraphicsError` enum with user-facing messages
```rust
#[derive(Debug)]
pub enum GraphicsError {
    NoAdapter { tried: Vec<AdapterInfo> },
    DeviceCreation { source: wgpu::Error },
    SurfaceConfiguration { source: wgpu::SurfaceError, width: u32, height: u32 },
    FontLoad { path: PathBuf, source: fontdue::Error },
    TextureLoad { path: PathBuf, source: image::Error },
    PresentFailed { source: softbuffer::Error },
    ResourceExhausted { resource: &'static str },
    SignalShutdown,
}

impl GraphicsError {
    pub fn user_message(&self) -> &'static str { ... }
}
```

### 3. Adapter/device fallback chain with retry limits (Plan A)
```rust
enum AdapterPreference { Hardware, Software, LlvmPipe }
fn select_adapter(instance: &wgpu::Instance) -> Result<wgpu::Adapter, GraphicsError> {
    // Try hardware, then software/llvmpipe, then error — no ignore()
    // Log which adapter was selected and why
}
```

### 4. RAII guard for coordinated cleanup (signal + GPU + terminal)
```rust
struct GraphicsContext {
    window: Option<winit::window::Window>,
    device: Option<wgpu::Device>,
    queue: Option<wgpu::Queue>,
    surface: Option<wgpu::Surface>,
    raw_guard: Option<RawGuard>,
    terminal_renderer: Option<TerminalRenderer>,
}

impl Drop for GraphicsContext {
    fn drop(&mut self) {
        // Drop GPU resources first, then terminal, logging any errors
        // Never swallow: log errors via tracing/debug
    }
}
```

### 5. Signal handler that coordinates all cleanup
```rust
static SHUTDOWN: LazyLock<Arc<AtomicBool>> = ...;
// On signal: set flag AND initiate coordinated cleanup
// GraphicsContext drop must run on signal path
```

### 6. Per-asset error isolation (partial failure)
```rust
struct AssetStore {
    tiles: HashMap<TileKind, Result<Texture, GraphicsError>>,
    font: Result<Font, GraphicsError>,
    player: Result<Texture, GraphicsError>,
}
// Render skips failed assets with placeholder, never crashes
```

### 7. Resource caps enforcement
```rust
const MAX_TEXTURE_MEMORY_BYTES: usize = 256 * 1024 * 1024;
const MAX_ATLAS_DIMENSION: u32 = 2048;
const MAX_GLYPH_CACHE_ENTRIES: usize = 4096;
```

### 8. Input unification (crossterm + winit → `StarstrataInput`)
```rust
enum InputSource { Crossterm, Winit }
fn poll_unified_input(...) -> io::Result<Option<StarstrataInput>> {
    // Poll both sources, deduplicate, convert to StarstrataInput
    // State-based (macroquad) input needs key-repeat debounce aligned to 10 Hz tick
}
```

---

## (f) Ranking by Failure-Path Safety

| Rank | Plan | Score | Rationale |
|------|------|-------|-----------|
| **1 (safest)** | **Plan B** (softbuffer CPU) | ~6.5/10 | CPU-only, no GPU context, headless-viable via `image::RgbaImage`, `io::Result` error propagation, `DrawSurface` abstraction cleanly separates drawing from presentation. Weaknesses: input conflict unresolved, signal handling not addressed, no resource caps, no partial-failure degradation. |
| **2** | **Plan A** (wgpu GPU) | ~5/10 | Has fallback chain (hardware → software → `NoAdapter`), headless via offscreen texture, separate `GraphicsError` type planned. Weaknesses: `ignore()` swallowed failures explicitly mentioned, no error conversion details, no resource caps, GPU complexity (DeviceLost, surface config), signal handling not addressed, input conflict unresolved. |
| **3 (riskiest)** | **Plan C** (macroquad) | ~3/10 | **No headless mode** (critical — graphics tests cannot run on headless CI without Xvfb), macroquad owns frame loop (architectural mismatch with fixed-tick model), panic-on-failure drawing functions (no `Result`), input replaced wholesale with state-based API (key loss/duplication risk), signal handling during blocking `next_frame().await`, no resource caps. Only strengths: immediate-mode simplicity, built-in text/shapes, fastest path to visual MVP. |

### Recommendation

**Plan B is the safest starting point** for MVP, with Plan A as a Phase 2 GPU upgrade. Plan C should not be adopted unless headless CI without Xvfb is explicitly deprioritized and the frame-loop ownership risk is accepted.

**Before implementing any plan:** Address CP1–CP5 (cross-cutting failure patterns) and the six critical failure paths in section (d). The signal-handling fix (CP1) is a hard prerequisite — no graphics context should be created before it is resolved.

---

*No source files were modified during this audit. To post to GitHub issue #17: copy this document as a comment and apply label `[subagent: hunter, adversarial-review-1]`.*
