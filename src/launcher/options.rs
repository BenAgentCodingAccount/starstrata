//! Game options, persisted as TOML (`starstrata.toml`).

use std::fs;
use std::io;
use std::path::Path;

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::render::ui::ResourcePrefs;

/// Default options filename, searched in the current directory.
pub const OPTIONS_FILE_NAME: &str = "starstrata.toml";

// TODO(P1-1): wire STARSTRATA_ASSETS_DIR into launcher options seam.

/// Renderer selection: terminal, graphics (future), or auto-detect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum, Default)]
#[serde(rename_all = "lowercase")]
pub enum RendererChoice {
    Terminal,
    Graphics,
    #[default]
    Auto,
}

/// Resolved default renderer choice.
pub fn default_renderer() -> RendererChoice {
    RendererChoice::Auto
}

/// Resolved game options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Options {
    /// Simulation ticks per second (fixed-interval tick, no frame delta-time).
    #[serde(default = "default_tick_rate")]
    pub tick_rate: u32,
    /// Terminal resolution as (width, height) in characters.
    #[serde(default = "default_resolution")]
    pub resolution: (u16, u16),
    /// Verbose output / debug logging.
    #[serde(default)]
    pub debug: bool,
    /// Preferred renderer: Terminal, Graphics, or Auto.
    #[serde(default = "default_renderer")]
    pub renderer: RendererChoice,
    /// Tile size in pixels (human-editable config).
    #[serde(default = "default_tile_size_px")]
    pub tile_size_px: u32,
    /// Draw the graphics window on the CPU instead of the GPU. The GPU
    /// renderer is the default; the CPU one is also used when no GPU starts.
    #[serde(default)]
    pub software_render: bool,
    /// The zoom a game starts at, in percent of the art's own size: 100 draws
    /// it dot for dot (set in the escape menu's Settings).
    #[serde(default = "default_start_zoom")]
    pub start_zoom: u32,
    /// How large the menus are, in percent of the size Windows shows things
    /// at (set there too).
    #[serde(default = "default_menu_size")]
    pub menu_size: u32,
    /// Whether a serious alert drops the game to 1x (set in the alerts
    /// window).
    #[serde(default = "default_slow_on_alert")]
    pub slow_on_alert: bool,
    /// What the resource readout shows (set in its menu). A table: last.
    #[serde(default)]
    pub resources: ResourcePrefs,
}

fn default_slow_on_alert() -> bool {
    true
}

fn default_menu_size() -> u32 {
    100
}

fn default_start_zoom() -> u32 {
    100
}

fn default_tick_rate() -> u32 {
    10
}

fn default_resolution() -> (u16, u16) {
    (80, 24)
}

fn default_tile_size_px() -> u32 {
    3
}

impl Default for Options {
    fn default() -> Self {
        Self {
            tick_rate: default_tick_rate(),
            resolution: default_resolution(),
            debug: false,
            renderer: default_renderer(),
            tile_size_px: default_tile_size_px(),
            software_render: false,
            start_zoom: default_start_zoom(),
            menu_size: default_menu_size(),
            slow_on_alert: default_slow_on_alert(),
            resources: ResourcePrefs::default(),
        }
    }
}

/// Validate that `path` is safe to use as an options file path.
///
/// Rejects paths containing `..` traversal components, preventing path
/// traversal when `--options` accepts user-controlled input. Absolute paths
/// are allowed as long as they are free of `..` components.
fn validate_options_path(path: &Path) -> io::Result<()> {
    if path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("options path must not contain '..': {}", path.display()),
        ));
    }
    Ok(())
}

impl Options {
    /// Load options from `path`; on first run (file missing) write the
    /// defaults to `path` and return them.
    pub fn load_or_create(path: &Path) -> std::io::Result<Options> {
        validate_options_path(path)?;
        if path.exists() {
            let text = fs::read_to_string(path)?;
            let options = toml::from_str::<Options>(&text)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
            Ok(options)
        } else {
            let defaults = Options::default();
            defaults.save(path)?;
            Ok(defaults)
        }
    }

    /// Load options from `starstrata.toml` in the current directory,
    /// creating it with defaults on first run.
    pub fn load_default_file() -> std::io::Result<Options> {
        Self::load_or_create(Path::new(OPTIONS_FILE_NAME))
    }

