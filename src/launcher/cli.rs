//! Command-line argument parsing for the Starstrata launcher.
//!
//! Phase 1 accepts `--new-game` (default action), `--debug`, and `--benchmark`.
//! Phase 2 adds `--save <slot>`, `--load <path>`, and `--options <path>`.

use clap::Parser;

pub use crate::launcher::options::RendererChoice;

/// Starstrata launcher.
///
/// With no action flag given, `--new-game` is the default action: the launcher
/// resolves options and starts a fresh game.
///
/// `--save <slot>` writes a save and exits. `--load <path>` resumes a saved
/// game. `--options <path>` overrides the default options file.
#[derive(Debug, Parser)]
#[command(
    name = "starstrata",
    version,
    about = "Starstrata: a space simulation RPG",
    after_help = "Use --save <slot> to write a save, --load <path> to resume, or --options <path> to override the options file."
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

    /// Draw the graphics window on the CPU instead of the GPU.
    #[arg(long)]
    pub software_render: bool,

    /// Placeholder for the performance-test mode (accepted, no-op for now).
    #[arg(long)]
    pub benchmark: bool,

    /// Save the game to autosave slot `SLOT` and exit.
    #[arg(long)]
    pub save: Option<u32>,

    /// Load the game from `PATH` and resume.
    #[arg(long)]
    pub load: Option<String>,

    /// Override the default options file path.
    #[arg(long)]
    pub options: Option<String>,
}

impl Cli {
    /// Canonical action resolved from parsed arguments.
    ///
    /// `--save` takes priority, then `--load`, then `--benchmark`, then the
    /// default new-game action.
    pub fn action(&self) -> Action {
        if self.save.is_some() {
            Action::Save
        } else if self.load.is_some() {
            Action::Load
        } else if self.benchmark {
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
    /// Save the game to a slot and exit.
    Save,
    /// Load a game from a path and resume.
    Load,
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
    fn software_render_flag_parses() {
        assert!(!Cli::parse_from(["starstrata"]).software_render);
        assert!(Cli::parse_from(["starstrata", "--software-render"]).software_render);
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
    fn save_flag_parses() {
        let cli = Cli::parse_from(["starstrata", "--save", "0"]);
        assert_eq!(cli.save, Some(0));
        assert_eq!(cli.action(), Action::Save);
    }

    #[test]
    fn load_flag_parses() {
        let cli = Cli::parse_from(["starstrata", "--load", "save.ssave"]);
        assert_eq!(cli.load.as_deref(), Some("save.ssave"));
        assert_eq!(cli.action(), Action::Load);
    }

    #[test]
    fn options_flag_parses() {
        let cli = Cli::parse_from(["starstrata", "--options", "custom.toml"]);
        assert_eq!(cli.options.as_deref(), Some("custom.toml"));
    }

    #[test]
    fn save_takes_priority_over_benchmark() {
        let cli = Cli::parse_from(["starstrata", "--save", "1", "--benchmark"]);
        assert_eq!(cli.action(), Action::Save);
    }
}
