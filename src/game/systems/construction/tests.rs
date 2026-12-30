//! Unit tests for construction systems.

use super::*;
use crate::game::construction::WORK_PER_TICK;
use crate::game::defs::Defs;
use crate::game::test_support::*;

#[test]
fn site_options_floor_variety() {
    let engine = GameEngine::new_with_test_room();
    // Floor at (1,1) inside the room.
    let opts = crate::game::construction::site_options(
        crate::game::defs::Defs::builtin(),
        engine.tile_map(),
        1,
        1,
    );
    assert_eq!(
        opts,
        vec![
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Wall
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Door
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Airlock
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Machine
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Storage
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Lamp
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Helm
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Stairs
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Ladder
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::CableRiser
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Window
            ),
            crate::game::construction::SiteAction::BuildMaterial(crate::game::defs::MaterialId(1)),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Table
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Bunk
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Locker
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Hydroponics
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::OperatingTable
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::MedicalBed
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::IvStand
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Sleeper
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::BodyScanner
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Recharger
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Scrubber
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::OxygenGenerator
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Battery
            ),
            crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::LaserTurret
            ),
            SiteAction::Build(crate::game::construction::Structure::Refinery),
            SiteAction::Build(crate::game::construction::Structure::Fabricator),
            SiteAction::Build(crate::game::construction::Structure::SensorConsole),
            SiteAction::Build(crate::game::construction::Structure::GasPump),
            SiteAction::Build(crate::game::construction::Structure::PipeValve),
            SiteAction::Build(crate::game::construction::Structure::GasTank),
            SiteAction::Build(crate::game::construction::Structure::AirVent),
            SiteAction::Build(crate::game::construction::Structure::AirIntake),
            SiteAction::Build(crate::game::construction::Structure::GasFilter),
            SiteAction::Build(crate::game::construction::Structure::AirSupply),
            SiteAction::Build(crate::game::construction::Structure::SignalButton),
            SiteAction::Build(crate::game::construction::Structure::SignalSwitch),
            SiteAction::Build(crate::game::construction::Structure::SignalSensor),
            SiteAction::Build(crate::game::construction::Structure::LogicBox),
            SiteAction::Build(crate::game::construction::Structure::WaterMelter),
            SiteAction::Build(crate::game::construction::Structure::WaterTank),
            SiteAction::Build(crate::game::construction::Structure::Stove),
            SiteAction::Build(crate::game::construction::Structure::CardTable),
            SiteAction::Build(crate::game::construction::Structure::Arcade),
            SiteAction::Build(crate::game::construction::Structure::MorgueDrawers),
            SiteAction::Build(crate::game::construction::Structure::MorgueSlab),
            SiteAction::Build(crate::game::construction::Structure::Incinerator),
            SiteAction::Build(crate::game::construction::Structure::EjectionChute),
            SiteAction::Build(crate::game::construction::Structure::OreBin),
            crate::game::construction::SiteAction::Deconstruct,
        ]
    );
}

#[test]
fn site_options_bare_space() {
    use crate::game::construction::{SiteAction, Structure};
    let mut engine = GameEngine::new_with_test_room();
    engine
        .tile_map_mut()
        .set_tile(1, 1, TileKind::Space)
        .expect("set space");
    let opts = crate::game::construction::site_options(
        crate::game::defs::Defs::builtin(),
        engine.tile_map(),
        1,
        1,
    );
    assert_eq!(
        opts,
        [Structure::Subfloor, Structure::ShipFrame].map(SiteAction::Build)
    );
}

#[test]
fn place_site_ignored_when_materials_missing() {
    let mut engine = GameEngine::new_with_test_room();
    // Wall costs 1 Steel Sheet; player inventory empty.
    engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
        action: crate::game::construction::SiteAction::Build(
            crate::game::construction::Structure::Wall,
        ),
    });
    engine.tick();
    // Nothing changed: no site at player+down, inventory empty.
    let pos = engine.player_position().unwrap();
    let site_exists = engine
        .ecs
        .query::<(&Position, &crate::game::construction::ConstructionSite)>()
        .iter(&engine.ecs)
        .any(|(p, _)| p.x == pos.x && p.y == pos.y);
    assert!(!site_exists, "no site placed without materials");
}

#[test]
fn place_site_build_wall_finishes_after_20_work_ticks() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    // Give the player a Steel Sheet (kind 4, count 1).
    give(&mut engine, player, 4, 1);
    // Face down, place Wall site at (5, 6) (player is at (5,5)).
    engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
        action: crate::game::construction::SiteAction::Build(
            crate::game::construction::Structure::Wall,
        ),
    });
    engine.tick();
    assert!(
        engine
            .ecs
            .query::<(&Position, &crate::game::construction::ConstructionSite)>()
            .iter(&engine.ecs)
            .any(|(p, _)| p.x == 5 && p.y == 6),
        "site placed at (5,6)"
    );
    // Inventory should now be empty.
    assert_eq!(held(&engine, player, 4), 0, "cost removed");
    // Start working: E on faced site.
    engine.enqueue(crate::game::world::PlayerCommand::Interact);
    engine.tick();
    assert!(engine
        .ecs
        .get::<crate::game::world::WorkingOn>(player)
        .is_some());
    // Work 19 more ticks (20 total incl. the one started above): total
    // working ticks = 20 -> finishes.
    for _ in 0..19 {
        engine.tick();
    }
    assert_eq!(
        engine.tile_map().tile(5, 6),
        Some(TileKind::Wall),
        "wall built after 20 working ticks"
    );
    // No site remains.
    assert!(
        engine
            .ecs
            .query::<(&Position, &crate::game::construction::ConstructionSite)>()
            .iter(&engine.ecs)
            .all(|(p, _)| !(p.x == 5 && p.y == 6)),
        "site removed when finished"
    );
}

#[test]
fn deconstruct_wall_gives_floor_keeps_subfloor_and_refunds_sheet() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    // Floor at (5,6) with subfloor flag, then turn into a Wall.
    let _ = engine.tile_map_mut().set_subfloor(5, 6, true);
    let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
    place_and_work_site(
        &mut engine,
        player,
        5,
        6,
        crate::game::construction::SiteAction::Deconstruct,
        20,
    );
    assert_eq!(
        engine.tile_map().tile(5, 6),
        Some(TileKind::Floor),
        "wall deconstructs to floor"
    );
    assert!(
        engine.tile_map().has_subfloor(5, 6),
        "subfloor flag still set"
    );
    // +1 Steel Sheet in inventory.
    let sheets = held(&engine, player, 4);
    assert_eq!(sheets, 1, "refunded 1 Steel Sheet");
    // Site gone.
    assert!(
        engine
            .ecs
            .query::<(&Position, &crate::game::construction::ConstructionSite)>()
            .iter(&engine.ecs)
            .all(|(p, _)| !(p.x == 5 && p.y == 6)),
        "site removed"
    );
}

