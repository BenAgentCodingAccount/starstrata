//! RenderSnapshot public API integration tests.
//!
//! Moved from `src/render/snapshot.rs` inline `#[cfg(test)]` module.
//! Uses only the public `RenderSnapshot`, `build_snapshot`, and
//! `snapshot_to_grid` API plus `GameEngine::new_with_test_room`.

use starstrata::game::{GameEngine, TileKind, TileMap};
use starstrata::render::snapshot::{build_snapshot, snapshot_to_grid};

#[test]
fn snapshot_determinism() {
    let a = build_snapshot(&mut GameEngine::new_with_test_room());
    let b = build_snapshot(&mut GameEngine::new_with_test_room());
    assert_eq!(a, b);
}

#[test]
fn snapshot_to_grid_places_player_at_position() {
    let mut engine = GameEngine::new_with_test_room();
    let snapshot = build_snapshot(&mut engine);
    let grid = snapshot_to_grid(&snapshot);

    let pos = engine.player_position().expect("player position");
    let (px, py) = (u32::from(pos.0), u32::from(pos.1));
    assert_eq!(grid[py as usize][px as usize], '@');
}

#[test]
fn snapshot_to_grid_oob_player_clamped_no_panic() {
    let snapshot = starstrata::render::snapshot::RenderSnapshot {
        tiles: vec![TileKind::Floor; 9],
        width: 3,
        height: 3,
        player_position: Some((100, 100)),
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![],
        ui: Vec::new(),
        tile_states: vec![],
        inventory: vec![],
        crew: vec![],
    };
    let grid = snapshot_to_grid(&snapshot);
    assert_eq!(grid.len(), 3);
    assert_eq!(grid[0].len(), 3);
    // Player clamped to (2, 2)
    assert_eq!(grid[2][2], '@');
}

#[test]
fn snapshot_to_grid_zero_dims_returns_empty() {
    let snapshot = starstrata::render::snapshot::RenderSnapshot {
        tiles: vec![],
        width: 0,
        height: 5,
        player_position: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![],
        ui: Vec::new(),
        tile_states: vec![],
        inventory: vec![],
        crew: vec![],
    };
    assert_eq!(snapshot_to_grid(&snapshot), Vec::<Vec<char>>::new());

    let snapshot = starstrata::render::snapshot::RenderSnapshot {
        tiles: vec![],
        width: 5,
        height: 0,
        player_position: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![],
        ui: Vec::new(),
        tile_states: vec![],
        inventory: vec![],
        crew: vec![],
    };
    assert_eq!(snapshot_to_grid(&snapshot), Vec::<Vec<char>>::new());
}

#[test]
fn build_snapshot_reflects_engine_state() {
    let mut engine = GameEngine::new_with_test_room();
    let snapshot = build_snapshot(&mut engine);
    assert_eq!(snapshot.width, u32::from(TileMap::TEST_ROOM_WIDTH));
    assert_eq!(snapshot.height, u32::from(TileMap::TEST_ROOM_HEIGHT));
    assert_eq!(snapshot.tick_count, engine.tick_count());
    assert_eq!(
        snapshot.player_position,
        engine
            .player_position()
            .map(|pos| (u32::from(pos.0), u32::from(pos.1)))
    );
    // Border walls present
    assert_eq!(snapshot.tiles[0], TileKind::Wall);
}
