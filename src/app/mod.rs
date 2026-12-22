//! The binary's own code. `main.rs` only launches; this tree holds the
//! renderer choice, the terminal and graphics game loops, and window input.
//!
//! - `renderer`: pick and build the renderer (terminal or window).
//! - `terminal`: the terminal game loop; `terminal_inventory`: its
//!   keyboard inventory screen, drawn as text.
//! - `graphics/`: the window game loop, split by step (input, held keys,
//!   frame composition).
//! - `winit_input/`: window events and key handling.
//! - `window_size`: the window's opening size and place.

#[cfg(feature = "graphics")]
pub(crate) mod graphics;
pub(crate) mod renderer;
pub(crate) mod terminal;
pub(crate) mod terminal_inventory;
#[cfg(feature = "graphics")]
pub(crate) mod window_size;
#[cfg(feature = "graphics")]
pub(crate) mod winit_input;

use starstrata::assets::AssetRoot;
use std::io;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// Global shutdown flag, set by the signal handlers.
pub(crate) static SHUTDOWN: std::sync::LazyLock<Arc<AtomicBool>> =
    std::sync::LazyLock::new(|| Arc::new(AtomicBool::new(false)));

/// A new game: the definitions on disk ([`new_game_defs`]), and a system map
/// of its own. The map's seed is the one thing of a game that comes from the
/// clock; it goes into the simulation once, here.
pub(crate) fn new_game() -> io::Result<starstrata::game::GameEngine> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let seed = now.map_or(0, |t| t.as_nanos() as u64);
    Ok(starstrata::game::GameEngine::new_game(
        new_game_defs()?,
        seed,
    ))
}

/// The definitions a new game starts with: the files in `defs/` of the
/// asset folder ([`AssetRoot`]: `./assets`, `../assets` or
/// `STARSTRATA_ASSETS_DIR`), stored in the save from then on. No folder
/// falls back to the built-in copy; a file with a mistake stops the launch
/// with the reason, so an edit never silently does nothing.
fn new_game_defs() -> io::Result<starstrata::game::Defs> {
    let root = AssetRoot::from_env_or_default();
    let dir = root.root().join("defs");
    if root.is_embedded_only() || !dir.is_dir() {
        eprintln!(
            "Note: {} not found; using the built-in definitions",
            dir.display()
        );
        return Ok(starstrata::game::Defs::builtin().clone());
    }
    starstrata::game::Defs::load_dir(&dir)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("definitions: {e}")))
}
