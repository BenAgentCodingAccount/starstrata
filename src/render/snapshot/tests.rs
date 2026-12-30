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
    let before = engine.grids().get(ship).unwrap().transform;
    // Move the ship by hand, as a tick of flight would.
    engine.grids_mut().get_mut(ship).unwrap().previous_transform = before;
    engine.grids_mut().get_mut(ship).unwrap().transform.x += 2 * 65536;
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
        build_snapshot(&engine).grids.others[0].pose,
        pose_at(&mut engine, 65536)
    );
}

#[test]
fn inventory_lines_empty() {
    let snapshot = RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![].into(),
        width: 10,
        height: 10,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: vec![],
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
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
    };
    let lines = inventory_lines(&snapshot);
    assert_eq!(lines, vec!["Inventory:", "  (empty)"]);
}

#[test]
fn inventory_lines_with_items() {
    let snapshot = RenderSnapshot {
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![].into(),
        width: 10,
        height: 10,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: vec![],
        tile_states: vec![].into(),
        inventory: vec![
            InventoryRow {
                slot: 0,
                id: 0,
                name: "Ration".to_string(),
                count: 5,
                depth: 0,
            },
            InventoryRow {
                slot: 2,
                id: 2,
                name: "Wrench".to_string(),
                count: 1,
                depth: 0,
            },
        ],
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
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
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
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
        headings: Vec::new().into(),
        tiles: vec![TileKind::Ground, TileKind::Space, TileKind::Subfloor].into(),
        width: 3,
        height: 1,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: vec![],
        tile_states: vec![None, None, None].into(),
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
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
    };
    let grid = snapshot_to_grid(&snapshot);
    assert_eq!(grid, vec![vec![',', ' ', ':']]);
}

#[test]
fn a_hole_onto_space_is_drawn_as_space_and_one_onto_a_deck_as_open() {
    let mut engine = GameEngine::new_demo_scene();
    let (lx, ly) = crate::game::demo_levels::LOWER_DECK.min;
    let over_deck = (lx + 3, ly + 3);
    let over_space = (10, 10);
    let map = &mut engine
        .grids_mut()
        .primary_mut()
        .level_mut(0)
        .unwrap()
        .tile_map;
    for (x, y) in [over_deck, over_space] {
        map.set_tile(x, y, TileKind::Open).unwrap();
    }
    let snapshot = build_snapshot(&engine);
    let at = |(x, y): (u16, u16)| snapshot.tiles[y as usize * snapshot.width as usize + x as usize];
    assert_eq!(at(over_space), TileKind::Space);
    assert_eq!(at(over_deck), TileKind::Open);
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
    let engine = test_room_engine();
    assert!(faced_tile_is_floor(&engine));
    let snapshot = build_snapshot(&engine);
    let labels: Vec<String> = snapshot.site_menu.iter().map(|r| r.label.clone()).collect();
    assert_eq!(
        labels,
        vec![
            "Wall",
            "Door",
            "Airlock",
            "Machine",
            "Storage",
            "Lamp",
            "Helm",
            "Stairs",
            "Ladder",
            "Cable riser",
            "Window",
            "Reinforced window",
            "Table",
            "Bunk",
            "Locker",
            "Hydroponics tray",
            "Operating table",
            "Medical bed",
            "IV stand",
            "Sleeper",
            "Body scanner",
            "Recharger",
            "Scrubber",
            "Oxygen generator",
            "Battery bank",
            "Laser turret",
            "Refinery",
            "Fabricator",
            "Sensor console",
            "Gas pump",
            "Pipe valve",
            "Gas tank",
            "Air vent",
            "Air intake",
            "Gas filter",
            "Air supply",
            "Signal button",
            "Signal switch",
            "Signal sensor",
            "Logic box",
            "Ice melter",
            "Water tank",
            "Stove",
            "Card table",
            "Arcade cabinet",
            "Morgue tray",
            "Morgue slab",
            "Incinerator",
            "Ejection chute",
            "Ore bin",
            "Reactor",
            "Potted plant",
            "Fern",
            "Planter",
            "Bench",
            "Bench, down the map",
            "Crate",
            "Stack of crates",
            "Cargo container",
            "Barrel",
            "Group of barrels",
            "Tool cart",
            "Vending machine",
            "Water cooler",
            "Rug",
            "Rubbish",
            "Loose papers",
            "Grime",
            "Oil stain",
            "Cardboard boxes",
            "Founder's statue",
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
    // Nothing affordable with an empty inventory.
    assert!(!row_by_label(&snapshot.site_menu, "Machine").affordable);
    assert!(!row_by_label(&snapshot.site_menu, "Wall").affordable);
}

#[test]
fn snapshot_site_menu_affordable_after_pickup() {
    let mut engine = test_room_engine();
    // Give the player Steel Sheets, then Machine Parts.
    give_player_item(&mut engine, 4, 20);
    let snapshot = build_snapshot(&engine);
    assert!(!row_by_label(&snapshot.site_menu, "Machine").affordable);
    give_player_item(&mut engine, 6, 1);
    let snapshot = build_snapshot(&engine);
    assert!(row_by_label(&snapshot.site_menu, "Machine").affordable);
    assert!(row_by_label(&snapshot.site_menu, "Wall").affordable);
}

#[test]
fn snapshot_site_menu_cancel_row_when_site_present() {
    let mut engine = test_room_engine();
    crate::game::test_support::plain_work(&mut engine);
    give_player_item(&mut engine, 4, 1);
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Wall),
    });
    engine.tick();
    let snapshot = build_snapshot(&engine);
    assert_eq!(snapshot.site_menu.len(), 1);
    assert_eq!(snapshot.site_menu[0].label, "Cancel Wall");
    assert_eq!(snapshot.site_menu[0].cost, "");
    assert!(snapshot.site_menu[0].affordable);
    assert_eq!(snapshot.site_menu[0].command, PlayerCommand::CancelSite);
    // The faced site is reported for F3.
    // Progress is a tick's work because PlaceSite now auto-starts work (work runs after place_site in the same tick).
    assert_eq!(
        snapshot.faced_site,
        Some((
            "Wall".to_string(),
            2 * crate::game::construction::WORK_PER_TICK
        ))
    );
}

