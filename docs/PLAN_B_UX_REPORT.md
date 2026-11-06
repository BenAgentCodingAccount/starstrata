# Plan B UX Report — CPU Softbuffer Renderer (Starstrata Issue #17)

**Subagent role:** Designer / UX researcher  
**Label for GitHub comment:** `[subagent: designer, plan-b-ux]`  
**Date:** Fri Nov 06 2026  
**Status:** Research & analysis only — NO source files modified.  
**Repository:** C:\devel\starstrata  
**GitHub remote:** https://github.com/BenAgentCodingAccount/starstrata.git (issue #17 target)

> **Note on posting:** No `gh` CLI, `GITHUB_TOKEN`, or stored git credentials are available in this environment. The full report is committed to `docs/PLAN_B_UX_REPORT.md` so it can be posted to issue #17 manually (or once credentials are configured) with label `[subagent: designer, plan-b-ux]`.

---

## Executive Summary

Plan B (softbuffer + fontdue + tiny-skia, pure CPU, no GPU) is the **safest graphics path** for Starstrata from a UX standpoint: headless-viable, no GPU/display dependency, graceful degradation to terminal is natural, and the 10 Hz fixed-tick model maps cleanly to CPU frame presentation. However, Plan B inherits three **critical UX defects** from Phase 1 that must be fixed before any graphics code lands:

1. **Signal handling debt** (PHASE1_ASSESSMENT P0 "Critical"): SIGINT/SIGTERM can leave the terminal in raw mode / alternate screen because `RawGuard`/`TerminalRenderer::Drop` swallow errors (`let _ =`) and blocking window init never checks the `SHUTDOWN` flag.
2. **Input conflict** (CP2): crossterm terminal input vs winit window events are unreconciled — keys can be missed or duplicated between backends.
3. **No user-facing error conversion**: backend failures (font load, present failure, buffer creation) have no `GraphicsError` type or user-facing message; failures are silent or hard crashes.

This report analyzes the UX implications across all 10 requested focus areas and gives concrete design recommendations.

---

## (a) Current Terminal UX Baseline

### What exists today

| Aspect | Implementation | File / Lines |
|--------|---------------|--------------|
| Terminal mode | crossterm raw mode + alternate screen buffer | `src/render/terminal.rs:61-83` (`enter()`/`leave()`) |
| Viewport | 80×24 default, resize-aware via `crossterm::terminal::size()` polling | `src/main.rs:102-107`, `src/render/viewport.rs:31-36` |
| Game grid | 10×10 tile map: `#` wall, `.` floor, `@` player | `src/main.rs:110-135` |
| Tick rate | Fixed 10 Hz, `thread::sleep` between ticks | `src/main.rs:64-99` |
| Input | `StarstrataInput` enum: WASD/arrows + Q/Esc quit + Space/. skip | `src/render/input.rs:9-60` |
| Signal handling | `signal_hook::flag::register(SIGINT/SIGTERM)` sets atomic `SHUTDOWN` flag | `src/main.rs:20-26` |
| Debug output | `--debug` flag → `println!` to stdout in `tick()` | `src/main.rs:37-44`, `cli.rs:29-31` |
| Renderer flush | Entire frame queued, single `stdout.flush()` per draw (no flicker) | `src/terminal.rs:143-157` |

### UX strengths

- **Immediate, zero-latency text** — ASCII renders instantly at 10 Hz, no window creation, no GPU init.
- **Screen-reader friendly** — native terminal text is accessible out of the box.
- **Resize-aware** — terminal resize is polled every loop iteration and the viewport/renderer are resized accordingly.
- **Clean full-screen TUI** — alternate screen hides the shell buffer; raw mode disables line buffering/echo.
- **Non-blocking input** — `poll_input(0)` never stalls the game loop.

### UX weaknesses / pain points

- **Signal-handling defect**: On SIGINT/SIGTERM, the `SHUTDOWN` flag is set but `RawGuard::Drop` and `TerminalRenderer::Drop` both swallow errors via `let _ =`. Result: terminal left in raw mode, alternate screen not restored, broken shell. This is ranked P0 "Critical" in `PHASE1_ASSESSMENT.md`.
- **Debug output invisibility**: `println!` debug goes to stdout, which in alternate-screen context may not appear where the user expects (or corrupts the display).
- **No mouse support** — keyboard only.
- **10 Hz tick feels sluggish** compared to 60 FPS graphics; input responsiveness is bound to the tick interval.
- **ASCII-only** — limited visual expressiveness (`@`, `#`, `.`).

