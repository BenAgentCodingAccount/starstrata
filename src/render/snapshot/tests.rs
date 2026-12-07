//! Unit tests for the render snapshot.

use super::*;
use crate::game::construction::SiteAction;
use crate::game::construction::Structure;
use crate::game::Position;
use crate::game::{GameEngine, GridId};

#[test]
fn tick_blend_is_the_fraction_of_the_tick_gone() {
    assert_eq!(tick_blend(0, 100), 0);
    assert_eq!(tick_blend(25, 100), 16384);
    assert_eq!(tick_blend(100, 100), 65536);
    assert_eq!(tick_blend(500, 100), 65536);
    assert_eq!(tick_blend(5, 0), 65536, "a zero tick never divides by zero");
}

#[test]
fn a_flying_ship_is_drawn_between_its_last_two_places() {
    let mut engine = GameEngine::new_demo_scene();
    let ship = GridId(1);
    engine.tick();
    let before = engine.grids.get(ship).unwrap().transform;
    // Move the ship by hand, as a tick of flight would.
    engine.grids.get_mut(ship).unwrap().previous_transform = before;
    engine.grids.get_mut(ship).unwrap().transform.x += 2 * 65536;
    // The player is on the station: the ship's layer glides.
    let pose_at = |engine: &mut GameEngine, t| {
        build_snapshot_blended(engine, t)
            .grids
            .others
            .iter()
            .find(|l| l.snapshot.width == crate::game::demo_scene::SHUTTLE_WIDTH as u32)
            .expect("ship layer")
            .pose
    };
    assert_eq!(pose_at(&mut engine, 0).x, before.x);
    assert_eq!(pose_at(&mut engine, 32768).x, before.x + 65536);
    assert_eq!(pose_at(&mut engine, 65536).x, before.x + 2 * 65536);
    assert_eq!(
        build_snapshot(&mut engine).grids.others[0].pose,
        pose_at(&mut engine, 65536)
    );
}

#[test]
fn inventory_lines_empty() {
    let snapshot = RenderSnapshot {
        headings: Vec::new(),
        tiles: vec![],
        width: 10,
        height: 10,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![],
        ui: vec![],
        tile_states: vec![],
        inventory: vec![],
        ground_items: vec![],
        crew: vec![],
        power: PowerView::default(),
        atmos: AtmosView::default(),
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![],
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        level: 0,
        ladders: Default::default(),
    };
    let lines = inventory_lines(&snapshot);
    assert_eq!(lines, vec!["Inventory:", "  (empty)"]);
}

#[test]
fn inventory_lines_with_items() {
    let snapshot = RenderSnapshot {
        headings: Vec::new(),
        tiles: vec![],
        width: 10,
        height: 10,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![],
        ui: vec![],
        tile_states: vec![],
        inventory: vec![
            InventoryRow {
                slot: 0,
                name: "Ration".to_string(),
                count: 5,
            },
            InventoryRow {
                slot: 2,
                name: "Wrench".to_string(),
                count: 1,
            },
        ],
        ground_items: vec![],
        crew: vec![],
        power: PowerView::default(),
        atmos: AtmosView::default(),
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![],
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        level: 0,
        ladders: Default::default(),
    };
    let lines = inventory_lines(&snapshot);
    assert_eq!(
        lines,
        vec!["Inventory:", "  [1] Ration x5", "  [3] Wrench x1",]
    );
}

#[test]
fn snapshot_grid_renders_ground_space_subfloor_glyphs() {
    let snapshot = RenderSnapshot {
        headings: Vec::new(),
        tiles: vec![TileKind::Ground, TileKind::Space, TileKind::Subfloor],
        width: 3,
        height: 1,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![],
        ui: vec![],
        tile_states: vec![None, None, None],
        inventory: vec![],
        ground_items: vec![],
        crew: vec![],
        power: PowerView::default(),
        atmos: AtmosView::default(),
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![],
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        level: 0,
        ladders: Default::default(),
    };
    let grid = snapshot_to_grid(&snapshot);
    assert_eq!(grid, vec![vec![',', ' ', ':']]);
}

// --- Construction snapshot tests ---

fn test_room_engine() -> GameEngine {
    GameEngine::new_with_test_room()
}