#[test]
fn snapshot_site_menu_on_bare_space() {
    let mut engine = test_room_engine();
    engine
        .tile_map_mut()
        .set_tile(5, 6, TileKind::Space)
        .expect("space tile in bounds");
    let snapshot = build_snapshot(&engine);
    let labels: Vec<String> = snapshot.site_menu.iter().map(|r| r.label.clone()).collect();
    assert_eq!(labels, vec!["Subfloor", "Ship frame"]);
}

#[test]
fn snapshot_site_menu_on_a_reactor_tile_offers_only_deconstruct() {
    let mut engine = test_room_engine();
    // A reactor (decoration kind 1) anchored at (4, 7) covers the faced
    // tile (5, 6) with its top-right corner.
    engine.spawn_with_id((
        Position::primary(4, 7),
        crate::game::world::Decoration { kind: 1 },
    ));
    let snapshot = build_snapshot(&engine);
    let rows: Vec<(String, String)> = snapshot
        .site_menu
        .iter()
        .map(|r| (r.label.clone(), r.cost.clone()))
        .collect();
    assert_eq!(
        rows,
        vec![(
            "Deconstruct".to_string(),
            "20 Steel Sheet + 10 Machine Parts + 10 Titanium Sheet".to_string()
        )]
    );
}

#[test]
fn snapshot_sites_and_faced_site() {
    let mut engine = test_room_engine();
    crate::game::test_support::plain_work(&mut engine);
    give_player_item(&mut engine, 4, 1);
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Wall),
    });
    engine.tick();
    let snapshot = build_snapshot(&engine);
    assert_eq!(snapshot.sites.len(), 1);
    let site = &snapshot.sites[0];
    assert_eq!(site.x, 5);
    assert_eq!(site.y, 6);
    assert_eq!(site.label, "Wall");
    // Progress is a tick's work because PlaceSite now auto-starts work (work runs after place_site in the same tick).
    assert_eq!(site.progress, 2 * crate::game::construction::WORK_PER_TICK);
    assert!(!site.deconstruct);
    assert_eq!(
        snapshot.faced_site,
        Some((
            "Wall".to_string(),
            2 * crate::game::construction::WORK_PER_TICK
        ))
    );
}

#[test]
fn snapshot_deconstruct_site_flag_and_label() {
    let mut engine = test_room_engine();
    crate::game::test_support::plain_work(&mut engine);
    engine
        .tile_map_mut()
        .set_tile(5, 6, TileKind::Wall)
        .expect("wall tile in bounds");
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Deconstruct,
    });
    engine.tick();
    let snapshot = build_snapshot(&engine);
    assert_eq!(snapshot.sites.len(), 1);
    let site = &snapshot.sites[0];
    assert_eq!(site.label, "Deconstruct");
    assert!(site.deconstruct);
    // Progress is a tick's work because PlaceSite now auto-starts work (work runs after place_site in the same tick).
    assert_eq!(
        snapshot.faced_site,
        Some((
            "Deconstruct".to_string(),
            2 * crate::game::construction::WORK_PER_TICK
        ))
    );
}

