//! The binary's own code. `main.rs` only launches; this tree holds the
//! renderer choice, the terminal and graphics game loops, and window input.
//!
//! - `renderer`: pick and build the renderer (terminal or window).
//! - `terminal`: the terminal game loop.
//! - `graphics/`: the window game loop, split by step (input, held keys,
//!   frame composition).
//! - `winit_input/`: window events and key handling.
//! - `window_size`: the window's opening size and place.

#[cfg(feature = "graphics")]
pub(crate) mod graphics;
pub(crate) mod renderer;
pub(crate) mod terminal;
#[cfg(feature = "graphics")]
pub(crate) mod window_size;
#[cfg(feature = "graphics")]
pub(crate) mod winit_input;

use std::io;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// Global shutdown flag, set by the signal handlers.
pub(crate) static SHUTDOWN: std::sync::LazyLock<Arc<AtomicBool>> =
    std::sync::LazyLock::new(|| Arc::new(AtomicBool::new(false)));

/// The definitions a new game starts with: the files in `assets/defs/`
/// (stored in the save from then on). A missing folder falls back to the
/// built-in copy; a file with a mistake stops the launch with the reason, so
/// an edit never silently does nothing.
pub(crate) fn new_game_defs() -> io::Result<starstrata::game::Defs> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/defs");
    if !dir.is_dir() {
        eprintln!(
            "Note: {} not found; using the built-in definitions",
            dir.display()
        );
        return Ok(starstrata::game::Defs::builtin().clone());
    }
    starstrata::game::Defs::load_dir(&dir)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("definitions: {e}")))
}