---

## (b) Dual-Backend Mode-Switching Design Recommendation

### Problem

`src/launcher/cli.rs` (lines 82-85) **rejects unknown flags** via clap. There is currently no way to select terminal vs graphics mode. Adding graphics without a mode switch means every launch opens a window (breaking headless/CI and accessibility users who prefer terminal).

### Recommended design: config + CLI, both

**Option 1 — Options TOML (persistent preference)**

Add to `src/launcher/options.rs`:

```toml
renderer = "terminal"   # "terminal" | "graphics" | "auto"
```

- `"terminal"`: always use crossterm TUI (current behavior).
- `"graphics"`: always use softbuffer window; hard error if graphics init fails (user explicitly opted in).
- `"auto"`: try graphics first; on any failure (no display, driver issues, font load failure), fall back to terminal with a user-facing message.

**Option 2 — CLI flag (session override)**

Add `--renderer <terminal|graphics|auto>` to `Cli` (clap). CLI overrides TOML. Unknown flags are still rejected; this is a known, declared flag.

```rust
#[arg(long, default_value = "auto")]
pub renderer: String,
```

**Default**: `"auto"` preserves current terminal behavior by default on headless/CI (no display → terminal fallback), while giving opt-in graphics on desktop.

### Mode-switching UX

- No mid-game switching (would require tearing down window + raw mode simultaneously). Mode is decided at startup.
- On first run, `starstrata.toml` is written with defaults (`renderer = "auto"`). Silent, no user prompt — consistent with existing behavior.
- If user sets `renderer = "graphics"` on a headless machine, show a clear error: *"Graphics backend unavailable (no display). Falling back to terminal mode."* then continue in terminal — do not hard-crash unless explicitly forced.

---

## (c) Input Parity Strategy

### Problem (CP2 — cross-cutting finding)

Terminal uses crossterm event-based input (`poll_input` → `map_key`). Graphics needs winit `WindowEvent::KeyboardInput`. None of the plans reconcile how key events flow into `StarstrataInput` without keys being missed or duplicated.

### Recommended strategy

**Keep `StarstrataInput` as the single source of truth.** The enum is already engine-agnostic (input.rs:9-23) and `map_key` is pure (input.rs:29-44). Build a shared key→input mapping consumed by both backends:

| Key | `StarstrataInput` |
|-----|-------------------|
| W / Up | Up |
| S / Down | Down |
| A / Left | Left |
| D / Right | Right |
| Q / Esc | Quit |
| Space / . | Skip |

**Terminal path (unchanged):** crossterm `KeyEvent` → `map_key()` → `StarstrataInput`.

**Graphics path (new):** winit `WindowEvent::KeyboardInput` → extract `KeyCode` → same `map_key()` equivalent → `StarstrataInput`.

### Critical rules for parity

1. **Event-based, not state-based.** Do NOT use winit's key-state (is-pressed-this-frame) semantics. A key held down must not generate repeated intents per frame. One key-press event = one intent, consumed once per 10 Hz tick — matching crossterm's `KeyEventKind::Press` filter (input.rs:31-33).
2. **Only one input source active per backend.** Terminal polls crossterm; graphics polls winit. Never poll both simultaneously (avoids duplicate intents).
3. **Key repeat:** winit generates repeat events while a key is held. Map repeats to `None` (ignored), matching crossterm's `KeyEventKind::Repeat` filter (input.rs:238-243). The 10 Hz tick already provides pacing — if the user wants faster movement, increase tick rate, not key repeat.
4. **Modifier keys:** Ignored except Ctrl+C (handled by signal/SIGINT at terminal level; in graphics, Ctrl+C is not a standard window close — use Q/Esc or window close button for Quit).
5. **Window close:** winit `WindowEvent::CloseRequested` → `StarstrataInput::Quit`.

### Implementation hint