#[test]
fn snapshot_terminal_percent_on_site_tile() {
    let mut engine = test_room_engine();
    give_player_item(&mut engine, 4, 1);
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Wall),
    });
    engine.tick();
    let snapshot = build_snapshot(&engine);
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
    let snapshot = build_snapshot(&engine);
    assert!(
        snapshot.headings.is_empty(),
        "nothing turned: no list, every tile reads south"
    );
    assert_eq!(snapshot.heading_at(3, 3), Heading::S);

    let map = engine.tile_map_mut();
    map.set_tile(3, 3, TileKind::Machine).unwrap();
    map.set_heading(3, 3, Heading::E).unwrap();
    // A wall is not drawn per heading: a heading on it is not drawn.
    map.set_tile(6, 3, TileKind::Wall).unwrap();
    map.set_heading(6, 3, Heading::N).unwrap();

    let snapshot = build_snapshot(&engine);
    assert_eq!(
        snapshot.headings.len(),
        snapshot.tiles.len(),
        "row-major, one per tile"
    );
    assert_eq!(snapshot.heading_at(3, 3), Heading::E);
    assert_eq!(snapshot.heading_at(6, 3), Heading::S);
    assert_eq!(snapshot.heading_at(4, 3), Heading::S);
}

/// The demo with the player on the upper deck, beside its hole.
fn on_the_upper_deck() -> (GameEngine, (u16, u16)) {
    let mut engine = GameEngine::new_demo_scene();
    let (hx, hy) = crate::game::demo_levels::UPPER_DECK_HOLE.min;
    let player = engine.player().unwrap();
    *engine.ecs.get_mut::<Position>(player).unwrap() =
        Position::new(GridId::PRIMARY, hx - 1, hy, 1);
    (engine, (hx, hy))
}

#[test]
fn the_level_below_is_carried_where_the_hole_shows_it() {
    let (engine, (hx, hy)) = on_the_upper_deck();
    let snapshot = build_snapshot(&engine);
    assert_eq!(snapshot.level, 1);
    assert_eq!(snapshot.depth, 0);
    assert_eq!(snapshot.below.len(), 1, "level 0's floor stops the view");
    let idx = |x: u16, y: u16| y as usize * snapshot.width as usize + x as usize;
    assert_eq!(snapshot.see_depth_at(idx(hx, hy)), 1);
    assert_eq!(snapshot.see_depth_at(idx(hx - 1, hy)), 0, "a floor");
    assert!(snapshot.sees_below(idx(hx, hy)));
    let below = &snapshot.below[0];
    assert_eq!(below.depth, 1);
    assert!(below.drawn_at(idx(hx, hy)));
    assert!(!below.drawn_at(idx(hx - 1, hy)), "hidden under the deck");
    assert!(below.sites.is_empty() && below.below.is_empty());
}

#[test]
fn only_the_things_seen_through_the_hole_are_carried_below() {
    let (mut engine, (hx, hy)) = on_the_upper_deck();
    let item = engine.defs().new_item(1, 1);
    engine.spawn_with_id((Position::new(GridId::PRIMARY, hx, hy, 0), item));
    engine.spawn_with_id((Position::new(GridId::PRIMARY, hx - 3, hy, 0), item));
    let snapshot = build_snapshot(&engine);
    let seen: Vec<(u32, u32)> = snapshot.below[0]
        .entities
        .iter()
        .map(|e| e.position)
        .collect();
    assert!(seen.contains(&(u32::from(hx), u32::from(hy))));
    assert!(!seen.contains(&(u32::from(hx - 3), u32::from(hy))));
}

#[test]
fn a_ladder_shows_the_level_below_it() {
    let engine = GameEngine::new_demo_scene();
    let snapshot = build_snapshot(&engine);
    let (lx, ly) = crate::game::demo_levels::LADDER;
    let idx = ly as usize * snapshot.width as usize + lx as usize;
    assert_eq!(snapshot.see_depth_at(idx), 1);
    assert_eq!(snapshot.below.len(), 1);
}

/// The menus read the faced tile, its build menu and the inventory through
/// the cheap helpers instead of a whole snapshot, so each must match what
/// the snapshot draws.
#[test]
fn input_helpers_match_the_snapshot() {
    let mut engine = test_room_engine();
    give_player_item(&mut engine, 1, 1);
    let snapshot = build_snapshot(&engine);
    assert_eq!(faced_tile(&engine), Some((5, 6)));
    assert_eq!(faced_site_menu(&engine), snapshot.site_menu);
    assert!(!snapshot.inventory.is_empty());
    assert_eq!(inventory_rows(&engine), snapshot.inventory);
    assert_eq!(engine.ground_items(), snapshot.ground_items);
}

