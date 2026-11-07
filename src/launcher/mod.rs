//! Launcher: CLI parsing, option resolution, game-start handoff.

pub mod cli;
pub mod options;
pub mod save_system;

use clap::Parser;
use cli::{Action, Cli};
use options::Options;

/// Launcher entry point: parse args, load options, and (Phase 1) report the
/// resolved configuration instead of starting the game.
pub fn run() -> Result<(), String> {
    let cli = Cli::try_parse().map_err(|e| e.to_string())?;

    if cli.debug {
        // Simple verbose switch for Phase 1; a real `tracing` subscriber
        // arrives with the engine lanes.
        println!("[debug] verbose output enabled");
    }

    let options = Options::load_default_file().map_err(|e| format!("loading options: {e}"))?;
    let options = Options {
        debug: options.debug || cli.debug,
        ..options
    };

    match cli.action() {
        Action::Benchmark => {
            println!("--benchmark is a placeholder; performance-test mode arrives in Phase 2.");
            println!(
                "Resolved options: tick_rate={} resolution={:?} debug={}",
                options.tick_rate, options.resolution, options.debug
            );
            Ok(())
        }
        Action::NewGame => {
            println!("Starstrata: starting new game with resolved options:");
            println!("  tick_rate : {}", options.tick_rate);
            println!(
                "  resolution: {}x{}",
                options.resolution.0, options.resolution.1
            );
            println!("  debug     : {}", options.debug);

            // TODO(Phase 1, Lane B/C): call the fixed-order game loop here:
            // input -> movement -> physics -> entity -> world, driven by
            // `options.tick_rate`, rendered at `options.resolution`.
            // The launcher must stay free of render/input/windowing deps.
            // Options file path is currently fixed at
            // `Options::load_default_file()` (starstrata.toml in cwd); that
            // seam is where a `--options` override will plug in (Phase 2).
            println!("Game loop not yet wired (Phase 1 lanes pending); exiting cleanly.");

            Ok(())
        }
        Action::Save => {
            println!("--save is handled by the binary entry point (src/main.rs); exiting cleanly.");
            Ok(())
        }
        Action::Load => {
            println!("--load is handled by the binary entry point (src/main.rs); exiting cleanly.");
            Ok(())
        }
    }
}
