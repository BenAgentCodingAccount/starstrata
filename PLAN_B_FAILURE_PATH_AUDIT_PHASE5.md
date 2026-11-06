# Phase 5 Failure-Path Audit — Plan B (CPU Softbuffer Renderer)
**Issue:** #17 — Custom 2D Graphics Engine  
**Auditor role:** hunter / failure-path auditor (Phase 5 of deep-dive)  
**Label:** `[subagent: hunter, plan-b-final-review]`  
**Date:** Fri Nov 06 2026  
**Status:** Research & analysis only — NO source files modified.  
**Scope:** Audit of the compiled final report at `C:\Users\Ben\.opencode\plan\plan_b_final_report_complete.md` against the actual source tree at `C:\devel\starstrata`.

---

## (a) Executive Summary

The compiled final report is **thorough on prerequisites (P0-1 through P0-6, P1-1 through P1-6, P2-1 through P2-5) and cross-cutting patterns (CP1–CP5)** inherited from the Round 1 hunter audit. However, it has **significant blind spots in the failure-path domain** that are specific to a CPU softbuffer renderer built on `softbuffer` + `fontdue` + `tiny-skia` + `winit` + `image`.

Key findings:

1. **Missing failure modes:** The report does not cover font rendering panics (fontdue), sprite atlas corruption, window resize mid-render, concurrent access to shared softbuffer buffers, or partial asset loading corruption. These are real, non-theoretical failure modes for a softbuffer pipeline.

2. **Missing P0 items:** The report's P0-1 through P0-6 omit headless CI softbuffer window creation, font load failure handling, terminal resize during rendering, and input event loss between crossterm and winit. At minimum, headless CI softbuffer initialization and font load failure should be P0.

3. **Error handling gaps:** `GraphicsError` (P1-3) as currently conceived is insufficient. There is no handling for partial-frame renders (frame half-written to terminal/buffer), buffer present failures mid-frame, decode failures mid-session, or error context (which renderer, which operation, recoverable vs fatal). Raw `io::Error` carries no renderer context.

4. **Input path failure:** The crossterm↔winit reconciliation is flagged as CP2/P1-5 but never elevated to P0. Specific risks: keys delivered to the wrong backend, keys lost between polling layers (0-timeout poll, one event per poll), unknown keys silently mapped to `Skip`, release/repeat events dropped.

5. **Signal timing:** `signal_hook::flag::register` only sets an `AtomicBool`. If SIGINT/SIGTERM arrives during winit event polling, softbuffer buffer creation, or `present()`, the flag is set but the blocking call never checks it. `RawGuard::Drop` and `TerminalRenderer::Drop` both swallow errors via `let _ =`. There is **no guaranteed cleanup path** — on signal, the terminal can be left in raw mode / alternate screen with an orphaned softbuffer window.

**Overall assessment:** Plan B remains the safest of the three plans (CPU-only, no GPU context, headless-viable), but the compiled report **understates the failure-path risk** by treating several critical items as P1/P2 or omitting them entirely. Before any softbuffer code is written, the signal-handling coordination, input reconciliation, and `GraphicsError` taxonomy must be resolved. Without these, Plan B is **not safe to ship**.

**Final safety rating: 4.5/10 pre-mitigation → ~6.5/10 post-mitigation** (see section (e)).

---

## (b) Per-Failure-Mode Table