#[test]
fn floor_deconstruct_gives_subfloor_when_flag_set() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    let _ = engine.tile_map_mut().set_subfloor(5, 6, true);
    place_and_work_site(
        &mut engine,
        player,
        5,
        6,
        crate::game::construction::SiteAction::Deconstruct,
        20,
    );
    assert_eq!(
        engine.tile_map().tile(5, 6),
        Some(TileKind::Subfloor),
        "floor deconstructs to subfloor when flag set"
    );
    let sheets = held(&engine, player, 4);
    assert_eq!(sheets, 1, "refunded 1 Steel Sheet");
}

#[test]
fn floor_deconstruct_gives_ground_on_ground_underlay() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    // Floor with no subfloor flag, underlay Ground.
    place_and_work_site(
        &mut engine,
        player,
        5,
        6,
        crate::game::construction::SiteAction::Deconstruct,
        20,
    );
    assert_eq!(
        engine.tile_map().tile(5, 6),
        Some(TileKind::Ground),
        "floor deconstructs to ground underlay"
    );
    assert!(!engine.tile_map().has_subfloor(5, 6));
    let sheets = held(&engine, player, 4);
    assert_eq!(sheets, 1, "refunded 1 Steel Sheet");
}

#[test]
fn subfloor_deconstruct_gives_space_clears_flag() {
    // Map with underlay Space.
    let mut map = TileMap::filled(10, 10, TileKind::Floor);
    map.set_underlay(crate::game::world::Underlay::Space);
    let _ = map.set_subfloor(5, 6, true);
    let _ = map.set_tile(5, 6, TileKind::Subfloor);
    let mut engine = GameEngine::new(map);
    let player = setup_test_room(&mut engine.ecs);
    engine.set_player(player);
    place_and_work_site(
        &mut engine,
        player,
        5,
        6,
        crate::game::construction::SiteAction::Deconstruct,
        20,
    );
    assert_eq!(
        engine.tile_map().tile(5, 6),
        Some(TileKind::Space),
        "subfloor deconstructs to space underlay"
    );
    assert!(!engine.tile_map().has_subfloor(5, 6), "flag cleared");
    let sheets = held(&engine, player, 4);
    assert_eq!(sheets, 1, "refunded 1 Steel Sheet");
}

/// Level −1 all `below` under level 0, a 10×10 Floor whose tile `(5, 6)`
/// is bare Subfloor, with the test room's player facing it. Level 0's
/// underlay is Space, as the demo station's base level is: it was the
/// lowest level before level −1 went under it.
fn engine_over_a_lower_level(below: TileKind) -> (GameEngine, Entity) {
    use crate::game::level::{Level, Levels};
    let lower = TileMap::filled(10, 10, below);
    let mut base = TileMap::filled(10, 10, TileKind::Floor);
    base.set_underlay(crate::game::world::Underlay::Space);
    let _ = base.set_subfloor(5, 6, true);
    let _ = base.set_tile(5, 6, TileKind::Subfloor);
    let levels =
        Levels::from_levels(-1, vec![Level::new(lower), Level::new(base)]).expect("same size");
    let mut engine = GameEngine::new_with_defs(levels, crate::game::defs::Defs::builtin().clone());
    let player = setup_test_room(&mut engine.ecs);
    engine.set_player(player);
    (engine, player)
}

#[test]
fn subfloor_deconstruct_over_a_lower_level_gives_open() {
    let (mut engine, player) = engine_over_a_lower_level(TileKind::Floor);
    place_and_work_site(
        &mut engine,
        player,
        5,
        6,
        crate::game::construction::SiteAction::Deconstruct,
        20,
    );
    assert_eq!(
        engine.tile_map().tile(5, 6),
        Some(TileKind::Open),
        "a hole over the level below is Open, not Space"
    );
    assert!(!engine.tile_map().has_subfloor(5, 6), "flag cleared");
}

#[test]
fn a_hole_over_space_below_is_open_shown_as_space_and_holds_its_items() {
    let (mut engine, player) = engine_over_a_lower_level(TileKind::Space);
    let at = Position::primary(5, 6);
    engine.spawn_with_id((at, crate::game::items::item_of_kind(1, 1)));
    place_and_work_site(
        &mut engine,
        player,
        5,
        6,
        crate::game::construction::SiteAction::Deconstruct,
        20,
    );
    assert_eq!(
        engine.tile_map().tile(5, 6),
        Some(TileKind::Open),
        "the same hole as over a floor, to the simulation"
    );
    let grid = engine.grids().primary();
    assert_eq!(
        crate::game::sight::shown_kind(grid, 5, 6, 0),
        Some(TileKind::Space),
        "drawn as Space: it opens onto nothing"
    );
    engine.tick();
    assert_eq!(
        ground_stacks(&mut engine, at, 1),
        vec![1],
        "nothing to land on below, so the wrench stays put"
    );
}

#[test]
fn items_fall_through_the_new_hole_and_a_subfloor_closes_it() {
    use crate::game::construction::{SiteAction, Structure};
    let (mut engine, player) = engine_over_a_lower_level(TileKind::Floor);
    let at = Position::primary(5, 6);
    engine.spawn_with_id((at, crate::game::items::item_of_kind(1, 1)));
    place_and_work_site(&mut engine, player, 5, 6, SiteAction::Deconstruct, 20);
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Open));
    assert_eq!(ground_stacks(&mut engine, at, 1), Vec::<u16>::new());
    assert_eq!(
        ground_stacks(&mut engine, Position { z: -1, ..at }, 1),
        vec![1],
        "the wrench fell to the level below"
    );
    // The refunded Steel Sheet rebuilds the subfloor over the hole.
    place_and_work_site(
        &mut engine,
        player,
        5,
        6,
        SiteAction::Build(Structure::Subfloor),
        20,
    );
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Subfloor));
    assert!(engine.tile_map().has_subfloor(5, 6));
}

