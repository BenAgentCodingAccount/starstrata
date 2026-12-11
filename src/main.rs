//! The game binary: parse the launch, build the engine and renderer, and
//! hand off to a game loop. The loops and window input live in `app/`.

mod app;

use std::io;
use std::path::Path;
use std::sync::Arc;

use signal_hook::consts::{SIGINT, SIGTERM};
use signal_hook::flag;

use app::renderer::{resolve_renderer, ResolvedRenderer};
use app::SHUTDOWN;
use starstrata::game::GameEngine;
use starstrata::launcher;
use starstrata::launcher::{
    save_system::{autosave_path, load_game, save_game},
    LauncherAction,
};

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

    // Resolve launch action via the launcher (CLI parse + options + save/load
    // decision). The launcher stays free of render/input/windowing deps.
    let action = launcher::run().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;

    // --save: create engine, save immediately, exit. No renderer needed.
    if let LauncherAction::Save(slot) = action {
        let engine = GameEngine::new_with_test_room();
        let path = autosave_path(slot);
        save_game(&engine, &path)?;
        println!("Saved game to {}", path.display());
        return Ok(());
    }

    // Benchmark: launcher::run() already printed the placeholder; exit.
    if matches!(action, LauncherAction::Benchmark) {
        return Ok(());
    }

    // Build engine: load from --load path, or start a new game.
    let (mut engine, options, renderer) = match action {
        LauncherAction::Load(path, options, renderer) => {
            let engine = load_game(Path::new(&path))?;
            (engine, options, renderer)
        }
        LauncherAction::NewGame(options, renderer) => {
            let defs = app::new_game_defs()?;
            (
                GameEngine::new_demo_scene_with_defs(defs),
                options,
                renderer,
            )
        }
        _ => unreachable!("Save/Benchmark handled above"),
    };
    engine.set_debug(options.debug);

    // Resolve renderer (explicit CLI > options > Auto) before raw mode.
    let resolved = resolve_renderer(Some(renderer), renderer, &options)?;

    // Default action: run game loop with the (new or loaded) engine.
    match resolved {
        ResolvedRenderer::Terminal { backend } => {
            app::terminal::run_terminal_loop(options, options.debug, backend, engine)
        }
        #[cfg(feature = "graphics")]
        ResolvedRenderer::Graphics {
            backend,
            event_loop,
            handler,
            window,
        } => app::graphics::run_graphics_loop(
            options,
            options.debug,
            backend,
            *event_loop,
            handler,
            window,
            engine,
        ),
    }
}