#[test]
fn through_space_a_room_below_shows_its_roof_and_hides_its_things() {
    let (mut engine, _) = on_the_upper_deck();
    // Engineering's machine on level 0, under Space on level +1.
    let item = engine.defs().new_item(1, 1);
    engine.spawn_with_id((Position::new(GridId::PRIMARY, 76, 95, 0), item));
    let snapshot = build_snapshot(&engine);
    let idx = |x: u16, y: u16| y as usize * snapshot.width as usize + x as usize;
    assert_eq!(snapshot.see_depth_at(idx(76, 95)), 1);
    assert!(snapshot.sees_below(idx(76, 95)));
    assert!(
        !snapshot.roof_at(idx(76, 95)),
        "the roof is on the layer below"
    );
    let below = &snapshot.below[0];
    assert!(below.roof_at(idx(76, 95)));
    assert!(
        below.entities.iter().all(|e| e.position != (76, 95)),
        "the roof hides what is under it"
    );
    // Space over space stays plain space.
    assert_eq!(snapshot.see_depth_at(idx(2, 2)), 0);
}

#[test]
fn a_roof_is_lit_from_above_not_by_the_room_under_it() {
    let (mut engine, _) = on_the_upper_deck();
    engine.tick();
    let snapshot = build_snapshot(&engine);
    let idx = 95 * snapshot.width as usize + 76;
    let below = &snapshot.below[0];
    assert!(below.roof_at(idx), "engineering's machine, under its roof");
    let grid = engine.grids().primary();
    let above = grid.level(1).unwrap().light.light(76, 95).level;
    let room = grid.level(0).unwrap().light.light(76, 95).level;
    assert!(room > above, "engineering is lit inside");
    let stars = 9 + DEPTH_DIM;
    assert_eq!(below.light[idx], above.max(stars), "or by the stars");
}

#[test]
fn a_ship_below_is_seen_from_the_upper_deck_under_its_roof() {
    // The shuttle has no level +1: from the upper deck it is one level down.
    let (mut engine, _) = on_the_upper_deck();
    engine.tick();
    let snapshot = build_snapshot(&engine);
    assert_eq!(
        snapshot.grids.others.len(),
        3,
        "the shuttle, the outpost and the derelict are drawn"
    );
    let ship = &snapshot.grids.others[0].snapshot;
    assert!(
        ship.tiles.iter().all(|k| *k == TileKind::Space),
        "empty space on top"
    );
    assert!(ship.entities.is_empty());
    assert_eq!(ship.below.len(), 1);
    let deck = &ship.below[0];
    assert_eq!(deck.depth, 1);
    let (hx, hy) = crate::game::demo_scene::SHUTTLE_HELM;
    let idx = usize::from(hy) * ship.width as usize + usize::from(hx);
    assert!(deck.roof_at(idx), "a sealed ship shows its ceiling");
    let stars = 9 + DEPTH_DIM;
    assert_eq!(deck.light[idx], stars, "only the stars light the ceiling");
}

#[test]
fn a_ship_three_levels_down_is_seen_and_four_is_not() {
    let (mut engine, _) = on_the_upper_deck();
    let ship = GridId(1);
    crate::game::dock::undock(engine.grids_mut(), ship, |_| false).unwrap();
    let at = |engine: &mut GameEngine, level: i16| {
        engine.grids_mut().get_mut(ship).unwrap().transform.level = level;
        let snapshot = build_snapshot(engine);
        snapshot
            .grids
            .others
            .iter()
            // The shuttle, told from the outpost by its width.
            .find(|o| o.snapshot.width == u32::from(crate::game::demo_scene::SHUTTLE_WIDTH))
            .map(|o| o.snapshot.below.len())
    };
    assert_eq!(
        at(&mut engine, -2),
        Some(1),
        "three levels below the viewer"
    );
    assert_eq!(at(&mut engine, -3), None, "four is past SEE_BELOW_LEVELS");
    assert_eq!(at(&mut engine, 2), None, "above the viewer is hidden");
    assert_eq!(
        at(&mut engine, 1),
        Some(0),
        "on the viewer's level, as before"
    );
}

