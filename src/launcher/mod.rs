//! Launcher: CLI parsing, option resolution, game-start handoff.
//!
//! The launcher stays free of render/input/windowing dependencies. It parses
//! CLI args, loads options, and returns a [`LauncherAction`] telling `main()`
//! what to do (save, load, benchmark, or new game). `main()` owns the game
//! loop and renderer.

pub mod cli;
pub mod named_saves;
pub mod options;
pub mod save_system;

use std::path::{Path, PathBuf};

use clap::Parser;
use cli::{Action, Cli, RendererChoice};
use options::Options;

/// Canonical launcher action resolved from CLI args + options.
///
/// `main()` owns the game loop and renderer; this enum only describes what
/// the launcher resolved so `main()` can proceed accordingly.
pub enum LauncherAction {
    /// Save the game to autosave slot `SLOT` and exit.
    Save(u32),
    /// Load the game from `PATH`, then proceed to the game loop.
    Load(PathBuf, Launch),
    /// Performance-test mode placeholder; exit after printing.
    Benchmark,
    /// Start a new game.
    NewGame(Launch),
}

/// How a game runs: its options, the file they came from (where settings
/// changed in game are written) and the renderer.
pub struct Launch {
    pub options: Options,
    pub options_path: PathBuf,
    pub renderer: RendererChoice,
}

/// Launcher entry point: parse args, load options, resolve the launch action.
///
/// Does NOT start the game loop or touch render/input/windowing deps.
pub fn run() -> Result<LauncherAction, String> {
    let cli = Cli::try_parse().map_err(|e| e.to_string())?;

    if cli.debug {
        // Simple verbose switch for Phase 1; a real `tracing` subscriber
        // arrives with the engine lanes.
        println!("[debug] verbose output enabled");
    }

    let (options, options_path) = if let Some(path) = &cli.options {
        let options =
            Options::load_from(Path::new(path)).map_err(|e| format!("loading options: {e}"))?;
        (options, PathBuf::from(path))
    } else {
        let options = Options::load_default_file().map_err(|e| format!("loading options: {e}"))?;
        (options, PathBuf::from(options::OPTIONS_FILE_NAME))
    };
    let options = Options {
        debug: options.debug || cli.debug,
        software_render: options.software_render || cli.software_render,
        ..options
    };

    match cli.action() {
        Action::Benchmark => {
            println!("--benchmark is a placeholder; performance-test mode arrives in Phase 2.");
            println!(
                "Resolved options: tick_rate={} resolution={:?} debug={}",
                options.tick_rate, options.resolution, options.debug
            );
            Ok(LauncherAction::Benchmark)
        }
        Action::NewGame => {
            println!("Starstrata: starting new game with resolved options:");
            println!("  tick_rate : {}", options.tick_rate);
            println!(
                "  resolution: {}x{}",
                options.resolution.0, options.resolution.1
            );
            println!("  debug     : {}", options.debug);
            let renderer = cli.renderer.unwrap_or(options.renderer);
            Ok(LauncherAction::NewGame(Launch {
                options,
                options_path,
                renderer,
            }))
        }
        Action::Save => Ok(LauncherAction::Save(
            cli.save.expect("--save requires a slot"),
        )),
        Action::Load => Ok(LauncherAction::Load(
            cli.load.expect("--load requires a path").into(),
            Launch {
                options,
                options_path,
                renderer: cli.renderer.unwrap_or(options.renderer),
            },
        )),
    }
}