#[test]
fn cancel_site_removes_site_no_refund_for_deconstruct() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    // Turn (5,6) into a Wall so deconstruct is valid, place a deconstruct site.
    let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
    engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
        action: crate::game::construction::SiteAction::Deconstruct,
    });
    engine.tick();
    assert!(
        engine
            .ecs
            .query::<(&Position, &crate::game::construction::ConstructionSite)>()
            .iter(&engine.ecs)
            .any(|(p, _)| p.x == 5 && p.y == 6),
        "deconstruct site placed"
    );
    // Cancel it.
    engine.enqueue(crate::game::world::PlayerCommand::CancelSite);
    engine.tick();
    assert!(
        engine
            .ecs
            .query::<(&Position, &crate::game::construction::ConstructionSite)>()
            .iter(&engine.ecs)
            .all(|(p, _)| !(p.x == 5 && p.y == 6)),
        "deconstruct site removed"
    );
    // No refund: inventory still empty.
    assert_eq!(
        held(&engine, player, 4),
        0,
        "deconstruct cancel refunds nothing"
    );
}

#[test]
fn cancel_site_refunds_build_cost() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    // Give the player a Steel Sheet.
    give(&mut engine, player, 4, 1);
    engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
        action: crate::game::construction::SiteAction::Build(
            crate::game::construction::Structure::Wall,
        ),
    });
    engine.tick();
    // Cancel: site removed, sheet refunded.
    engine.enqueue(crate::game::world::PlayerCommand::CancelSite);
    engine.tick();
    assert!(
        engine
            .ecs
            .query::<(&Position, &crate::game::construction::ConstructionSite)>()
            .iter(&engine.ecs)
            .all(|(p, _)| !(p.x == 5 && p.y == 6)),
        "build site removed"
    );
    let sheets = held(&engine, player, 4);
    assert_eq!(sheets, 1, "build cost refunded");
}

#[test]
fn full_inventory_refund_drops_overflow_on_player_tile() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    // Hands full and no worn storage: no room for anything.
    fill_hands(&mut engine, player);
    // Deconstruct a Wall that refunds 1 Steel Sheet: inventory full → dropped on player tile.
    let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
    let pos = engine.player_position().unwrap();
    // Player at (5,5), target wall at (5,6) facing down.
    place_and_work_site(
        &mut engine,
        player,
        5,
        6,
        crate::game::construction::SiteAction::Deconstruct,
        20,
    );
    // A Steel Sheet item entity should now be on the player's tile (5,5).
    let dropped = engine
        .ecs
        .query::<(&Position, &Item, &crate::game::world::PersistId)>()
        .iter(&engine.ecs)
        .any(|(p, item, _)| p.x == pos.x && p.y == pos.y && item.item_type_id == 4);
    assert!(dropped, "overflow dropped on player's tile");
}

#[test]
fn wall_site_waits_when_done_while_crew_on_tile_then_finishes() {
    let mut engine = GameEngine::new_with_test_room();
    plain_work(&mut engine);
    let player = engine.player().unwrap();
    // Player at (5,5) facing down; Wall site at (5,6) (empty).
    give(&mut engine, player, 4, 1);
    engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
        action: crate::game::construction::SiteAction::Build(
            crate::game::construction::Structure::Wall,
        ),
    });
    engine.tick();
    assert!(
        engine
            .ecs
            .query::<(&Position, &crate::game::construction::ConstructionSite)>()
            .iter(&engine.ecs)
            .any(|(p, _)| p.x == 5 && p.y == 6),
        "site placed at (5,6)"
    );
    // Start working (now auto-starts on PlaceSite; Interact re-inserts WorkingOn).
    engine.enqueue(crate::game::world::PlayerCommand::Interact);
    engine.tick();
    // 19 ticks of work: the one placing it, the one interacting, 17 more.
    for _ in 0..17 {
        engine.tick();
    }
    // Spawn a crew member on (5,6).
    engine.spawn_with_id((
        crate::game::test_room::Crew,
        Position::primary(5, 6),
        crate::game::world::Path(vec![]),
        crate::game::world::MoveSpeed { ticks_per_step: 1 },
        crate::game::world::StepCooldown(0),
        crate::game::world::OpenedDoor(Vec::new()),
        crate::game::world::Heading::S,
    ));
    // One more tick: the work is done but crew is on the tile → waits.
    engine.tick();
    assert_eq!(
        engine.tile_map().tile(5, 6),
        Some(TileKind::Floor),
        "wall not built while crew on tile"
    );
    assert!(engine
        .ecs
        .get::<crate::game::world::WorkingOn>(player)
        .is_some());
    // Crew leaves (move to (9, 6)).
    engine
        .ecs
        .query::<(&mut Position, &crate::game::test_room::Crew)>()
        .iter_mut(&mut engine.ecs)
        .for_each(|(mut pos, _)| pos.x = 9);
    // Next tick: finishes.
    engine.tick();
    assert_eq!(
        engine.tile_map().tile(5, 6),
        Some(TileKind::Wall),
        "wall built after crew leaves"
    );
    assert!(engine
        .ecs
        .get::<crate::game::world::WorkingOn>(player)
        .is_none());
}

#[test]
fn deconstruct_machine_updates_power_status() {
    let mut map = TileMap::filled(10, 10, TileKind::Floor);
    for x in 2..=6 {
        let _ = map.lay(x, 5, crate::game::world::SubfloorKind::Cable);
    }
    let _ = map.set_tile(4, 4, TileKind::Machine);
    let mut engine = GameEngine::new(map);
    let player = setup_test_room(&mut engine.ecs);
    // Reposition player at (4,3) facing down so Interact targets (4,4).
    if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
        pos.x = 4;
        pos.y = 3;
    }
    engine
        .ecs
        .entity_mut(player)
        .insert(crate::game::world::Heading::S);
    engine.set_player(player);
    // Reactor next to cable powers the machine.
    engine.ecs.spawn((
        Position::primary(4, 6),
        crate::game::world::Decoration { kind: 1 },
    ));
    engine.tick();
    assert!(engine.power_status().powered.contains(&(4, 4)));
    // Deconstruct the machine → Floor.
    place_and_work_site(
        &mut engine,
        player,
        4,
        4,
        crate::game::construction::SiteAction::Deconstruct,
        20,
    );
    assert_eq!(
        engine.tile_map().tile(4, 4),
        Some(TileKind::Floor),
        "machine deconstructed to floor"
    );
    // Next tick: power updates, machine no longer powered.
    engine.tick();
    assert!(!engine.power_status().powered.contains(&(4, 4)));
}