| # | Failure mode | Severity | Likelihood | Detection | Mitigation (as proposed in report) | Gap / Audit concern |
|---|-------------|----------|------------|-----------|------------------------------------|---------------------|
| B1 | softbuffer `Buffer::present()` fails (window lost, driver issue) | High | Medium | Frame not displayed; `present()` returns `Err` | "Offscreen path uses same drawing code" | Only helps headless. Windowed-mode present failure has **no fallback, no retry, no user-facing error**. `io::Result` return type is good but no conversion strategy documented. |
| B2 | softbuffer buffer creation fails (window size 0, invalid pixel format) | High | Medium | Renderer construction fails | Not addressed | No fallback resolution. No retry. |
| B3 | fontdue font load failure (missing TTF, corrupt font table, invalid glyph ID) | Medium | Medium | Text missing; renderer construction may fail | "Bundle known OFL font; test ASCII range first" | **No fallback font.** No graceful degradation (render without text). No error conversion to user-facing message. **fontdue can panic on malformed TTF tables** — not addressed. |
| B4 | tiny-skia rasterization error (invalid path, transform overflow, clip rect overflow) | Medium | Low | Shape not drawn; silent skip or panic | Not addressed | tiny-skia functions return `Result` in some cases; plan does not describe error handling. Panic path not analyzed. |
| B5 | Swallowed failures: existing `let _ =` patterns in terminal cleanup (`TerminalRenderer::Drop`, `RawGuard::Drop`) | Medium | High | Terminal left in raw mode on crash/signal | Not addressed | **Carried over from existing codebase.** `let _ = self.leave()` and `let _ = disable_raw_mode()` swallow errors during drop. |
| B6 | Unbounded CPU memory: sprite atlas growth, image buffers, font glyph cache | Medium | Medium | Memory growth; OOM on long sessions | MVP uses small resolution (320x320) | **No caps.** No max atlas size, no max sprite count, no CPU memory budget. Resolution cap is incidental (MVP scope), not architectural. |
| B7 | Partial failure: tile atlas loads but font loading fails (or vice versa) | Medium | Medium | Renderer construction may fail entirely | Not addressed | No per-asset error isolation. No graceful degradation. |
| B8 | Signal during softbuffer window init / buffer creation | High | Medium | `SHUTDOWN` flag set; blocking window creation continues; terminal left in raw mode | Not addressed | Same critical pre-existing debt as Plan A. `main.rs` enters raw mode before renderer construction; signal during init leaves terminal dirty. |
| B9 | Headless CI: offscreen path via `image::RgbaImage` | Low (strength) | Low | N/A | `DrawSurface` trait abstracts windowed/offscreen; headless uses `OffscreenRenderer` | **Strength but unaddressed P0:** softbuffer `Buffer` requires a `winit::Window`; the offscreen `image::RgbaImage` path is a separate code path not unified with softbuffer. No P0 item for headless softbuffer initialization. |
| B10 | Input: crossterm terminal input vs winit window events — keys missed or duplicated | Medium | High | Player doesn't move; double-movement; keys stuck | `input.rs` "untouched" per plan | **Unresolved.** softbuffer needs winit events for window; crossterm polls terminal. No reconciliation layer. Keys polled from terminal won't reach graphics window; window keys won't reach crossterm. |
| B11 | Thread safety: save/load on background thread while rendering | Low (deferred) | Low | Data race if added later | Save/load "Deferred" (Phase 2) | softbuffer `Buffer` is typically **not `Send`/`Sync`**. No cross-thread access strategy described. |
| B12 | **fontdue rendering panic** (malformed TTF, out-of-range glyph ID, invalid font metrics) | High | Medium | Renderer crashes mid-frame; text glyph rasterization panics | Not addressed in report | **Missing from report entirely.** fontdue's `Font::from_bytes`, `glyph_kerning`, `metrics` can panic or return unexpected values on corrupt font data. No `catch_unwind` boundary. |
| B13 | **Sprite atlas corruption** (atlas packing failure, UV coordinate overflow, texture bleeding between sprites, stale frame data) | High | Medium | Sprites render incorrectly; missing tiles; visual corruption | Not addressed in report | **Missing from report entirely.** No atlas bounds validation, no UV clamping, no dirty-region tracking, no atlas rebuild on corruption. |
| B14 | **Window resize mid-render** (softbuffer buffer dimensions change between draw and present, terminal resize between poll and draw) | High | Medium | Dimension mismatch; `present()` fails; partial/corrupt frame | Not addressed in report | **Missing from report entirely.** main.rs polls terminal size at line 102-107 but resize can race with draw. softbuffer buffer resize is not atomic with frame presentation. |
| B15 | **Concurrent access to shared softbuffer buffers** (render thread vs input thread vs save thread) | Medium | Low | Data race; corrupted frame; crash | Not addressed in report | **Missing from report entirely.** softbuffer `Buffer` is not `Send`/`Sync` by default. No mutex/arc strategy, no render-lock, no input-while-rendering serialization. |
| B16 | **Partial asset loading corruption** (truncated PNG, halfway-decoded sprite, font loaded but glyph table truncated) | Medium | Medium | Asset loads but renders garbage; silent visual corruption | Not addressed in report | **Missing from report entirely.** No per-asset validation, no checksum, no "fail fast on truncation," no placeholder fallback for partially-loaded assets. |
| B17 | **Partial-frame render** (draw() fails midway through writing rows to terminal/buffer) | High | Medium | Half-written frame visible; terminal/buffer in inconsistent state | Not addressed in report | **Missing from report entirely.** `renderer.draw()` writes row-by-row; if it errors at row 5 of 24, rows 0-4 are committed. No transactional/atomic frame presentation. |
| B18 | **Buffer present failure mid-frame** (softbuffer `present()` succeeds partially or fails after GPU/display submission) | Medium | Low | Frame torn; stale frame shown; `present()` returns `Err` after drawing complete | Not addressed in report | **Missing from report entirely.** No retry, no frame rollback, no user-facing error. |
| B19 | **Decode failure mid-session** (asset reload at runtime fails: font reload, sprite swap, config reload) | Medium | Low | Runtime asset load fails; renderer state inconsistent | Not addressed in report | **Missing from report entirely.** All asset loading is assumed to happen at construction. No hot-reload error path. |

