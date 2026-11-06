//! Command-line argument parsing for the Starstrata launcher.
//!
//! Phase 1 accepts only `--new-game` (default action), `--debug`, and
//! `--benchmark`. Save/load/options CLI flags land in Phase 2; clap rejects
//! unknown flags cleanly with a hint pointing there.

use clap::Parser;

pub use crate::launcher::options::RendererChoice;

/// Starstrata launcher (Phase 1).
///
/// With no action flag given, `--new-game` is the default action: the launcher
/// resolves options and would start a fresh game.
///
/// Save/load/options CLI flags (`--load <save_file>`, `--save <save_file>`,
/// `--options`) are planned for Phase 2 and are not accepted yet.
#[derive(Debug, Parser)]
#[command(
    name = "starstrata",
    version,
    about = "Starstrata: a space simulation RPG",
    after_help = "Flags such as --load, --save and --options arrive in Phase 2."
)]
pub struct Cli {
    /// Start a new game (default action).
    #[arg(long, default_value_t = true)]
    pub new_game: bool,

    /// Enable verbose debug output.
    #[arg(long)]
    pub debug: bool,

    /// Renderer to use: terminal, graphics, or auto (default: auto).
    #[arg(long, value_enum)]
    pub renderer: Option<RendererChoice>,

    /// Placeholder for the Phase 2+ performance-test mode (accepted, no-op for now).
    #[arg(long)]
    pub benchmark: bool,
}

impl Cli {
    /// Canonical action resolved from parsed arguments.
    ///
    /// Phase 1 only has the new-game path; benchmark prints a note and the
    /// launcher still exits cleanly.
    pub fn action(&self) -> Action {
        if self.benchmark {
            Action::Benchmark
        } else {
            Action::NewGame
        }
    }
}

/// Top-level launch action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Start a fresh game (default).
    NewGame,
    /// Performance-test mode placeholder.
    Benchmark,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_new_game() {
        let cli = Cli::parse_from(["starstrata"]);
        assert!(cli.new_game);
        assert!(!cli.debug);
        assert!(!cli.benchmark);
        assert_eq!(cli.action(), Action::NewGame);
        assert_eq!(cli.renderer, None);
    }

    #[test]
    fn debug_and_benchmark_flags_parse() {
        let cli = Cli::parse_from(["starstrata", "--debug", "--benchmark"]);
        assert!(cli.debug);
        assert!(cli.benchmark);
        assert_eq!(cli.action(), Action::Benchmark);
        assert_eq!(cli.renderer, None);
    }

    #[test]
    fn renderer_flag_parses() {
        let cli = Cli::parse_from(["starstrata", "--renderer", "terminal"]);
        assert_eq!(cli.renderer, Some(RendererChoice::Terminal));

        let cli = Cli::parse_from(["starstrata", "--renderer", "graphics"]);
        assert_eq!(cli.renderer, Some(RendererChoice::Graphics));

        let cli = Cli::parse_from(["starstrata", "--renderer", "auto"]);
        assert_eq!(cli.renderer, Some(RendererChoice::Auto));
    }

    #[test]
    fn unknown_flags_are_rejected() {
        let result = Cli::try_parse_from(["starstrata", "--load", "save.zip"]);
        assert!(result.is_err(), "Phase 2 flags must be rejected for now");
    }
}