#[test]
fn sprites_stand_up_along_their_dock_root() {
    let mut engine = GameEngine::new_demo_scene();
    let ship = GridId(1);
    // Docked: the shuttle's sprites stand up along the station.
    let snapshot = build_snapshot(&engine);
    assert_eq!(snapshot.grids.others[0].sprite_up, 0);
    // Undocked and turned: they turn with the shuttle.
    crate::game::dock::undock(engine.grids_mut(), ship, |_| false).unwrap();
    let turned = engine
        .grids()
        .get(ship)
        .unwrap()
        .transform
        .angle
        .wrapping_add(0x1234);
    engine.grids_mut().get_mut(ship).unwrap().transform.angle = turned;
    engine
        .grids_mut()
        .get_mut(ship)
        .unwrap()
        .previous_transform
        .angle = turned;
    let snapshot = build_snapshot(&engine);
    assert_eq!(snapshot.grids.others[0].sprite_up, turned);
    assert_eq!(snapshot.grids.sprite_up, 0, "the viewer's own station");
    // Seen from aboard the turned shuttle, the station's sprites stand up
    // along the station: turned back by the shuttle's angle.
    let player = engine.player().unwrap();
    *engine.ecs.get_mut::<Position>(player).unwrap() = Position::new(ship, 6, 9, 0);
    let snapshot = build_snapshot(&engine);
    assert_eq!(snapshot.grids.sprite_up, 0, "the shuttle is its own root");
    assert_eq!(snapshot.grids.others[0].sprite_up, turned.wrapping_neg());
}

/// On bare subfloor the menu lays a cable (its cost); once one is laid it
/// takes it up (its refund) and the subfloor can't be deconstructed.
#[test]
fn snapshot_site_menu_lays_and_takes_up_a_cable_on_bare_subfloor() {
    use crate::game::world::SubfloorKind;
    let mut engine = test_room_engine();
    engine
        .tile_map_mut()
        .set_tile(5, 6, TileKind::Subfloor)
        .unwrap();
    engine.tile_map_mut().set_subfloor(5, 6, true).unwrap();
    let labels = |engine: &GameEngine| -> Vec<String> {
        build_snapshot(engine)
            .site_menu
            .iter()
            .map(|r| r.label.clone())
            .collect()
    };
    assert_eq!(
        labels(&engine),
        vec![
            "Floor",
            "Blue Pipe",
            "Green Pipe",
            "Grey Pipe",
            "Orange Pipe",
            "Purple Pipe",
            "Yellow Cable",
            "Red Cable",
            "White Cable",
            "Pink Signal Wire",
            "Teal Signal Wire",
            "Lime Signal Wire",
            "Deconstruct"
        ]
    );
    assert_eq!(
        row_by_label(&build_snapshot(&engine).site_menu, "Yellow Cable").cost,
        "1 Cable Coil"
    );
    engine
        .tile_map_mut()
        .lay(5, 6, SubfloorKind::Cable)
        .unwrap();
    assert_eq!(
        labels(&engine),
        vec![
            "Floor",
            "Blue Pipe",
            "Green Pipe",
            "Grey Pipe",
            "Orange Pipe",
            "Purple Pipe",
            "Remove yellow cable",
            "Red Cable",
            "White Cable",
            "Pink Signal Wire",
            "Teal Signal Wire",
            "Lime Signal Wire",
            "Deconstruct"
        ]
    );
    let remove = build_snapshot(&engine);
    let row = row_by_label(&remove.site_menu, "Remove yellow cable");
    assert_eq!(row.cost, "1 Cable Coil", "the refund");
    let whole = row_by_label(&remove.site_menu, "Deconstruct");
    assert_eq!(whole.cost, "1 Steel Sheet + 1 Cable Coil", "both come back");
    assert!(row.affordable);
}

/// A cable shows in the snapshot (and as `=` in the terminal) only where
/// the subfloor is bare, not under a floor plate.
#[test]
fn a_cable_under_a_floor_is_hidden_and_on_bare_subfloor_shows() {
    use crate::game::world::SubfloorKind;
    let mut engine = test_room_engine();
    let map = engine.tile_map_mut();
    for x in 2..=4 {
        map.set_subfloor(x, 2, true).unwrap();
        map.lay(x, 2, SubfloorKind::Cable).unwrap();
    }
    map.set_tile(4, 2, TileKind::Subfloor).unwrap();
    let snapshot = build_snapshot(&engine);
    let width = snapshot.width as usize;
    let idx = |x: usize| 2 * width + x;
    assert!(snapshot.laid.at(idx(2)).contains(SubfloorKind::Cable));
    assert!(snapshot.laid.shown_at(idx(2)).is_empty(), "under the plate");
    assert!(snapshot.laid.shown_at(idx(4)).contains(SubfloorKind::Cable));
    let grid = snapshot_to_grid(&snapshot);
    assert_eq!(grid[2][2], '.', "a floor");
    assert_eq!(grid[2][4], '=', "a bare cable");
}
