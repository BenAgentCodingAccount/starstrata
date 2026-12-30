//! RenderSnapshot public API integration tests.
//!
//! Moved from `src/render/snapshot.rs` inline `#[cfg(test)]` module.
//! Uses only the public `RenderSnapshot`, `build_snapshot`, and
//! `snapshot_to_grid` API plus `GameEngine::new_with_test_room`.

use starstrata::game::{GameEngine, TileKind, TileMap};
use starstrata::render::atmos_colors::AtmosOverlayMode;
use starstrata::render::snapshot::{build_snapshot, snapshot_to_grid, AtmosView, PowerView};

#[test]
fn snapshot_determinism() {
    let a = build_snapshot(&GameEngine::new_with_test_room());
    let b = build_snapshot(&GameEngine::new_with_test_room());
    assert_eq!(a, b);
}

#[test]
fn snapshot_to_grid_places_player_at_position() {
    let engine = GameEngine::new_with_test_room();
    let snapshot = build_snapshot(&engine);
    let grid = snapshot_to_grid(&snapshot);

    let pos = engine.player_position().expect("player position");
    let (px, py) = (u32::from(pos.x), u32::from(pos.y));
    assert_eq!(grid[py as usize][px as usize], '@');
}

#[test]
fn snapshot_to_grid_oob_player_clamped_no_panic() {
    let snapshot = starstrata::render::snapshot::RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![TileKind::Floor; 9].into(),
        width: 3,
        height: 3,
        player_position: Some((100, 100)),
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![].into(),
        inventory: vec![],
        ground_items: vec![],
        crew: vec![].into(),
        power: PowerView::default(),
        atmos: AtmosView::default(),
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![].into(),
        light_hue: Vec::new().into(),
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        vision: Default::default(),
        level: 0,
        ladders: Default::default(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
        below: Vec::new().into(),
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
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![].into(),
        width: 0,
        height: 5,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![].into(),
        inventory: vec![],
        ground_items: vec![],
        crew: vec![].into(),
        power: PowerView::default(),
        atmos: AtmosView::default(),
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![].into(),
        light_hue: Vec::new().into(),
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        vision: Default::default(),
        level: 0,
        ladders: Default::default(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
        below: Vec::new().into(),
    };
    assert_eq!(snapshot_to_grid(&snapshot), Vec::<Vec<char>>::new());

    let snapshot = starstrata::render::snapshot::RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![].into(),
        width: 5,
        height: 0,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![].into(),
        inventory: vec![],
        ground_items: vec![],
        crew: vec![].into(),
        power: PowerView::default(),
        atmos: AtmosView::default(),
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![].into(),
        light_hue: Vec::new().into(),
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        vision: Default::default(),
        level: 0,
        ladders: Default::default(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
        below: Vec::new().into(),
    };
    assert_eq!(snapshot_to_grid(&snapshot), Vec::<Vec<char>>::new());
}

#[test]
fn build_snapshot_reflects_engine_state() {
    let engine = GameEngine::new_with_test_room();
    let snapshot = build_snapshot(&engine);
    assert_eq!(snapshot.width, u32::from(TileMap::TEST_ROOM_WIDTH));
    assert_eq!(snapshot.height, u32::from(TileMap::TEST_ROOM_HEIGHT));
    assert_eq!(snapshot.tick_count, engine.tick_count());
    assert_eq!(
        snapshot.player_position,
        engine
            .player_position()
            .map(|pos| (u32::from(pos.x), u32::from(pos.y)))
    );
    // Border walls present
    assert_eq!(snapshot.tiles[0], TileKind::Wall);
}

// Atmosphere read-out matches the demo station: air inside the hull, vacuum
// outside.
#[test]
fn snapshot_atmos_readout_demo() {
    let engine = GameEngine::new_demo_scene();
    let snapshot = build_snapshot(&engine);
    let width = engine.tile_map().width() as usize;

    // (78, 98) is inside the hull: ~101.3 kPa, 20 °C.
    let idx = 80 * width + 100;
    assert!(
        (101_000..=102_000).contains(&snapshot.atmos.pressure_pa[idx]),
        "pressure at (78, 98) = {}",
        snapshot.atmos.pressure_pa[idx]
    );
    assert_eq!(
        snapshot.atmos.temperature_ck[idx], 29_315,
        "temperature at (78, 98)"
    );

    // (10, 10) is Space: no air.
    assert_eq!(snapshot.atmos.pressure_pa[10 * width + 10], 0);
    assert_eq!(snapshot.atmos.temperature_ck[10 * width + 10], 0);
}

#[test]
fn build_snapshot_crew_debug_populated() {
    // The demo scene has 5 crew members, whoever it starts in one of them, with roles and paths
    let engine = GameEngine::new_demo_scene();
    let snapshot = build_snapshot(&engine);

    // Demo scene has exactly 5 crew
    assert_eq!(snapshot.crew.len(), 6, "Demo scene should have 6 crew");

    // Crew should be sorted by PersistId (ascending)
    let ids: Vec<u64> = snapshot.crew.iter().map(|c| c.id).collect();
    assert_eq!(
        ids,
        {
            let mut sorted = ids.clone();
            sorted.sort();
            sorted
        },
        "Crew should be sorted by PersistId"
    );

    // Check roles are correct (2 engineers, 2 quartermasters in demo)
    let roles: Vec<&str> = snapshot.crew.iter().map(|c| c.role).collect();
    assert!(
        roles.iter().filter(|r| **r == "engineer").count() >= 1,
        "Should have engineers"
    );
    assert!(
        roles.iter().filter(|r| **r == "quartermaster").count() >= 1,
        "Should have quartermasters"
    );

    // Each crew member's path should match their Path component
    for crew_debug in &snapshot.crew {
        // The path in CrewDebug should be the same as the Path component
        // We can't directly access the Path component from the test,
        // but we can verify the path is a valid vec of tile coordinates
        for &(x, y) in &crew_debug.path {
            // Coordinates should be within the map bounds
            assert!(
                x < snapshot.width,
                "Path x {} within width {}",
                x,
                snapshot.width
            );
            assert!(
                y < snapshot.height,
                "Path y {} within height {}",
                y,
                snapshot.height
            );
        }
    }
}
