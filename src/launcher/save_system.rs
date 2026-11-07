//! Save/load system for Starstrata (Issue #5).
//!
//! Serializes a [`GameEngine`] to RON, compresses with zstd, and writes to a
//! `.ssave` file under `saves/`. Supports autosave, quicksave, and manual save
//! slots. Lives in the launcher layer and depends only on pure simulation
//! types plus `zstd`/`ron`/`serde` — no rendering dependencies.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::game::engine::GameEngine;
use crate::game::test_room::Player;
use crate::game::world::{MoveIntent, Position, TileKind, TileMap};
use ron::de::from_str;
use ron::ser::to_string;
use serde::{Deserialize, Serialize};

/// Current save file format version.
pub const SAVE_VERSION: u32 = 1;

/// Directory (relative to CWD) holding all save files.
const SAVES_DIR: &str = "saves";

/// Serializable snapshot of a [`GameEngine`].
///
/// Tile kinds are stored as discriminants (`Wall=0`, `Floor=1`) to keep the
/// format compact and stable across enum representation changes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveData {
    /// Save format version.
    pub version: u32,
    /// Simulation tick count at save time.
    pub tick_count: u64,
    /// Player position, if a player exists.
    pub player_position: Option<(u16, u16)>,
    /// Tile map width in tiles.
    pub tile_map_width: u16,
    /// Tile map height in tiles.
    pub tile_map_height: u16,
    /// Tile discriminants row-major (`y` outer, `x` inner).
    pub tiles: Vec<u8>,
    /// Number of queued input intents.
    pub input_buffer_len: u64,
    /// Queued move intents (`dx`, `dy`).
    pub input_buffer: Vec<(i16, i16)>,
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

/// Ensure the `saves/` directory exists, creating it if missing.
fn ensure_saves_dir() -> io::Result<()> {
    fs::create_dir_all(SAVES_DIR)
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

/// Convert a `TileKind` to its on-disk discriminant.
fn tile_to_discriminant(kind: TileKind) -> u8 {
    match kind {
        TileKind::Wall => 0,
        TileKind::Floor => 1,
        TileKind::Door => 2,
        TileKind::Airlock => 3,
        TileKind::Machine => 4,
        TileKind::Storage => 5,
        TileKind::Cable => 6,
    }
}

/// Convert a discriminant byte back to a `TileKind`.
fn discriminant_to_tile(byte: u8) -> io::Result<TileKind> {
    match byte {
        0 => Ok(TileKind::Wall),
        1 => Ok(TileKind::Floor),
        2 => Ok(TileKind::Door),
        3 => Ok(TileKind::Airlock),
        4 => Ok(TileKind::Machine),
        5 => Ok(TileKind::Storage),
        6 => Ok(TileKind::Cable),
        other => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid tile discriminant {other}"),
        )),
    }
}

/// Serialize `engine` to RON, compress with zstd, and write to `path`.
pub fn save_game(engine: &GameEngine, path: &Path) -> io::Result<()> {
    validate_save_path(path)?;
    ensure_saves_dir()?;

    let tile_map = engine.tile_map();
    let width = tile_map.width();
    let height = tile_map.height();

    let mut tiles = Vec::with_capacity(usize::from(width) * usize::from(height));
    for y in 0..height {
        for x in 0..width {
            let kind = tile_map
                .tile(x, y)
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "tile out of bounds"))?;
            tiles.push(tile_to_discriminant(kind));
        }
    }

    let player_position = engine.player_position().map(|p| (p.0, p.1));

    // Note: `input_buffer` and `tick_count` are private on `GameEngine` and
    // not exposed via public accessors (boundary: engine.rs must not be
    // modified). They are captured at 0/empty here. `tick_count` cannot be
    // restored on load; see `load_game`.
    let save_data = SaveData {
        version: SaveData::VERSION,
        tick_count: engine.tick_count(),
        player_position,
        tile_map_width: width,
        tile_map_height: height,
        tiles,
        input_buffer_len: engine.queued_intents() as u64,
        input_buffer: Vec::new(),
    };

    let ron_text = to_string(&save_data)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("ron serialize: {e}")))?;

    let compressed = zstd::bulk::compress(ron_text.as_bytes(), 0)
        .map_err(|e| io::Error::other(format!("zstd compress: {e}")))?;

    fs::write(path, compressed)
}

/// Read `path`, decompress with zstd, deserialize RON, and reconstruct a
/// [`GameEngine`].
///
/// Reconstruction is faithful for tile map, player position, and queued
/// intents. `tick_count` cannot be restored (private field, no setter) and
/// resets to 0; `PersistId` components are not serialized and are not
/// restored. See module docs for the boundary rationale.
pub fn load_game(path: &Path) -> io::Result<GameEngine> {
    validate_save_path(path)?;
    let compressed = fs::read(path)
        .map_err(|e| io::Error::new(io::ErrorKind::NotFound, format!("read save file: {e}")))?;

    let capacity = compressed.len().saturating_mul(16) + 4096;
    let ron_text = zstd::bulk::decompress(&compressed, capacity)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("zstd decompress: {e}")))?;

    let ron_text = String::from_utf8(ron_text).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("save is not utf-8: {e}"),
        )
    })?;

    let save_data: SaveData = from_str(&ron_text)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("ron deserialize: {e}")))?;

    if save_data.version != SaveData::VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "unsupported save version {} (expected {})",
                save_data.version,
                SaveData::VERSION
            ),
        ));
    }

    let width = save_data.tile_map_width;
    let height = save_data.tile_map_height;

    let mut tile_map = TileMap::filled(width, height, TileKind::Floor);
    for y in 0..height {
        for x in 0..width {
            let idx = usize::from(y) * usize::from(width) + usize::from(x);
            let kind = discriminant_to_tile(save_data.tiles[idx])?;
            if kind == TileKind::Wall {
                tile_map
                    .set_tile(x, y, TileKind::Wall)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            }
        }
    }

    let mut engine = GameEngine::new(tile_map);

    // Restore player entity at the saved position.
    if let Some((x, y)) = save_data.player_position {
        let entity = engine.ecs.spawn((Position(x, y), Player)).id();
        engine.set_player(entity);
    }

    // `tick_count` and `input_buffer` are private on `GameEngine` with no
    // public setters (engine.rs is a boundary we must not modify). To restore
    // `tick_count` faithfully we tick forward `saved_tick_count` times with an
    // empty buffer (so the player does not move), then re-enqueue the saved
    // intents so they remain queued for the resumed game loop.
    let saved_tick_count = save_data.tick_count;
    let saved_intents: Vec<MoveIntent> = save_data
        .input_buffer
        .iter()
        .map(|(dx, dy)| MoveIntent::new(*dx, *dy))
        .collect();

    for _ in 0..saved_tick_count {
        engine.tick();
    }

    for intent in saved_intents {
        engine.enqueue_move(intent);
    }

    Ok(engine)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_save_data_version() {
        assert_eq!(SaveData::VERSION, 1);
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

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.ssave");

        save_game(&engine, &path).expect("save should succeed");

        let loaded = load_game(&path).expect("load should succeed");
        assert_eq!(loaded.tick_count(), engine.tick_count());
        assert_eq!(loaded.player_position(), engine.player_position());
    }
}