#[test]
fn move_interrupts_work_keeps_progress() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    // Player at (5,5) facing down; Wall site at (5,6).
    give(&mut engine, player, 4, 1);
    engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
        action: crate::game::construction::SiteAction::Build(
            crate::game::construction::Structure::Wall,
        ),
    });
    engine.tick();
    engine.enqueue(crate::game::world::PlayerCommand::Interact);
    engine.tick();
    // Work 4 more ticks.
    for _ in 0..4 {
        engine.tick();
    }
    // A move interrupts: progress kept, WorkingOn removed.
    engine.enqueue_move(MoveIntent::right());
    engine.tick();
    assert!(engine
        .ecs
        .get::<crate::game::world::WorkingOn>(player)
        .is_none());
    // Reposition to face the site again (a turn-only isn't a command, so
    // set position/facing directly as other tests do).
    if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
        pos.x = 5;
        pos.y = 5;
    }
    engine
        .ecs
        .entity_mut(player)
        .insert(crate::game::world::Heading::S);
    // Resume working: progress continues.
    engine.enqueue(crate::game::world::PlayerCommand::Interact);
    engine.tick();
    for _ in 0..14 {
        engine.tick();
    }
    // Total working ticks = 5 + 1 + 14 = 20 → wall built.
    assert_eq!(
        engine.tile_map().tile(5, 6),
        Some(TileKind::Wall),
        "wall built after 20 working ticks split by a move"
    );
}

#[test]
fn ground_items_move_off_tile_that_becomes_wall() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    // Drop a Wrench on (5,6), then build a Wall there.
    let wrench = crate::game::items::item_of_kind(1, 1);
    engine.spawn_with_id((Position::primary(5, 6), wrench));
    give(&mut engine, player, 4, 1);
    engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
        action: crate::game::construction::SiteAction::Build(
            crate::game::construction::Structure::Wall,
        ),
    });
    engine.tick();
    engine.enqueue(crate::game::world::PlayerCommand::Interact);
    engine.tick();
    for _ in 0..19 {
        engine.tick();
    }
    // Tile is now Wall; the wrench moved to nearest walkable non-Space tile.
    assert_eq!(
        engine.tile_map().tile(5, 6),
        Some(TileKind::Wall),
        "wall built"
    );
    let wrench_moved = engine
        .ecs
        .query::<(&Position, &Item)>()
        .iter(&engine.ecs)
        .any(|(p, item)| item.item_type_id == 1 && !(p.x == 5 && p.y == 6));
    assert!(wrench_moved, "wrench moved off the wall tile");
}

#[test]
fn each_of_the_8_builds_finishes_with_the_right_tile_state_and_cost() {
    use crate::game::construction::{SiteAction, Structure};
    let structure_cost = |s| crate::game::defs::Defs::builtin().structure_cost(s);
    // (structure, tile under the site, expected kind, expected state, expected subfloor)
    let cases = [
        (
            Structure::Subfloor,
            TileKind::Space,
            TileKind::Subfloor,
            None,
            true,
        ),
        (
            Structure::Floor,
            TileKind::Ground,
            TileKind::Floor,
            None,
            false,
        ),
        (
            Structure::Wall,
            TileKind::Floor,
            TileKind::Wall,
            None,
            false,
        ),
        (
            Structure::Door,
            TileKind::Floor,
            TileKind::Door,
            Some(TileState::Door { open: false }),
            false,
        ),
        (
            Structure::Airlock,
            TileKind::Floor,
            TileKind::Airlock,
            Some(TileState::Airlock { sealed: true }),
            false,
        ),
        (
            Structure::Machine,
            TileKind::Floor,
            TileKind::Machine,
            None,
            false,
        ),
        (
            Structure::Storage,
            TileKind::Floor,
            TileKind::Storage,
            None,
            false,
        ),
    ];
    for (structure, under, kind, state, subfloor) in cases {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        engine.tile_map_mut().set_tile(5, 6, under).unwrap();
        give(&mut engine, player, 4, 20);
        give(&mut engine, player, 5, 20);
        give(&mut engine, player, 6, 5);
        place_and_work_site(&mut engine, player, 5, 6, SiteAction::Build(structure), 20);
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(kind),
            "{structure:?} tile"
        );
        assert_eq!(engine.tile_map().state(5, 6), state, "{structure:?} state");
        assert_eq!(
            engine.tile_map().has_subfloor(5, 6),
            subfloor,
            "{structure:?} subfloor flag"
        );
        assert_eq!(sites_at(&mut engine, 5, 6), 0, "{structure:?} site removed");
        for (item, full) in [(4u16, 20u16), (5, 20), (6, 5)] {
            let spent: u16 = structure_cost(structure)
                .iter()
                .filter(|(id, _)| *id == item)
                .map(|(_, n)| *n)
                .sum();
            assert_eq!(
                held(&engine, player, item),
                full - spent,
                "{structure:?} cost of item {item}"
            );
        }
    }
}

#[test]
fn a_built_machine_faces_away_from_its_builder() {
    use crate::game::construction::{SiteAction, Structure};
    use crate::game::heading::Heading;
    for builder in Heading::ALL {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        engine.ecs.entity_mut(player).insert(builder);
        let (x, y) = (
            (5 + i32::from(builder.dx())) as u16,
            (5 + i32::from(builder.dy())) as u16,
        );
        engine
            .tile_map_mut()
            .set_tile(x, y, TileKind::Floor)
            .unwrap();
        give(&mut engine, player, 6, 1);
        place_and_work_site(
            &mut engine,
            player,
            x,
            y,
            SiteAction::Build(Structure::Machine),
            20,
        );
        assert_eq!(engine.tile_map().tile(x, y), Some(TileKind::Machine));
        assert_eq!(
            engine.tile_map().heading(x, y),
            builder.opposite(),
            "built facing {builder:?}"
        );
    }
}

#[test]
fn a_built_wall_stores_no_heading() {
    use crate::game::construction::{SiteAction, Structure};
    use crate::game::heading::Heading;
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    // Facing south, a machine would face north; a wall has no heading.
    give(&mut engine, player, 4, 1);
    place_and_work_site(
        &mut engine,
        player,
        5,
        6,
        SiteAction::Build(Structure::Wall),
        20,
    );
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Wall));
    assert_eq!(engine.tile_map().heading(5, 6), Heading::S);
    assert!(engine.tile_map().headings().is_empty());
}