    /// Load options from `path`. Unlike [`load_or_create`](Self::load_or_create),
    /// this does not create the file if missing; it returns an `io::Error`
    /// when the file does not exist.
    pub fn load_from(path: &Path) -> std::io::Result<Options> {
        validate_options_path(path)?;
        if !path.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("options file not found: {}", path.display()),
            ));
        }
        let text = fs::read_to_string(path)?;
        let options = toml::from_str::<Options>(&text)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        Ok(options)
    }

    /// Set the start zoom in the options file at `path`, keeping its other
    /// options as written there (not as overridden on the command line).
    /// A missing file is created with the defaults.
    pub fn save_view(path: &Path, start_zoom: u32, menu_size: u32) -> std::io::Result<()> {
        Self::change(path, |options| {
            (options.start_zoom, options.menu_size) = (start_zoom, menu_size)
        })
    }

    /// Set whether a serious alert slows the game, the same way.
    pub fn save_slow_on_alert(path: &Path, on: bool) -> std::io::Result<()> {
        Self::change(path, |options| options.slow_on_alert = on)
    }

    /// Set what the resource readout shows, the same way.
    pub fn save_resources(path: &Path, resources: &ResourcePrefs) -> std::io::Result<()> {
        Self::change(path, |options| options.resources = resources.clone())
    }

    /// Change the options file at `path`.
    fn change(path: &Path, change: impl FnOnce(&mut Options)) -> std::io::Result<()> {
        let mut options = Options::load_or_create(path)?;
        change(&mut options);
        options.save(path)
    }

    /// Serialize options to `path` as TOML.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        validate_options_path(path)?;
        let text = toml::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_plan() {
        let options = Options::default();
        assert_eq!(options.tick_rate, 10);
        assert_eq!(options.resolution, (80, 24));
        assert!(!options.debug);
        assert_eq!(options.renderer, RendererChoice::Auto);
        assert_eq!(options.tile_size_px, 3);
    }

    #[test]
    fn round_trip_save_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("starstrata.toml");

        let options = Options {
            tick_rate: 20,
            resolution: (120, 40),
            debug: true,
            renderer: RendererChoice::Terminal,
            tile_size_px: 64,
            software_render: true,
            start_zoom: 150,
            menu_size: 125,
            slow_on_alert: true,
            resources: ResourcePrefs::default(),
        };
        options.save(&path).unwrap();

        let loaded = Options::load_or_create(&path).unwrap();
        assert_eq!(loaded, options);
    }

    #[test]
    fn first_run_creates_default_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("starstrata.toml");

        let options = Options::load_or_create(&path).unwrap();
        assert_eq!(options, Options::default());
        assert_eq!(options.tile_size_px, default_tile_size_px());
        assert!(path.exists(), "first run must write the default file");

        // Second load reads back the written defaults.
        let reloaded = Options::load_or_create(&path).unwrap();
        assert_eq!(reloaded, Options::default());
    }

    #[test]
    fn test_tile_size_px_default_and_roundtrip() {
        // Default value applies both via Default impl and serde deserialization.
        assert_eq!(Options::default().tile_size_px, 3);
        assert_eq!(default_tile_size_px(), 3);

        // A custom value round-trips through TOML.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("starstrata.toml");
        let options = Options {
            tick_rate: 10,
            resolution: (80, 24),
            debug: false,
            renderer: RendererChoice::Auto,
            tile_size_px: 128,
            software_render: false,
            start_zoom: 100,
            menu_size: 100,
            slow_on_alert: true,
            resources: ResourcePrefs::default(),
        };
        options.save(&path).unwrap();
        let loaded = Options::load_or_create(&path).unwrap();
        assert_eq!(loaded.tile_size_px, 128);
    }

    #[test]
    fn save_view_keeps_the_files_other_options() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("starstrata.toml");
        std::fs::write(&path, "tick_rate = 30\n").unwrap();
        Options::save_view(&path, 150, 125).unwrap();
        let loaded = Options::load_from(&path).unwrap();
        assert_eq!((loaded.start_zoom, loaded.menu_size), (150, 125));
        assert_eq!(loaded.tick_rate, 30);
        // An old file without the setting gets the default.
        std::fs::write(&path, "tick_rate = 30\n").unwrap();
        assert_eq!(Options::load_from(&path).unwrap().start_zoom, 100);
    }

    #[test]
    fn save_resources_round_trips_and_keeps_the_rest() {
        use crate::game::view::ResourceGroup;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("starstrata.toml");
        std::fs::write(&path, "tick_rate = 30\n").unwrap();
        let mut resources = ResourcePrefs {
            count_owned: true,
            ..Default::default()
        };
        resources.toggle_category(ResourceGroup::Medical);
        resources.cycle_item(4);
        Options::save_resources(&path, &resources).unwrap();
        Options::save_view(&path, 150, 125).unwrap();
        let loaded = Options::load_from(&path).unwrap();
        assert_eq!(loaded.resources, resources);
        assert_eq!((loaded.tick_rate, loaded.start_zoom), (30, 150));
    }

    #[test]
    fn resources_from_before_the_broad_groups_still_load() {
        use crate::game::view::ResourceGroup;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("starstrata.toml");
        let old = "[resources]\nhidden_categories = [\"All\", \"Food\"]\n";
        std::fs::write(&path, old).unwrap();
        let prefs = Options::load_from(&path).unwrap().resources;
        let hidden = [ResourceGroup::Food, ResourceGroup::Other];
        assert_eq!(prefs.hidden_categories, hidden.into());
        assert!(prefs.lists(ResourceGroup::Materials), "the default");
    }

    #[test]
    fn default_renderer_returns_auto() {
        assert_eq!(default_renderer(), RendererChoice::Auto);
    }
}