Extract `map_key` to accept a primitive key descriptor (e.g. a small `Key` enum) so both crossterm and winit can feed it without importing each other's types into `input.rs`.

---

## (d) Debug Overlay in Graphics Window

### Problem

The `--debug` flag currently prints to stdout via `println!` in `tick()` (main.rs:37-44). In a graphics window on Windows/macOS, stdout is hidden/captured by the GUI subsystem — debug output is invisible to the user.

### Recommended solution: in-window text overlay

Render debug text as part of the graphics frame using fontdue + tiny-skia:

- **Layer:** `Layer::UI` (topmost, per ASSET_PIPELINE_PLAN.md section d).
- **Content:** tick count, FPS, player position, debug flags, renderer mode (terminal/graphics).
- **Position:** top-left or bottom-left corner, monospace font, small size (12–16 px), semi-transparent background pill for readability.
- **Font:** bundled monospace OFL font (e.g. JetBrains Mono or DejaVu Sans Mono) — same font used for UI text.
- **Terminal backend:** keep `println!` debug to stdout (unchanged); optionally add a status line at the bottom of the alternate screen if desired.
- **Graphics backend:** debug text is drawn every frame when `debug == true`; no stdout dependency.

### Why this matters

On Windows GUI apps and macOS `.app` bundles, stdout is not attached to a visible console. Users launching via double-click would see no debug output at all. An in-window overlay makes debug usable in all launch contexts.

---

## (e) Graceful Degradation Strategy

### Failure modes and UX response

| Failure | Severity | UX response |
|---------|----------|-------------|
| No display / headless | High | Auto-fallback to terminal (if `renderer = "auto"`); user-facing message if `renderer = "graphics"` |
| softbuffer `Buffer::present()` fails | High | Log error, retry once, then fall back to terminal or hard error if graphics forced |
| softbuffer buffer creation fails (size 0, invalid format) | High | Fall back to terminal; user-facing message if forced |
| fontdue font load fails (missing/corrupt TTF) | Medium | Render without text; placeholder colored rects for tiles/entities; user-facing notice |
| tiny-skia rasterization error | Medium | Skip the failed shape; continue rendering other content |
| Partial asset failure (tiles load, font fails) | Medium | Per-asset isolation: render tiles, skip text; never crash the whole renderer |

### Recommended policy

- **`renderer = "auto"` (default):** Never hard-error on graphics failure. Fall back to terminal with a one-time, user-facing message (in-window on graphics attempt, or stderr/terminal message). The game remains playable.
- **`renderer = "graphics"` (explicit opt-in):** Hard error is acceptable, but must be a **user-facing message**, not a panic or `unwrap()`. Example: *"Graphics backend failed to initialize. Your system may lack a display or compatible driver. Try `starstrata --renderer terminal`."*
- **No `let _ =` / `ignore()` in production init paths** (adversarial audit CP4). Every backend init returns `Result<_, GraphicsError>` with user-facing conversion.

### GraphicsError enum (recommended)

Wrap softbuffer/fontdue/tiny-skia errors with user-facing messages:

```rust
pub enum GraphicsError {
    NoDisplay,
    WindowCreation { source: winit::error::EventLoopError },
    BufferCreation { source: softbuffer::Error },
    PresentFailed { source: softbuffer::Error },
    FontLoad { path: PathBuf, source: fontdue::Error },
    RasterizationFailed,
    // ...
}
```

Each variant maps to a plain-language `user_message()`.

---

## (f) Accessibility Considerations

### Terminal (baseline) — strengths

- Native screen-reader support (ASCII characters, system font, high contrast via terminal theme).
- Keyboard-only navigation by design.
- Respects user's terminal color scheme and font size.

### Graphics (Plan B) — gaps

- Custom pixel-rendered window is **invisible to screen readers** by default.
- No OS accessibility API integration (no AX/IA2/UIA).
- Color, font size, and contrast are fixed by the game, not the user.

### Mitigation recommendations