**New failure modes not in the compiled report at all:** B12–B19 (8 of 18 total). The report's table (B1–B11) covers only 11 modes, all inherited from the Round 1 hunter audit.

---

## (c) Gaps in the Compiled Report's Failure Coverage

### 1. Missing P0 items (not in P0-1 through P0-6)

| Missing P0 candidate | Why it is P0 | Report's current treatment |
|---------------------|--------------|---------------------------|
| **Softbuffer window creation on headless CI** | `softbuffer::Buffer` requires a `winit::Window`; headless CI has no display. The offscreen `image::RgbaImage` path is a *separate* code path not unified with softbuffer. No P0 item addresses how headless CI initializes the softbuffer renderer. | Listed as B9 ("Strength") but **no P0 item**. Treated as already-solved when it is not. |
| **Font load failure handling** | fontdue can panic on malformed TTF; no fallback font; renderer construction can fail entirely. | B3 at Medium severity. Should be P0 — a missing/corrupt bundled font crashes the renderer at startup. |
| **Terminal resize during rendering** | main.rs polls terminal size at lines 102-107, but resize can race with `draw()` at line 138. Viewport is u16-based; resize mid-frame causes dimension mismatch. | Not listed as any P/P item. |
| **Input event loss between crossterm and winit** | crossterm polls terminal; winit polls window. No reconciliation. Keys delivered to wrong backend or lost between polling layers. | CP2/P1-5 (Medium). Should be P0 — input is the primary user interaction path. |

### 2. Error handling gaps (P1-3 insufficient)

