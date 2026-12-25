//! Save/load system for Starstrata (Issue #5).
//!
//! Serializes a [`GameEngine`] to RON, compresses with zstd, and writes to a
//! `.ssave` file under `saves/`. Supports autosave, quicksave, and manual save
//! slots; the escape menu's saves are named (`named_saves.rs`). Lives in the launcher layer and depends only on pure simulation
//! types plus `zstd`/`ron`/`serde` — no rendering dependencies.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::game::engine::GameEngine;
use crate::game::state::SimState;
use ron::de::from_str;
use ron::ser::to_string;
use serde::{Deserialize, Serialize};

/// Current save file format version, the only one read.
pub const SAVE_VERSION: u32 = 106;

/// Directory (relative to CWD) holding all save files.
pub(super) const SAVES_DIR: &str = "saves";

/// Serializable snapshot of a [`GameEngine`] using the canonical SimState.
///
/// Version 2 uses the complete SimState which includes all entities, tile states,
/// input buffer, and tick count.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveData {
    /// Save format version.
    pub version: u32,
    /// Complete canonical simulation state.
    pub state: SimState,
}

impl SaveData {
    /// Save format version constant.
    pub const VERSION: u32 = SAVE_VERSION;
}

/// Path for autosave slot `slot` (slots 0, 1, 2).
pub fn autosave_path(slot: u32) -> PathBuf {
    PathBuf::from(SAVES_DIR).join(format!("autosave_{slot}.ssave"))
}

/// Path for the quicksave file.
pub fn quicksave_path() -> PathBuf {
    PathBuf::from(SAVES_DIR).join("quicksave.ssave")
}

/// Path for manual save slot `slot`.
pub fn manual_save_path(slot: u32) -> PathBuf {
    PathBuf::from(SAVES_DIR).join(format!("manual_{slot}.ssave"))
}

/// Ensure the directory `path` goes in exists, creating it if missing.
fn ensure_parent_dir(path: &Path) -> io::Result<()> {
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => fs::create_dir_all(dir),
        _ => Ok(()),
    }
}

/// Validate that `path` is safe to use as a save file path.
///
/// Rejects paths containing `..` traversal components, preventing path
/// traversal when `--save`/`--load` accepts user-controlled input. All save
/// file paths produced by [`autosave_path`], [`quicksave_path`], and
/// [`manual_save_path`] are relative and do not contain `..`, so they pass
/// this validation. Absolute paths are allowed as long as they are free of
/// `..` components.
fn validate_save_path(path: &Path) -> io::Result<()> {
    if path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("save path must not contain '..': {}", path.display()),
        ));
    }
    Ok(())
}

/// Serialize `engine` to RON via `SimState`, compress with zstd, and write to `path`.
pub fn save_game(engine: &GameEngine, path: &Path) -> io::Result<()> {
    validate_save_path(path)?;
    ensure_parent_dir(path)?;

    let sim_state = engine.sim_state();
    let save_data = SaveData {
        version: SaveData::VERSION,
        state: sim_state,
    };

    let ron_text = to_string(&save_data)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("ron serialize: {e}")))?;

    let compressed = zstd::bulk::compress(ron_text.as_bytes(), 0)
        .map_err(|e| io::Error::other(format!("zstd compress: {e}")))?;

    fs::write(path, compressed)
}

/// The largest save text `load_game` will decompress: far above any real
/// save, low enough that a corrupt or hostile file cannot exhaust memory.
const MAX_SAVE_TEXT_BYTES: u64 = 1 << 30;

/// The size of the save text inside `compressed`, from its zstd frame
/// header (`save_game` always records it). Errors when the header has no
/// size or claims more than [`MAX_SAVE_TEXT_BYTES`].
fn decompressed_size(compressed: &[u8]) -> io::Result<usize> {
    let invalid = |why: String| io::Error::new(io::ErrorKind::InvalidData, why);
    let size = zstd::zstd_safe::get_frame_content_size(compressed)
        .map_err(|e| invalid(format!("zstd frame header: {e:?}")))?
        .ok_or_else(|| invalid("zstd frame header has no content size".to_string()))?;
    if size > MAX_SAVE_TEXT_BYTES {
        return Err(invalid(format!(
            "save text of {size} bytes is over the {MAX_SAVE_TEXT_BYTES}-byte limit"
        )));
    }
    usize::try_from(size).map_err(|_| invalid(format!("save text of {size} bytes does not fit")))
}

