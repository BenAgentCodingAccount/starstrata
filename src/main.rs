//! Full integration binary: CLI parsing, options, fixed-timestep game loop,
//! terminal rendering, and raw input handling.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use clap::Parser;
use signal_hook::consts::{SIGINT, SIGTERM};
use signal_hook::flag;
use starstrata::game::{GameEngine, MoveIntent};
use starstrata::launcher::{
    cli::{Cli, RendererChoice},
    options::Options,
};
use starstrata::render::terminal::TerminalRenderer;
use starstrata::render::{
    build_snapshot, poll_input, GraphicsContext, RenderBackend, StarstrataInput, Viewport,
};

/// Global shutdown flag set by signal handler.
static SHUTDOWN: std::sync::LazyLock<Arc<AtomicBool>> =
    std::sync::LazyLock::new(|| Arc::new(AtomicBool::new(false)));

/// Resolve the renderer choice: explicit CLI flag > options file > Auto.
///
/// Returns the resolved [`RendererChoice`] and an owned `RenderBackend`.
/// Construction happens before raw mode so renderer errors surface cleanly.
fn resolve_renderer(
    cli_renderer: Option<RendererChoice>,
    options_renderer: RendererChoice,
) -> io::Result<RenderBackend> {
    let choice = cli_renderer.unwrap_or(options_renderer);
    match choice {
        RendererChoice::Terminal => Ok(RenderBackend::Terminal(TerminalRenderer::new())),
        RendererChoice::Graphics => resolve_graphics_choice(),
        RendererChoice::Auto => resolve_auto_choice(),
    }
}

/// Explicit `--renderer graphics`: construct the graphics backend or error.
///
/// No concrete `GraphicsRenderer` implementation exists yet (P0-4), so this
/// always reports an error rather than falling back silently.
#[cfg(feature = "graphics")]
fn resolve_graphics_choice() -> io::Result<RenderBackend> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "graphics renderer not yet available; use --renderer terminal or --renderer auto",
    ))
}

#[cfg(not(feature = "graphics"))]
fn resolve_graphics_choice() -> io::Result<RenderBackend> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "graphics renderer not yet available; use --renderer terminal or --renderer auto",
    ))
}

/// `--renderer auto`: try graphics once per startup, fall back to terminal.
#[cfg(feature = "graphics")]
fn resolve_auto_choice() -> io::Result<RenderBackend> {
    // No concrete GraphicsRenderer implementation exists yet (P0-4);
    // fall back to terminal.
    Ok(RenderBackend::Terminal(TerminalRenderer::new()))
}

#[cfg(not(feature = "graphics"))]
fn resolve_auto_choice() -> io::Result<RenderBackend> {
    Ok(RenderBackend::Terminal(TerminalRenderer::new()))
}

fn main() -> io::Result<()> {
    // Install signal handlers for graceful shutdown BEFORE any resource acquisition.
    // Each handler's only job is to set SHUTDOWN (async-signal-safe). The main loop
    // observes SHUTDOWN and breaks, running RAII destructors (GraphicsContext) to
    // restore terminal state.
    flag::register(SIGINT, Arc::clone(&SHUTDOWN))?;
    flag::register(SIGTERM, Arc::clone(&SHUTDOWN))?;
    // NOTE (Windows): SIGTERM delivery is unreliable on Windows; no console Ctrl
    // handler is installed here. This is a documented residual accepted risk.
    // Window-close and the `q` key are alternate shutdown paths. Future mitigation:
    // SetConsoleCtrlHandler. See issue #2 / #3.

    // Parse CLI
    let cli =
        Cli::try_parse().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))?;

    // Load options
    let options =
        Options::load_default_file().map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    // Resolve renderer (explicit CLI > options > Auto) before raw mode.
    let backend = resolve_renderer(cli.renderer, options.renderer)?;

    // Handle benchmark mode
    if cli.benchmark {
        let renderer_name = match cli.renderer.unwrap_or(options.renderer) {
            RendererChoice::Terminal => "terminal",
            RendererChoice::Graphics => "graphics",
            RendererChoice::Auto => "auto",
        };
        println!("--benchmark is a placeholder; performance-test mode arrives in Phase 2.");
        println!("Resolved renderer: {renderer_name}");
        println!(
            "Resolved options: tick_rate={} resolution={:?} debug={}",
            options.tick_rate, options.resolution, options.debug
        );
        return Ok(());
    }

    // Default action: new game
    run_game_loop(options, cli.debug, backend)
}

fn run_game_loop(options: Options, debug: bool, mut backend: RenderBackend) -> io::Result<()> {
    // Enter raw terminal mode via GraphicsContext RAII guard.
    // Renderer is constructed above (before raw mode) and owned by this loop.
    let _graphics = GraphicsContext::new(Arc::clone(&SHUTDOWN))?;

    // Construct game engine with test room
    let mut engine = GameEngine::new_with_test_room();
    engine.set_debug(debug);

    // Create viewport from options.resolution (u16→u32 is lossless; viewport
    // then clamps to 1..=u16::MAX).
    let mut viewport = Viewport::new(options.resolution.0 as u32, options.resolution.1 as u32);

    // Fixed timestep parameters
    let tick_rate = options.tick_rate.max(1); // Prevent division by zero
    let tick_duration = Duration::from_secs_f64(1.0 / tick_rate as f64);
    let mut last_tick = Instant::now();

    // Main loop
    loop {
        // Check for shutdown signal
        if SHUTDOWN.load(Ordering::SeqCst) {
            break;
        }

        // Poll input (non-blocking, 0 timeout)
        if let Some(input) = poll_input(0)? {
            match input {
                StarstrataInput::Up => engine.enqueue_move(MoveIntent::up()),
                StarstrataInput::Down => engine.enqueue_move(MoveIntent::down()),
                StarstrataInput::Left => engine.enqueue_move(MoveIntent::left()),
                StarstrataInput::Right => engine.enqueue_move(MoveIntent::right()),
                StarstrataInput::Quit => break,
                StarstrataInput::Skip => {} // No-op, just consume a tick
            }
        }

        // Fixed timestep: only tick when enough time has elapsed
        let elapsed = last_tick.elapsed();
        if elapsed >= tick_duration {
            // Advance simulation
            engine.tick();

            last_tick = Instant::now();
        } else {
            // Sleep for the remainder of the tick duration in bounded increments,
            // checking SHUTDOWN between chunks so signal-to-exit latency is
            // bounded to ~50 ms instead of a full tick.
            let mut remaining = tick_duration - elapsed;
            while remaining > Duration::ZERO && !SHUTDOWN.load(Ordering::SeqCst) {
                let step = remaining.min(Duration::from_millis(50));
                thread::sleep(step);
                remaining = remaining.saturating_sub(step);
            }
        }

        // Check for terminal resize
        if let Ok((w, h)) = crossterm::terminal::size() {
            // crossterm::terminal::size() returns (u16, u16); convert to u32
            // at the boundary before comparing against the viewport's u32 size.
            let (w, h) = (w as u32, h as u32);
            if w != viewport.width() || h != viewport.height() {
                viewport.set_size(w, h);
                backend.resize(w as u16, h as u16);
            }
        }

        // Build render snapshot from engine (never stale),
        // then draw via the owned backend.
        let snapshot = build_snapshot(&engine);
        backend.draw(&snapshot)?;
    }

    // `GraphicsContext` restores raw mode / alternate screen on drop.
    Ok(())
}