/// Player stands at (5, 5) facing down, so the faced tile is (5, 6).
fn faced_tile_is_floor(engine: &GameEngine) -> bool {
    engine.player_position() == Some(Position::primary(5, 5))
        && engine.player_facing() == Some(crate::game::world::Heading::S)
        && engine.tile_map().tile(5, 6) == Some(TileKind::Floor)
}

fn row_by_label<'a>(menu: &'a [SiteMenuRow], label: &str) -> &'a SiteMenuRow {
    menu.iter()
        .find(|r| r.label == label)
        .expect("menu row {label} not found")
}

#[test]
fn snapshot_site_menu_floor_labels_and_costs() {
    let mut engine = test_room_engine();
    assert!(faced_tile_is_floor(&engine));
    let snapshot = build_snapshot(&mut engine);
    let labels: Vec<String> = snapshot.site_menu.iter().map(|r| r.label.clone()).collect();
    assert_eq!(
        labels,
        vec![
            "Wall",
            "Door",
            "Airlock",
            "Machine",
            "Storage",
            "Cable",
            "Lamp",
            "Helm",
            "Stairs",
            "Ladder",
            "Cable riser",
            "Deconstruct"
        ]
    );
    assert_eq!(
        row_by_label(&snapshot.site_menu, "Wall").cost,
        "1 Steel Sheet"
    );
    assert_eq!(
        row_by_label(&snapshot.site_menu, "Door").cost,
        "2 Steel Sheet"
    );
    assert_eq!(
        row_by_label(&snapshot.site_menu, "Airlock").cost,
        "2 Steel Sheet + 1 Machine Parts"
    );
    assert_eq!(
        row_by_label(&snapshot.site_menu, "Machine").cost,
        "1 Machine Parts"
    );
    assert_eq!(
        row_by_label(&snapshot.site_menu, "Storage").cost,
        "2 Steel Sheet"
    );
    assert_eq!(
        row_by_label(&snapshot.site_menu, "Cable").cost,
        "1 Cable Coil"
    );
    // Nothing affordable with an empty inventory.
    assert!(!row_by_label(&snapshot.site_menu, "Machine").affordable);
    assert!(!row_by_label(&snapshot.site_menu, "Wall").affordable);
}

#[test]
fn snapshot_site_menu_affordable_after_pickup() {
    let mut engine = test_room_engine();
    // Give the player Steel Sheets, then Machine Parts.
    give_player_item(&mut engine, 4, 20);
    let snapshot = build_snapshot(&mut engine);
    assert!(!row_by_label(&snapshot.site_menu, "Machine").affordable);
    give_player_item(&mut engine, 6, 1);
    let snapshot = build_snapshot(&mut engine);
    assert!(row_by_label(&snapshot.site_menu, "Machine").affordable);
    assert!(row_by_label(&snapshot.site_menu, "Wall").affordable);
}

#[test]
fn snapshot_site_menu_cancel_row_when_site_present() {
    let mut engine = test_room_engine();
    give_player_item(&mut engine, 4, 1);
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Wall),
    });
    engine.tick();
    let snapshot = build_snapshot(&mut engine);
    assert_eq!(snapshot.site_menu.len(), 1);
    assert_eq!(snapshot.site_menu[0].label, "Cancel Wall");
    assert_eq!(snapshot.site_menu[0].cost, "");
    assert!(snapshot.site_menu[0].affordable);
    assert_eq!(snapshot.site_menu[0].command, PlayerCommand::CancelSite);
    // The faced site is reported for F3.
    // Progress is 1 because PlaceSite now auto-starts work (work runs after place_site in the same tick).
    assert_eq!(snapshot.faced_site, Some(("Wall".to_string(), 1)));
}

#[test]
fn snapshot_site_menu_only_subfloor_on_bare_space() {
    let mut engine = test_room_engine();
    engine
        .tile_map_mut()
        .set_tile(5, 6, TileKind::Space)
        .expect("space tile in bounds");
    let snapshot = build_snapshot(&mut engine);
    let labels: Vec<String> = snapshot.site_menu.iter().map(|r| r.label.clone()).collect();
    assert_eq!(labels, vec!["Subfloor"]);
}