/// Read `path`, decompress with zstd, deserialize RON, and reconstruct a
/// [`GameEngine`] via `from_sim_state`.
pub fn load_game(path: &Path) -> io::Result<GameEngine> {
    validate_save_path(path)?;
    let compressed = fs::read(path)
        .map_err(|e| io::Error::new(io::ErrorKind::NotFound, format!("read save file: {e}")))?;

    let capacity = decompressed_size(&compressed)?;
    let ron_text = zstd::bulk::decompress(&compressed, capacity)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("zstd decompress: {e}")))?;

    let ron_text = String::from_utf8(ron_text).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("save is not utf-8: {e}"),
        )
    })?;

    // Before the rest: an older format would only say which field it lacks.
    let version = version_of(&ron_text);
    if version != Some(SaveData::VERSION) {
        let version = version.map_or("unknown".to_string(), |v| v.to_string());
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "it was made by another version of the game (save format {version}, \
                 this one reads {})",
                SaveData::VERSION
            ),
        ));
    }
    let save_data: SaveData = from_str(&ron_text)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("ron deserialize: {e}")))?;
    GameEngine::from_sim_state(&save_data.state)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// The format version a save's text starts with ([`SaveData::version`], its
/// first field).
fn version_of(text: &str) -> Option<u32> {
    let digits = text.strip_prefix("(version:")?;
    digits.split(',').next()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::MoveIntent;
    use tempfile::tempdir;

    #[test]
    fn a_file_without_a_zstd_size_is_refused() {
        let err = decompressed_size(b"not a zstd frame").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        // A real frame records its size.
        let frame = zstd::bulk::compress(&[7u8; 5000], 0).unwrap();
        assert_eq!(decompressed_size(&frame).unwrap(), 5000);
    }

    #[test]
    fn test_save_data_version() {
        assert_eq!(SaveData::VERSION, 106);
    }

    #[test]
    fn a_save_of_another_format_is_refused_and_says_so() {
        let state = GameEngine::new_with_test_room().sim_state();
        let version = SaveData::VERSION;
        let text = to_string(&SaveData { version, state }).unwrap();
        let dir = tempdir().unwrap();
        let path = dir.path().join("other.ssave");
        for other in [version - 1, version + 1] {
            let old = text.replacen(
                &format!("version:{version}"),
                &format!("version:{other}"),
                1,
            );
            // Older ones lack fields besides.
            let old = old.replacen("mining_on:", "was_mining_on:", 1);
            fs::write(&path, zstd::bulk::compress(old.as_bytes(), 0).unwrap()).unwrap();
            let error = load_game(&path).err().expect("refused").to_string();
            assert!(error.contains(&format!("save format {other}")), "{error}");
        }
    }

    #[test]
    fn test_autosave_path_rotation() {
        let p0 = autosave_path(0);
        let p1 = autosave_path(1);
        let p2 = autosave_path(2);
        assert_ne!(p0, p1);
        assert_ne!(p1, p2);
        assert_ne!(p0, p2);
        assert_eq!(p0.file_name().unwrap(), "autosave_0.ssave");
        assert_eq!(p1.file_name().unwrap(), "autosave_1.ssave");
        assert_eq!(p2.file_name().unwrap(), "autosave_2.ssave");
    }

    #[test]
    fn test_save_load_round_trip() {
        let mut engine = GameEngine::new_with_test_room();
        engine.enqueue_move(MoveIntent::right());
        engine.tick();

        let dir = tempdir().unwrap();
        let path = dir.path().join("test.ssave");

        save_game(&engine, &path).expect("save should succeed");

        let loaded = load_game(&path).expect("load should succeed");
        assert_eq!(loaded.tick_count(), engine.tick_count());
        assert_eq!(loaded.player_position(), engine.player_position());
    }
}