#[test]
fn deconstructing_a_machine_drops_its_heading() {
    use crate::game::construction::{SiteAction, Structure};
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    give(&mut engine, player, 6, 1);
    place_and_work_site(
        &mut engine,
        player,
        5,
        6,
        SiteAction::Build(Structure::Machine),
        20,
    );
    assert_eq!(
        engine.tile_map().headings().len(),
        1,
        "facing south builds a north machine"
    );
    place_and_work_site(&mut engine, player, 5, 6, SiteAction::Deconstruct, 20);
    assert!(engine.tile_map().headings().is_empty());
}

#[test]
fn place_site_ignored_when_action_not_valid_for_tile() {
    use crate::game::construction::{SiteAction, Structure};
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    give(&mut engine, player, 4, 5);
    // (5, 6) is Floor, and a Subfloor can only go on Ground or Space.
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Subfloor),
    });
    engine.tick();
    assert_eq!(sites_at(&mut engine, 5, 6), 0);
    assert_eq!(held(&engine, player, 4), 5, "nothing taken");
}

#[test]
fn place_site_ignored_when_a_site_already_exists() {
    use crate::game::construction::{SiteAction, Structure};
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    give(&mut engine, player, 4, 5);
    for _ in 0..2 {
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick();
    }
    assert_eq!(sites_at(&mut engine, 5, 6), 1);
    assert_eq!(held(&engine, player, 4), 4, "charged once");
}

#[test]
fn place_site_ignored_when_crew_or_reactor_on_tile() {
    use crate::game::construction::{SiteAction, Structure};
    for blocker in ["crew", "reactor"] {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        give(&mut engine, player, 4, 5);
        if blocker == "crew" {
            spawn_crew_at(&mut engine, 5, 6);
        } else {
            crate::game::spawn_with_id(
                &mut engine.ecs,
                (
                    Position::primary(5, 6),
                    crate::game::world::Decoration { kind: 1 },
                ),
            );
        }
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick();
        assert_eq!(sites_at(&mut engine, 5, 6), 0, "{blocker} blocks placement");
        assert_eq!(held(&engine, player, 4), 5, "{blocker}: nothing taken");
    }
}

#[test]
fn waiting_site_stays_at_full_progress() {
    use crate::game::construction::{SiteAction, Structure};
    let mut engine = GameEngine::new_with_test_room();
    plain_work(&mut engine);
    let player = engine.player().unwrap();
    give(&mut engine, player, 4, 1);
    spawn_crew_at(&mut engine, 4, 6);
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Wall),
    });
    engine.tick();
    engine.enqueue(PlayerCommand::Interact);
    for _ in 0..30 {
        // Keep the crew member standing on the site.
        engine
            .ecs
            .query::<(&mut Position, &Crew)>()
            .iter_mut(&mut engine.ecs)
            .for_each(|(mut pos, _)| *pos = Position::primary(5, 6));
        engine.tick();
    }
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Floor));
    assert_eq!(site_progress(&mut engine, 5, 6), Some(40 * WORK_PER_TICK));
}

#[test]
fn end_to_end_pickup_place_and_finish_wall() {
    use crate::game::construction::{SiteAction, Structure};
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    give(&mut engine, player, 4, 1); // Steel Sheet x1
                                     // Player faces down: the faced tile (5, 6) is Floor.
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Wall),
    });
    engine.tick();
    assert_eq!(sites_at(&mut engine, 5, 6), 1, "site placed");
    // Work on the site with E for enough ticks to finish it.
    engine.enqueue(PlayerCommand::Interact);
    for _ in 0..25 {
        engine.tick();
    }
    assert_eq!(
        engine.tile_map().tile(5, 6),
        Some(TileKind::Wall),
        "site finished into a Wall"
    );
    assert_eq!(sites_at(&mut engine, 5, 6), 0, "site removed on finish");
}

// --- Review additions for #132: tests for auto-start work on site placement ---

#[test]
fn place_site_starts_work_without_interact() {
    use crate::game::construction::{SiteAction, Structure};
    let mut engine = GameEngine::new_with_test_room();
    plain_work(&mut engine);
    let player = engine.player().unwrap();
    // Give the player a Steel Sheet (kind 4, count 1).
    give(&mut engine, player, 4, 1);
    // Player at (5,5) facing down, place Wall site at (5,6).
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Wall),
    });
    engine.tick();
    // Site placed and work auto-started (a tick's work on the placement tick).
    assert_eq!(site_progress(&mut engine, 5, 6), Some(2 * WORK_PER_TICK));
    assert!(engine.ecs.get::<WorkingOn>(player).is_some());
    // No Interact enqueued - just keep ticking.
    for _ in 0..19 {
        engine.tick();
    }
    // After 20 working ticks total (1 from placement + 19 more), wall is built.
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Wall));
    // WorkingOn removed on finish.
    assert!(engine.ecs.get::<WorkingOn>(player).is_none());
    // Verify no Interact was ever in the input buffer (it was never enqueued).
    // The test only enqueued PlaceSite, so this is implicit.
}

#[test]
fn face_away_stops_work_and_turning_back_does_not_resume() {
    use crate::game::construction::{SiteAction, Structure};
    let mut engine = GameEngine::new_with_test_room();
    plain_work(&mut engine);
    let player = engine.player().unwrap();
    give(&mut engine, player, 4, 1);
    // Player at (5,5) facing down: Wall site at (5,6), work auto-starts.
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Wall),
    });
    for _ in 0..5 {
        engine.tick();
    }
    assert_eq!(site_progress(&mut engine, 5, 6), Some(10 * WORK_PER_TICK));

    // Turning to the direction already faced keeps working.
    engine.enqueue(PlayerCommand::Face { dx: 0, dy: 1 });
    engine.tick();
    assert!(engine.ecs.get::<WorkingOn>(player).is_some());
    assert_eq!(site_progress(&mut engine, 5, 6), Some(12 * WORK_PER_TICK));

    // Turning away stops the work; the site keeps its progress.
    engine.enqueue(PlayerCommand::Face { dx: 1, dy: 0 });
    engine.tick();
    assert!(engine.ecs.get::<WorkingOn>(player).is_none());
    assert_eq!(site_progress(&mut engine, 5, 6), Some(12 * WORK_PER_TICK));

    // Turning back doesn't resume by itself...
    engine.enqueue(PlayerCommand::Face { dx: 0, dy: 1 });
    for _ in 0..3 {
        engine.tick();
    }
    assert!(engine.ecs.get::<WorkingOn>(player).is_none());
    assert_eq!(site_progress(&mut engine, 5, 6), Some(12 * WORK_PER_TICK));

    // ...E (Interact) does.
    engine.enqueue(PlayerCommand::Interact);
    engine.tick();
    assert!(engine.ecs.get::<WorkingOn>(player).is_some());
    assert_eq!(site_progress(&mut engine, 5, 6), Some(14 * WORK_PER_TICK));
}