The report proposes a `GraphicsError` enum (P1-3) but does not define:
- **Partial-frame renders:** `draw()` writes row-by-row; if it errors midway, the frame is partially committed. No transactional presentation, no rollback.
- **Buffer present failures mid-frame:** `present()` can fail after drawing is complete. No retry, no frame rollback.
- **Decode failures mid-session:** All asset loading assumed at construction. No hot-reload error path.
- **Error context:** No `which_renderer`, `which_operation`, `recoverable vs fatal` taxonomy. Raw `io::Error` carries no renderer context.
- **No `unwrap()` / `let _ =` mandate:** The report does not explicitly ban swallowed errors in production code paths (though Round 1 hunter audit section (e) pattern #1 does).

### 3. Input path failure gaps

| Risk | Detail |
|------|--------|
| **Keys delivered to wrong backend** | crossterm polls the terminal; winit polls the window. If both backends are active (dual-backend mode), a key pressed in the graphics window is seen by winit but not crossterm, and vice versa. |
| **Keys lost between polling layers** | `poll_input(0)` uses a 0 timeout. Only one event is read per call (`event::read()`). If multiple keys are pressed between polls, only the first is processed; the rest remain in the OS buffer and may be delivered to the wrong backend or lost. |
| **Unknown keys silently mapped to `Skip`** | `map_key` line 42 maps `_ => Some(StarstrataInput::Skip)`. There is no way to distinguish "no input" from "unmapped key pressed." Information loss. |
| **Release/repeat events dropped** | `map_key` returns `None` for `KeyEventKind::Release` and `Repeat` (lines 31-33). Key release events are lost; key repeat is not synthesized, so held keys do not repeat movement. |
| **No input deduplication** | If both crossterm and winit are polled, the same physical key could generate two `StarstrataInput` events. No deduplication layer. |

### 4. Signal timing gaps

| Risk | Detail |
|------|--------|
| **SIGINT during winit event polling** | `winit::event_loop::poll()` can block. `SHUTDOWN` flag is set but never checked during the blocking poll. Shutdown delayed until poll returns. |
| **SIGINT during softbuffer buffer creation** | `softbuffer::Buffer::new()` / `winit::Window::new()` are blocking. Flag set but not checked. Terminal left in raw mode; orphaned window. |
| **SIGINT during `present()`** | `present()` blocks on display submission. Flag set but not checked. Frame may be half-presented. |
| **No guaranteed cleanup path** | `RawGuard::Drop` (input.rs:82) swallows errors via `let _ =`. `TerminalRenderer::Drop` (terminal.rs:105) swallows errors via `let _ = self.leave()`. On signal, neither Drop runs (signal kills process before unwinding). Terminal left in raw mode / alternate screen. |
| **Windows signal behavior unverified** | `signal-hook` on Windows handles Ctrl-C differently from console close (Ctrl-Break, window close button). Not tested. G1 in the report acknowledges this but no P0 item addresses it. |

### 5. Other omissions

- **No `catch_unwind` boundary** around fontdue/tiny-skia calls. A panic in font rendering aborts the entire process with no cleanup.
- **No frame integrity validation** after `present()` — no way to detect a torn or partial frame.
- **No asset checksum / truncation detection** for partially-loaded assets.
- **No headless CI softbuffer unification** between `softbuffer::Buffer` (windowed) and `image::RgbaImage` (offscreen).

---

## (d) Specific Code Patterns Needed to Close Gaps

### 1. Coordinated signal handler with guaranteed cleanup (P0)

```rust
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::sync::LazyLock;
use signal_hook::consts::{SIGINT, SIGTERM};
use signal_hook::flag;

static SHUTDOWN: LazyLock<Arc<AtomicBool>> =
    LazyLock::new(|| Arc::new(AtomicBool::new(false)));

struct GraphicsContext {
    raw_guard: Option<RawGuard>,
    terminal_renderer: Option<TerminalRenderer>,
    window: Option<winit::window::Window>,
    softbuffer: Option<softbuffer::Buffer>,
}

impl Drop for GraphicsContext {
    fn drop(&mut self) {
        // Drop GPU/window resources first, then terminal
        // Log errors; never swallow silently
        if let Some(w) = self.window.take() {
            // winit Window drop closes the window
            drop(w);
        }
        if let Some(r) = self.terminal_renderer.take() {
            if let Err(e) = r.leave() {
                eprintln!("terminal restore error: {e}");
            }
        }
        if let Some(g) = self.raw_guard.take() {
            drop(g); // RawGuard::Drop disables raw mode (swallows — see pattern 2)
        }
    }
}

// Signal handler: set flag AND initiate cleanup via a channel or context drop
fn install_signal_handlers(ctx: Arc<GraphicsContext>) -> signal_hook::Result<()> {
    let flag = Arc::clone(&SHUTDOWN);
    flag::register(SIGINT, move || {
        flag.store(true, Ordering::SeqCst);
        // Initiate coordinated cleanup — drop ctx on signal path
    })?;
    flag::register(SIGTERM, Arc::clone(&flag))?;
    Ok(())
}
```

### 2. Never swallow errors in Drop / production code

```rust
// Replace:
//   let _ = self.leave();
//   let _ = crossterm::terminal::disable_raw_mode();

// With:
impl Drop for TerminalRenderer {
    fn drop(&mut self) {
        if self.entered_alternate {
            if let Err(e) = self.leave() {
                eprintln!("terminal cleanup error: {e}");
                // Consider logging to a file if stderr is unavailable
            }
        }
    }
}
```

### 3. `GraphicsError` enum with context and recoverable/fatal taxonomy

```rust
#[derive(Debug)]
pub enum GraphicsError {
    // Initialization
    SoftbufferWindowCreate { source: winit::error::OsError },
    SoftbufferBufferCreate { source: softbuffer::Error },
    FontLoad { path: std::path::PathBuf, source: fontdue::FontError },
    // Runtime
    PresentFailed { source: softbuffer::Error },
    PartialFrameRender { rows_written: usize, total_rows: usize },
    DecodeFailedMidSession { asset: String, source: std::io::Error },
    // Resource
    ResourceExhausted { resource: &'static str },
    // Signal
    SignalShutdown,
}

impl GraphicsError {
    pub fn is_fatal(&self) -> bool {
        matches!(self, GraphicsError::SignalShutdown | GraphicsError::ResourceExhausted { .. })
    }
    pub fn user_message(&self) -> &'static str { ... }
}
```

### 4. Atomic / transactional frame presentation

```rust
fn draw_frame_atomic(
    renderer: &mut TerminalRenderer,
    grid: &[Vec<char>],
    viewport: &Viewport,
) -> Result<(), GraphicsError> {
    // Build entire frame in memory first
    let frame = build_frame_buffer(grid, viewport)?;
    // Then commit atomically: single flush, single present
    renderer.stdout.write_all(&frame)?;
    renderer.stdout.flush().map_err(|e| GraphicsError::PresentFailed { ... })?;
}
```

For softbuffer:
```rust
fn present_atomic(buffer: &mut softbuffer::Buffer, pixels: &[u8]) -> Result<(), GraphicsError> {
    // Write pixels to buffer, then present
    buffer.write(pixels)?;
    buffer.present().map_err(|e| GraphicsError::PresentFailed { source: e })?;
}
```

### 5. Font loading with fallback and panic boundary

```rust
use std::panic;

fn load_font_with_fallback(bytes: &[u8]) -> Result<fontdue::Font, GraphicsError> {
    let result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
        fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
    }));
    match result {
        Ok(Ok(font)) => Ok(font),
        Ok(Err(e)) => Err(GraphicsError::FontLoad { path: ..., source: e }),
        Err(_panic) => Err(GraphicsError::FontLoad { path: ..., source: FontError::Panic }),
    }
}
```

### 6. Input reconciliation layer (crossterm + winit → `StarstrataInput`)

```rust
enum InputSource { Crossterm, Winit }

fn poll_unified_input(
    crossterm_timeout: Duration,
    winit_events: &mut winit::event::EventLoopProxy<StarstrataInput>,
) -> io::Result<Option<StarstrataInput>> {
    // Poll crossterm first (terminal input)
    if let Some(input) = poll_input(0)? {
        return Ok(Some(input));
    }
    // Poll winit events (window input)
    // Deduplicate against crossterm events if both active
    // Convert winit KeyEvent → StarstrataInput
    // Never map unknown → Skip; return a distinct Unmapped variant
}
```

Also change `map_key` to return `Result<Option<StarstrataInput>, InputError>` with an `Unmapped` variant instead of silently mapping to `Skip`.

### 7. Resource caps enforcement

```rust
const MAX_ATLAS_DIMENSION: u32 = 2048;
const MAX_SPRITE_COUNT: usize = 1024;
const MAX_GLYPH_CACHE_ENTRIES: usize = 4096;
const MAX_CPU_MEMORY_BYTES: usize = 256 * 1024 * 1024;

fn validate_atlas(dim: (u32, u32), sprite_count: usize) -> Result<(), GraphicsError> {
    if dim.0 > MAX_ATLAS_DIMENSION || dim.1 > MAX_ATLAS_DIMENSION {
        return Err(GraphicsError::ResourceExhausted { resource: "atlas_dimension" });
    }
    if sprite_count > MAX_SPRITE_COUNT {
        return Err(GraphicsError::ResourceExhausted { resource: "sprite_count" });
    }
    Ok(())
}
```

### 8. Asset validation / truncation detection

```rust
fn load_asset_validated(path: &Path, expected_size: Option<u64>) -> Result<Vec<u8>, GraphicsError> {
    let bytes = std::fs::read(path)?;
    if let Some(sz) = expected_size {
        if bytes.len() != sz {
            return Err(GraphicsError::DecodeFailedMidSession {
                asset: path.display().to_string(),
                source: io::Error::new(io::ErrorKind::InvalidData, "truncated asset"),
            });
        }
    }
    // Validate magic bytes / header before decoding
    Ok(bytes)
}
```

### 9. Headless CI softbuffer unification

```rust
enum DrawSurface {
    Windowed(softbuffer::Buffer),
    Offscreen(image::RgbaImage),
}

impl DrawSurface {
    fn present(&mut self) -> Result<(), GraphicsError> {
        match self {
            DrawSurface::Windowed(b) => b.present().map_err(...),
            DrawSurface::Offscreen(_) => Ok(()), // image buffer is in-memory
        }
    }
}
```

### 10. Window resize handling with render synchronization

```rust
// In main loop, before draw:
let (w, h) = crossterm::terminal::size()?;
if w != viewport.width() || h != viewport.height() {
    // Recreate softbuffer buffer with new dimensions atomically
    let new_buffer = softbuffer::Buffer::new(&window, w as usize, h as usize)?;
    // Swap buffer under lock; next draw uses new dimensions
}
```

---

## (e) Final Safety Rating for Plan B Implementation

### Rating: 4.5/10 pre-mitigation → ~6.5/10 post-mitigation

**Pre-mitigation (4.5/10):** Plan B has fundamental failure-path debt carried from the existing codebase:
- Signal handler only sets a flag; no terminal restore on signal (P0)
- `RawGuard::Drop` and `TerminalRenderer::Drop` swallow errors
- No `GraphicsError` enum; raw `io::Error` everywhere
- No input reconciliation between crossterm and winit
- No resource caps
- No partial-failure degradation
- 8 failure modes entirely absent from the compiled report (B12–B19)

**Post-mitigation (~6.5/10):** If all gaps in section (d) are addressed — coordinated signal cleanup, `GraphicsError` taxonomy, atomic frame presentation, input reconciliation, resource caps, font panic boundary, asset validation, headless softbuffer unification — Plan B becomes viable but not yet "safe." The residual risk comes from softbuffer's lack of `Send`/`Sync`, fontdue's panic surface, and the inherent complexity of coordinating terminal + window + signal cleanup.

**Plan B remains the safest of the three plans** (vs Plan A ~5/10 with GPU complexity, vs Plan C ~3/10 with no headless mode and frame-loop inversion), but **it is not safe to ship** without the mitigations above.

---

## Recommendation

Do not implement any softbuffer renderer code until the following are resolved as hard prerequisites:

1. **P0: Coordinated signal handler** — restores terminal + drops window/softbuffer resources on SIGINT/SIGTERM, with guaranteed cleanup (no swallowed errors in Drop).
2. **P0: GraphicsError enum** — with context, recoverable/fatal taxonomy, and user-facing messages; ban `unwrap()` and `let _ =` in production graphics code.
3. **P0: Input reconciliation layer** — crossterm + winit → `StarstrataInput` with deduplication, no silent `Skip` mapping, release/repeat handling.
4. **P1: Atomic frame presentation** — build frame in memory, commit atomically; no partial-frame renders.
5. **P1: Font panic boundary** — `catch_unwind` around fontdue calls; fallback font; render-without-text degradation.
6. **P1: Resource caps** — max atlas dimensions, max sprite count, max glyph cache, max CPU memory.
7. **P1: Asset validation** — checksum/truncation detection; placeholder fallback for partially-loaded assets.
8. **P2: Headless CI softbuffer unification** — unify `softbuffer::Buffer` (windowed) and `image::RgbaImage` (offscreen) under `DrawSurface`.

---

*No source files were modified during this audit. To post to GitHub issue #17: copy this document as a comment and apply label `[subagent: hunter, plan-b-final-review]`.*