1. **Keep terminal as the default accessible backend** (`renderer = "auto"` or `"terminal"`). Graphics is opt-in; accessibility users stay in terminal.
2. **Keyboard-only graphics navigation** — all game actions via keyboard (WASD/arrows/Q/Esc), no mouse dependency. Matches terminal parity.
3. **High-contrast mode** — config flag `accessibility.high_contrast = true` swaps to a high-contrast palette (e.g. white on black, bright entity colors).
4. **Large text / UI scaling** — `graphics_scale` config option scales the entire render output; debug overlay text scales too.
5. **Color-blind safe palette** — avoid red/green-only distinctions; use patterns or symbols in addition to color.
6. **Status text line** — a persistent text line (e.g. bottom of window) announcing state changes ("Moved up", "Quit") provides some screen-reader-adjacent feedback, though true screen-reader API integration is out of scope for MVP.

> Accessibility is a strong argument for **not making graphics the default**. Terminal mode remains the first-class accessible experience.

---

## (g) Configuration Changes to Options TOML

Current `Options` (src/launcher/options.rs:12-23): `tick_rate`, `resolution`, `debug`.

### Recommended additions

```rust
pub struct Options {
    pub tick_rate: u32,            // existing (10 Hz default)
    pub resolution: (u16, u16),    // existing (80×24 terminal chars)
    pub debug: bool,               // existing
    // NEW:
    pub renderer: RendererMode,    // "terminal" | "graphics" | "auto"
    // graphics-specific (ignored in terminal mode):
    pub graphics_window_width: u32,
    pub graphics_window_height: u32,
    pub graphics_fullscreen: bool,
    pub graphics_scale: f32,       // UI scaling factor (1.0 = default)
    pub graphics_font_size: u16,   // debug overlay / UI text size
    pub accessibility_high_contrast: bool,
}

pub enum RendererMode { Terminal, Graphics, Auto }
```

### Default TOML (first-run `starstrata.toml`)

```toml
tick_rate = 10
resolution = [80, 24]
debug = false
renderer = "auto"
graphics_window_width = 640
graphics_window_height = 480
graphics_fullscreen = false
graphics_scale = 1.0
graphics_font_size = 16
accessibility_high_contrast = false
```

### Serialization

`RendererMode` needs `Serialize`/`Deserialize` with string mapping ("terminal"/"graphics"/"auto"). Use `serde` `#[serde(rename_all = "kebab-case")]` or a custom `from_str`/`Display` impl.

### CLI overrides

`--renderer <mode>` overrides TOML. `--debug` overrides `debug`. Resolution keeps applying to terminal char dimensions; graphics window size uses `graphics_window_*` fields.

---

## (h) First-Run Experience

### Terminal (current behavior)

1. `Options::load_default_file()` writes `starstrata.toml` defaults if missing (options.rs:53-55) — silent, instant.
2. `enable_raw()` enters raw mode; `TerminalRenderer::new()` prepares stdout.
3. First `draw()` calls `TerminalRenderer::enter()` → `EnterAlternateScreen` + raw mode (terminal.rs:64-71).
4. User sees full-screen ASCII game instantly. No window chrome, no loader, no flicker.

### Graphics (Plan B — new)

1. Window creation via winit + softbuffer buffer allocation.
2. **Potential flash/flicker:** winit window may open with default OS frame (white title bar, empty content) before the first `present()`. On first present, the game frame appears — a noticeable white-to-game transition on slower machines.
3. Font loading (fontdue) happens at init; if slow, window stays blank.

### Recommended first-run UX for graphics

- **Create window hidden** (`visible: false`), show on first successful `present()` or after a short timeout — avoids white flash.
- **Dark initial background** — clear the softbuffer to the game's background color before the first present, so the first visible frame is never stark white.
- **Fade-in** — optional: alpha-fade the first frame from black over ~150 ms for a polished feel (softbuffer supports per-pixel alpha).
- **Loading state** — if font/asset init takes >100 ms, render a simple "Loading…" text in the window using a minimal bitmap font (tiny-skia text) before game content is ready.
- **No splash window** — avoid a separate launcher window; transition directly from no-window to game window.

### Comparison

| | Terminal | Graphics |
|---|----------|----------|
| Time to first frame | ~instant | Window init + font load (~50–200 ms) |
| Visual flash | None | Possible white flash on first present |
| Full-screen | Alternate screen (instant) | OS window (title bar, borders) |
| First-run file write | `starstrata.toml` silent | Same + asset/font discovery |