#[test]
fn place_deconstruct_site_starts_work_without_interact() {
    use crate::game::construction::SiteAction;
    let mut engine = GameEngine::new_with_test_room();
    plain_work(&mut engine);
    let player = engine.player().unwrap();
    // Turn (5,6) into a Wall with subfloor so deconstruct gives Floor + refund.
    let _ = engine.tile_map_mut().set_subfloor(5, 6, true);
    let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
    // Place deconstruct site - no materials needed.
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Deconstruct,
    });
    engine.tick();
    // Site placed and work auto-started (a tick's work on the placement tick).
    assert_eq!(site_progress(&mut engine, 5, 6), Some(2 * WORK_PER_TICK));
    assert!(engine.ecs.get::<WorkingOn>(player).is_some());
    // No Interact enqueued - just keep ticking.
    for _ in 0..19 {
        engine.tick();
    }
    // After 20 working ticks total, deconstruct finishes.
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Floor));
    assert!(engine.tile_map().has_subfloor(5, 6), "subfloor kept");
    // WorkingOn removed on finish.
    assert!(engine.ecs.get::<WorkingOn>(player).is_none());
    // +1 Steel Sheet refunded.
    assert_eq!(held(&engine, player, 4), 1, "refunded 1 Steel Sheet");
}

#[test]
fn rejected_place_site_keeps_existing_work() {
    use crate::game::construction::{SiteAction, Structure};
    let mut engine = GameEngine::new_with_test_room();
    plain_work(&mut engine);
    let player = engine.player().unwrap();
    // Give Steel Sheet for the first Wall site.
    give(&mut engine, player, 4, 1);
    // Place Wall site at (5,6) and work 3 ticks (4 ticks of work: 1 placement + 3).
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Wall),
    });
    engine.tick(); // placement tick
    for _ in 0..3 {
        engine.tick(); // 3 work ticks
    }
    assert_eq!(site_progress(&mut engine, 5, 6), Some(8 * WORK_PER_TICK));
    assert!(engine.ecs.get::<WorkingOn>(player).is_some());
    // Now enqueue a failing PlaceSite (Build Machine with no Machine Parts).
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Machine),
    });
    engine.tick(); // placement fails, but existing work continues
                   // WorkingOn should still be at (5,6) (the Wall site).
    let working_on = engine.ecs.get::<WorkingOn>(player).expect("WorkingOn kept");
    assert_eq!(working_on.0.xy(), (5, 6));
    // Progress should have continued.
    assert_eq!(site_progress(&mut engine, 5, 6), Some(10 * WORK_PER_TICK));
    // No new Machine site should exist.
    assert_eq!(sites_at(&mut engine, 5, 6), 1); // Only the Wall site
                                                // Machine site not placed at all (invalid action for Floor anyway, but also rejected due to missing materials)
                                                // Verify by checking no site at another tile - actually Machine can't go on Floor either per site_options,
                                                // but the key assertion is the existing work wasn't disturbed.
}

#[test]
fn move_pauses_auto_work_and_e_resumes() {
    use crate::game::construction::{SiteAction, Structure};
    let mut engine = GameEngine::new_with_test_room();
    plain_work(&mut engine);
    let player = engine.player().unwrap();
    // Give Steel Sheet for Wall site.
    give(&mut engine, player, 4, 1);
    // Place Wall site at (5,6) - auto-starts work.
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Wall),
    });
    engine.tick(); // placement tick (work_system runs after place_site_system)
                   // Work 4 more ticks (total 5 working ticks: 1 auto + 4 explicit).
    for _ in 0..4 {
        engine.tick();
    }
    assert_eq!(site_progress(&mut engine, 5, 6), Some(10 * WORK_PER_TICK));
    // Move right (away from site) - this pauses work, keeps progress.
    engine.enqueue_move(MoveIntent::right());
    engine.tick();
    // WorkingOn removed, progress stays.
    assert!(engine.ecs.get::<WorkingOn>(player).is_none());
    assert_eq!(site_progress(&mut engine, 5, 6), Some(10 * WORK_PER_TICK));
    // Move back to (5,5) and face down toward the site.
    // (MoveIntent::left would set facing left; we need facing down.)
    if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
        pos.x = 5;
        pos.y = 5;
    }
    engine
        .ecs
        .entity_mut(player)
        .insert(crate::game::world::Heading::S);
    // Resume working with E (Interact).
    engine.enqueue(PlayerCommand::Interact);
    engine.tick(); // (Interact re-inserts WorkingOn, work_system increments)
                   // Work 14 more ticks (total working ticks = 5 + 1 + 14 = 20).
    for _ in 0..14 {
        engine.tick();
    }
    // Wall built after 20 working ticks total.
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Wall));
    assert!(engine.ecs.get::<WorkingOn>(player).is_none());
}

#[test]
fn something_on_another_grid_does_not_block_building_here() {
    let mut engine = GameEngine::new_with_test_room();
    let ship = add_second_grid(&mut engine);
    // A reactor on the ship at the same tile numbers as the faced tile.
    engine.ecs.spawn((
        Position::new(ship, 5, 6, 0),
        crate::game::world::Decoration { kind: 1 },
    ));
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Deconstruct,
    });
    engine.tick();
    let sites = engine.construction_sites();
    assert_eq!(sites.len(), 1, "the site is placed: {sites:?}");
    assert_eq!((sites[0].0, sites[0].1), (5, 6));
}

/// Items on a tile that finishes blocking (a closed door, a sealed
/// airlock, a wall) are pushed out; on one that does not (a machine)
/// they stay and share it.
#[test]
fn a_blocking_build_pushes_items_out_and_others_share_the_tile() {
    for (structure, pushed) in [
        (crate::game::construction::Structure::Door, true),
        (crate::game::construction::Structure::Airlock, true),
        (crate::game::construction::Structure::Wall, true),
        (crate::game::construction::Structure::Machine, false),
    ] {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        give(&mut engine, player, 4, 20);
        give(&mut engine, player, 5, 20);
        give(&mut engine, player, 6, 5);
        let item = engine.spawn_with_id((
            Position::primary(5, 6),
            crate::game::items::item_of_kind(1, 3),
        ));
        place_and_work_site(&mut engine, player, 5, 6, SiteAction::Build(structure), 20);
        let at = *engine.ecs.get::<Position>(item).unwrap();
        assert_eq!(at != Position::primary(5, 6), pushed, "{structure:?}");
        assert!(!engine.tile_map().is_blocked(at.x, at.y), "{structure:?}");
    }
}