#[test]
fn snapshot_site_menu_rows_listed_on_reactor_tile() {
    let mut engine = test_room_engine();
    // A reactor (decoration kind 1) stands on the faced floor tile.
    engine.spawn_with_id((
        Position::primary(5, 6),
        crate::game::world::Decoration { kind: 1 },
    ));
    let snapshot = build_snapshot(&mut engine);
    // Rows are still listed even though the simulation will ignore placement.
    let labels: Vec<String> = snapshot.site_menu.iter().map(|r| r.label.clone()).collect();
    assert_eq!(
        labels,
        vec![
            "Wall",
            "Door",
            "Airlock",
            "Machine",
            "Storage",
            "Cable",
            "Lamp",
            "Helm",
            "Stairs",
            "Ladder",
            "Cable riser",
            "Deconstruct"
        ]
    );
}

#[test]
fn snapshot_sites_and_faced_site() {
    let mut engine = test_room_engine();
    give_player_item(&mut engine, 4, 1);
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Wall),
    });
    engine.tick();
    let snapshot = build_snapshot(&mut engine);
    assert_eq!(snapshot.sites.len(), 1);
    let site = &snapshot.sites[0];
    assert_eq!(site.x, 5);
    assert_eq!(site.y, 6);
    assert_eq!(site.label, "Wall");
    // Progress is 1 because PlaceSite now auto-starts work (work runs after place_site in the same tick).
    assert_eq!(site.progress, 1);
    assert!(!site.deconstruct);
    assert_eq!(snapshot.faced_site, Some(("Wall".to_string(), 1)));
}

#[test]
fn snapshot_deconstruct_site_flag_and_label() {
    let mut engine = test_room_engine();
    engine
        .tile_map_mut()
        .set_tile(5, 6, TileKind::Wall)
        .expect("wall tile in bounds");
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Deconstruct,
    });
    engine.tick();
    let snapshot = build_snapshot(&mut engine);
    assert_eq!(snapshot.sites.len(), 1);
    let site = &snapshot.sites[0];
    assert_eq!(site.label, "Deconstruct");
    assert!(site.deconstruct);
    // Progress is 1 because PlaceSite now auto-starts work (work runs after place_site in the same tick).
    assert_eq!(snapshot.faced_site, Some(("Deconstruct".to_string(), 1)));
}

#[test]
fn snapshot_terminal_percent_on_site_tile() {
    let mut engine = test_room_engine();
    give_player_item(&mut engine, 4, 1);
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Wall),
    });
    engine.tick();
    let snapshot = build_snapshot(&mut engine);
    let grid = snapshot_to_grid(&snapshot);
    // Player '@' at (5, 5), site '%' at (5, 6).
    assert_eq!(grid[5][5], '@');
    assert_eq!(grid[6][5], '%');
}

/// Spawn an item stack on the player's tile and pick it up in one tick.
fn give_player_item(engine: &mut GameEngine, item_type_id: u16, count: u16) {
    use crate::game::world::{PersistId, PlayerCommand, Position};
    let player = engine.player().expect("player");
    let pos = engine
        .ecs
        .get::<Position>(player)
        .copied()
        .expect("player position");
    let item = crate::game::items::item_of_kind(item_type_id, count);
    let entity = engine.spawn_with_id((pos, item));
    let pid = engine.ecs.get::<PersistId>(entity).expect("persist id").0;
    engine.enqueue(PlayerCommand::PickUp { item: pid, count });
    engine.tick();
}

#[test]
fn headings_are_listed_only_for_kinds_drawn_per_heading() {
    let mut engine = GameEngine::new_with_test_room();
    let snapshot = build_snapshot(&mut engine);
    assert!(
        snapshot.headings.is_empty(),
        "nothing turned: no list, every tile reads south"
    );
    assert_eq!(snapshot.heading_at(3, 3), Heading::S);

    let map = engine.tile_map_mut();
    map.set_tile(3, 3, TileKind::Machine).unwrap();
    map.set_heading(3, 3, Heading::E).unwrap();
    // A storage tile is not drawn per heading: a heading on it is not drawn.
    map.set_tile(6, 3, TileKind::Storage).unwrap();
    map.set_heading(6, 3, Heading::N).unwrap();

    let snapshot = build_snapshot(&mut engine);
    assert_eq!(
        snapshot.headings.len(),
        snapshot.tiles.len(),
        "row-major, one per tile"
    );
    assert_eq!(snapshot.heading_at(3, 3), Heading::E);
    assert_eq!(snapshot.heading_at(6, 3), Heading::S);
    assert_eq!(snapshot.heading_at(4, 3), Heading::S);
}