---

## (i) Signal Handling Interaction

### Pre-existing debt (P0 "Critical")

`main.rs:25-26` installs SIGINT/SIGTERM handlers that only set the `SHUTDOWN` atomic flag. `RawGuard::Drop` and `TerminalRenderer::Drop` both swallow errors via `let _ =`. The adversarial audit (CP1, B5, B8) confirms:

- If a signal arrives **during graphics context creation** (blocking winit window creation or softbuffer buffer creation), the `SHUTDOWN` flag is set but the blocking call never checks it → window creation continues, terminal is left in raw mode / alternate screen, GPU/softbuffer context orphaned.
- On cleanup, errors are swallowed, so the user is left with a broken shell.

### Recommended fix (prerequisite — must land before graphics code)

1. **Do not enter raw terminal mode before graphics init.** Decide renderer mode first. If graphics, skip raw mode entirely. If terminal, enter raw mode as today.
2. **Coordinated `GraphicsContext` RAII guard** — owns window, softbuffer buffer, font, and (if terminal fallback) raw guard. `Drop` cleans up in order: window/buffer → terminal raw mode → logging any errors (no `let _ =`).
3. **Signal-aware blocking init** — wrap window/buffer creation so a signal during init aborts promptly (e.g. poll `SHUTDOWN` between winit event pump steps, or run init on a thread that can be cancelled).
4. **On signal:** set `SHUTDOWN`, break the loop, let `GraphicsContext::Drop` run → terminal restored, window closed, buffer dropped.
5. **Log cleanup errors** to stderr (visible even if stdout is hidden in GUI mode) rather than swallowing.

### Order of operations (recommended `main.rs` restructure)

```
parse CLI + load options
install signal handlers (SIGINT/SIGTERM)
decide renderer mode (auto → terminal if no display)
if graphics:
    create GraphicsContext (window + softbuffer + font) — signal-aware
    run game loop: winit events → input → tick → render → present
    on SHUTDOWN or Quit: drop GraphicsContext (window closes, terminal untouched)
else:
    RawGuard::enable_raw()  // terminal mode only
    TerminalRenderer::enter()
    run game loop: crossterm input → tick → draw
    on SHUTDOWN or Quit: RawGuard drops (restores terminal), TerminalRenderer leaves alternate screen
```

This keeps the two cleanup paths (terminal + graphics) fully separate and never interleaves them.

---

## Cross-Cutting UX Risks (from adversarial audit)

These apply to Plan B specifically and must be addressed for a polished UX:

| Risk | Impact | UX consequence |
|------|--------|----------------|
| Input conflict (CP2) | Medium-High | Keys missed or duplicated between crossterm and winit; player doesn't respond or double-moves |
| Swallowed errors (CP4, B5) | Medium-High | Terminal left in raw mode on crash/signal; silent font/present failures with no user message |
| No resource caps (CP3) | Medium | Memory growth over long sessions; no max window resolution or font cache limit |
| Partial failure (CP5) | Medium | One missing font crashes the whole renderer instead of rendering without text |

---

## Summary of Recommendations

1. **Fix signal handling first** (P0) — coordinated cleanup before any graphics context exists.
2. **Add `renderer = "auto"|"terminal"|"graphics"`** to Options TOML + `--renderer` CLI flag; auto falls back to terminal on headless/failure.
3. **Unify input** — `StarstrataInput` as single source of truth; winit events mapped through the same key logic as crossterm; event-based, no key-repeat.
4. **In-window debug overlay** — fontdue + tiny-skia text in `Layer::UI`; replace `println!` for graphics builds.
5. **Graceful degradation** — `auto` mode falls back to terminal with a user-facing message; never panic on graphics init failure.
6. **Accessibility** — terminal remains default/accessible backend; graphics opt-in with keyboard-only nav, high-contrast, and scaling options.
7. **First-run polish** — hidden window until first present, dark initial buffer, optional fade-in, "Loading…" state.
8. **No code changes made** — this report is design-only; save to `docs/PLAN_B_UX_REPORT.md` and post to GitHub issue #17 with label `[subagent: designer, plan-b-ux]` when credentials are available.