/// The stacks of `item_type_id` lying on `at`, smallest first.
fn ground_stacks(engine: &mut GameEngine, at: Position, item_type_id: u16) -> Vec<u16> {
    let mut stacks: Vec<u16> = engine
        .ecs
        .query::<(&Position, &Item)>()
        .iter(&engine.ecs)
        .filter(|(p, i)| **p == at && i.item_type_id == item_type_id)
        .map(|(_, i)| i.stack_count)
        .collect();
    stacks.sort();
    stacks
}

#[test]
fn a_refund_past_max_stack_is_split_into_stacks() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    let pos = engine.player_position().unwrap();
    // 45 Steel Sheets (max_stack 20) to a stripped player: 20 and 20 in
    // the hands, 5 left on the ground.
    strip(&mut engine, player);
    refund_items(&mut engine.ecs, player, pos, &[(4.into(), 45)]);
    let mut in_hands: Vec<u16> = crate::game::equipment::carried(&engine.ecs, player)
        .iter()
        .filter_map(|c| engine.ecs.get::<Item>(c.item))
        .map(|i| i.stack_count)
        .collect();
    in_hands.sort();
    assert_eq!(in_hands, vec![20, 20]);
    assert_eq!(ground_stacks(&mut engine, pos, 4), vec![5]);
    // With no room at all, the ground gets three stacks more.
    fill_hands(&mut engine, player);
    let before = ground_stacks(&mut engine, pos, 4);
    refund_items(&mut engine.ecs, player, pos, &[(4.into(), 45)]);
    let after = ground_stacks(&mut engine, pos, 4);
    assert_eq!((before.len(), after.len()), (1, 4));
    let mut new: Vec<u16> = after;
    new.remove(new.iter().position(|&n| n == 5).unwrap());
    assert_eq!(new, vec![5, 20, 20]);
}

#[test]
fn a_refund_to_a_player_without_equipment_lands_on_its_tile() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    let pos = engine.player_position().unwrap();
    engine
        .ecs
        .entity_mut(player)
        .remove::<crate::game::equipment::Equipment>();
    refund_items(
        &mut engine.ecs,
        player,
        pos,
        &[(4.into(), 2), (6.into(), 1)],
    );
    assert_eq!(ground_stacks(&mut engine, pos, 4), vec![2]);
    assert_eq!(ground_stacks(&mut engine, pos, 6), vec![1]);
}

/// A cable is laid on bare subfloor, covered by a floor (which keeps it),
/// bared again when the floor comes up, and taken up for its coil.
#[test]
fn a_cable_is_laid_covered_bared_and_taken_up() {
    use crate::game::construction::{SiteAction, Structure};
    let mut engine = GameEngine::new_with_test_room();
    plain_work(&mut engine);
    let player = engine.player().unwrap();
    engine
        .tile_map_mut()
        .set_tile(5, 6, TileKind::Subfloor)
        .unwrap();
    engine.tile_map_mut().set_subfloor(5, 6, true).unwrap();
    strip(&mut engine, player);
    give(&mut engine, player, 5, 1);
    give(&mut engine, player, 4, 1);

    let cable = crate::game::world::SubfloorKind::Cable;
    place_and_work_site(&mut engine, player, 5, 6, SiteAction::Lay(cable), 20);
    assert!(engine.tile_map().laid(5, 6).contains(cable), "laid");
    assert_eq!(held(&engine, player, 5), 0, "the coil went into it");
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Subfloor));

    let floor = SiteAction::Build(Structure::Floor);
    place_and_work_site(&mut engine, player, 5, 6, floor, 20);
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Floor));
    assert!(
        engine.tile_map().laid(5, 6).contains(cable),
        "under the plate"
    );

    place_and_work_site(&mut engine, player, 5, 6, SiteAction::Deconstruct, 20);
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Subfloor));
    assert!(engine.tile_map().laid(5, 6).contains(cable), "bared");

    place_and_work_site(&mut engine, player, 5, 6, SiteAction::TakeUp(cable), 20);
    assert!(engine.tile_map().laid(5, 6).is_empty(), "taken up");
    assert_eq!(held(&engine, player, 5), 1, "the coil came back");
}

/// A reinforced window is built, looked at and taken down under its own
/// name and cost, through real ticks.
#[test]
fn a_reinforced_window_is_built_named_and_refunded() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    let id = crate::game::defs::MaterialId(1);
    give(&mut engine, player, 4, 4);
    place_and_work_site(&mut engine, player, 5, 6, SiteAction::BuildMaterial(id), 20);
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Window));
    assert_eq!(engine.tile_map().material(5, 6), Some(id));
    assert_eq!(held(&engine, player, 4), 0, "it cost four sheets");
    let look = engine.look_at(5, 6).expect("on the map");
    assert_eq!(look.tile_name, "Reinforced window");
    place_and_work_site(&mut engine, player, 5, 6, SiteAction::Deconstruct, 20);
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Floor));
    assert_eq!(held(&engine, player, 4), 4);
}

/// A broken window is mended through real ticks: it costs steel, blocks
/// again, and waits for whoever stands in it.
#[test]
fn a_broken_window_is_repaired_into_a_whole_one() {
    use crate::game::repair::Repair;
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    let map = engine.tile_map_mut();
    map.set_tile(5, 6, TileKind::Window).unwrap();
    map.wreck_tile(5, 6, TileKind::BrokenWindow).unwrap();
    let repair = Repair::needed_at(Defs::builtin(), engine.tile_map(), 5, 6).unwrap();
    // Without the steel nothing starts.
    let action = SiteAction::Repair(repair);
    engine.enqueue(PlayerCommand::PlaceSite { action });
    engine.tick();
    assert!(engine.ecs.get::<WorkingOn>(player).is_none());
    give(&mut engine, player, 4, 3);
    place_and_work_site(&mut engine, player, 5, 6, action, 5);
    let there = Position::primary(5, 6);
    let crew = (crate::game::test_room::Crew, there);
    let crew = crate::game::spawn_with_id(&mut engine.ecs, crew);
    for _ in 0..30 {
        engine.tick();
    }
    let top = engine.tile_map().tile(5, 6);
    assert_eq!(top, Some(TileKind::BrokenWindow), "someone stands in it");
    *engine.ecs.get_mut::<Position>(crew).unwrap() = Position::primary(1, 1);
    engine.tick();
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Window));
    assert!(engine.tile_map().is_blocked(5, 6));
    assert_eq!(held(&engine, player, 4), 1, "two sheets went in");
    assert_eq!(
        Repair::needed_at(Defs::builtin(), engine.tile_map(), 5, 6),
        None
    );
}

/// Cancelling gives back what was paid, whatever happened to the wall since.
#[test]
fn a_cancelled_repair_gives_its_cost_back() {
    use crate::game::repair::Repair;
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    let map = engine.tile_map_mut();
    map.set_tile(5, 6, TileKind::Door).unwrap();
    map.set_damage(5, 6, 10).unwrap();
    let repair = Repair::needed_at(Defs::builtin(), engine.tile_map(), 5, 6).unwrap();
    give(&mut engine, player, 4, 2);
    place_and_work_site(&mut engine, player, 5, 6, SiteAction::Repair(repair), 3);
    assert_eq!(held(&engine, player, 4), 1);
    engine.tile_map_mut().set_damage(5, 6, 200).unwrap();
    engine.enqueue(PlayerCommand::CancelSite);
    engine.tick();
    assert_eq!(held(&engine, player, 4), 2);
    assert_eq!(engine.tile_map().damage(5, 6), 200, "still damaged");
}

/// A wall site at (5, 6), worked on by someone at `(x, y)` facing `heading`.
fn work_on_wall(engine: &mut GameEngine, (x, y): (u16, u16), heading: Heading) -> Entity {
    spawn_crew_at(engine, x, y);
    let who = crew_entity_at(engine, x, y).unwrap();
    let site = WorkingOn(Position::primary(5, 6));
    engine.ecs.entity_mut(who).insert((heading, site));
    who
}

fn wall_site(engine: &mut GameEngine) {
    use crate::game::construction::Structure;
    let site = ConstructionSite {
        action: SiteAction::Build(Structure::Wall),
        progress: 0,
    };
    engine.spawn_with_id((Position::primary(5, 6), site));
}

/// Ticks until the wall at (5, 6) stands.
fn ticks_to_wall(engine: &mut GameEngine) -> u16 {
    for tick in 1..=100 {
        engine.tick();
        if engine.tile_map().tile(5, 6) == Some(TileKind::Wall) {
            return tick;
        }
    }
    panic!("never built");
}

#[test]
fn the_possessed_work_twice_as_fast_and_work_adds_up() {
    let start = || {
        let mut engine = engine_with_test_room();
        plain_work(&mut engine);
        engine.release_player();
        wall_site(&mut engine);
        let who = work_on_wall(&mut engine, (4, 6), Heading::E);
        (engine, who)
    };
    let (mut alone, _) = start();
    assert_eq!(ticks_to_wall(&mut alone), 40);

    let (mut possessed, who) = start();
    possessed.set_player(who);
    assert_eq!(ticks_to_wall(&mut possessed), 20);

    let (mut two, _) = start();
    work_on_wall(&mut two, (6, 6), Heading::W);
    assert_eq!(ticks_to_wall(&mut two), 20);
}

#[test]
fn a_wall_waits_for_the_possessed_to_step_off_it() {
    let mut engine = engine_with_test_room();
    plain_work(&mut engine);
    let player = engine.player().unwrap();
    engine
        .ecs
        .entity_mut(player)
        .insert(Position::primary(5, 6));
    wall_site(&mut engine);
    work_on_wall(&mut engine, (4, 6), Heading::E);
    for _ in 0..60 {
        engine.tick();
    }
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Floor));
    engine
        .ecs
        .entity_mut(player)
        .insert(Position::primary(5, 8));
    assert_eq!(ticks_to_wall(&mut engine), 1);
}

/// A 2x2 reactor whose tiles the player faces (5, 6) and the one beside it
/// (6, 6) are both on.
fn reactor_in_front(engine: &mut GameEngine) {
    crate::game::spawn_with_id(
        &mut engine.ecs,
        (
            Position::primary(5, 7),
            crate::game::world::Decoration { kind: 1 },
        ),
    );
}

#[test]
fn an_object_takes_one_deconstruct_site_whichever_tile_it_is_on() {
    use crate::game::construction::{ConstructionSite, SiteAction};
    let mut engine = GameEngine::new_with_test_room();
    reactor_in_front(&mut engine);
    crate::game::spawn_with_id(
        &mut engine.ecs,
        (
            Position::primary(6, 6),
            ConstructionSite {
                action: SiteAction::Deconstruct,
                progress: 0,
            },
        ),
    );
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Deconstruct,
    });
    engine.tick();
    assert_eq!(sites_at(&mut engine, 5, 6), 0, "the reactor has its site");
}

#[test]
fn a_reactor_taken_down_leaves_its_floor() {
    use crate::game::construction::SiteAction;
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    reactor_in_front(&mut engine);
    let floor = engine.tile_map().tile(5, 6);
    place_and_work_site(&mut engine, player, 5, 6, SiteAction::Deconstruct, 25);
    assert!(crate::game::objects::object_at(&engine.ecs, Position::primary(5, 6)).is_none());
    assert_eq!(engine.tile_map().tile(5, 6), floor);
    assert_eq!(sites_at(&mut engine, 5, 6) + sites_at(&mut engine, 6, 6), 0);
}

#[test]
fn a_slanted_wall_is_built_slanted_and_takes_no_light_on_its_slope() {
    use crate::game::world::{FixtureKind, ShapeForm, TileShape};
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    give(&mut engine, player, 4, 1);
    // Solid to the south and the west, open to the north and the east.
    let shape = TileShape::new(ShapeForm::Slant, 0, false);
    let wall = SiteAction::Build(Structure::Wall);
    let action = wall.in_shape(engine.defs(), Some(shape));
    engine.enqueue(PlayerCommand::PlaceSite { action });
    engine.tick();
    engine.enqueue(PlayerCommand::Interact);
    for _ in 0..25 {
        engine.tick();
    }
    let map = engine.tile_map();
    assert_eq!(map.tile(5, 6), Some(TileKind::Wall));
    assert_eq!(map.shape(5, 6), Some(shape));
    let hangs =
        |at| crate::game::fixtures::can_hang(engine.defs(), map, FixtureKind::WALL_LIGHT, at);
    assert!(!hangs((5, 5, Heading::S)), "over the slope");
    assert!(hangs((5, 7, Heading::N)), "on its whole side");
}
