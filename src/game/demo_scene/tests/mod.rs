//! Unit tests for the demo scene.

use super::*;
use crate::game::{Crew, Heading, Player};

mod assistant;
mod derelict;
mod fittings;
mod medbay;
mod morgue;
mod pier;
mod power;
use crate::game::world::{TileKind, Underlay};
use crate::game::TileState;
use crate::game::{engine::NextPersistId, Item};
use crate::game::{routine::validate_routines, GameEngine, PlayerCommand};

#[test]
fn demo_scene_spawns_player_at_center() {
    let mut world = World::new();
    world.insert_resource(NextPersistId(1));
    let demo = setup_demo_scene(&mut world);
    let pos = world.get::<Position>(demo.player).expect("player position");
    assert_eq!(*pos, Position::primary(90, 90)); // DEMO_ROOM_WIDTH/2 = 90
    assert!(world.get::<Player>(demo.player).is_some());
}

#[test]
fn demo_scene_spawns_entities() {
    let mut world = World::new();
    world.insert_resource(NextPersistId(1));
    let demo = setup_demo_scene(&mut world);
    // 1 Player (an Assistant) + 5 more Crew + 21 Items + 1 Reactor = 28 total (the storage
    // room's rations and batteries go into its units later:
    // `storage.rs`).
    assert_eq!(demo.entities.len(), 7 + LYING.len());

    // Verify exactly one Player
    let player_count = demo
        .entities
        .iter()
        .filter(|e| world.get::<Player>(**e).is_some())
        .count();
    assert_eq!(player_count, 1);

    // Verify 6 Crew, the player one of them
    let crew_count = demo
        .entities
        .iter()
        .filter(|e| world.get::<Crew>(**e).is_some())
        .count();
    assert_eq!(crew_count, 6);

    // Verify the items
    let item_count = demo
        .entities
        .iter()
        .filter(|e| world.get::<Item>(**e).is_some())
        .count();
    assert_eq!(item_count, LYING.len());
}

#[test]
fn demo_scene_items_have_correct_kinds_and_counts() {
    let mut world = World::new();
    world.insert_resource(NextPersistId(1));
    let demo = setup_demo_scene(&mut world);

    // Check item kinds and counts at specific positions
    let mut items: Vec<_> = demo
        .entities
        .iter()
        .filter_map(|e| {
            world
                .get::<Item>(*e)
                .map(|i| (i.item_type_id, i.stack_count))
        })
        .collect();

    // Sort by type_id then stack_count for deterministic comparison
    items.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

    let mut expected: Vec<_> = LYING.iter().map(|&(_, _, kind, n)| (kind, n)).collect();
    expected.sort_unstable();

    assert_eq!(items, expected);
}

#[test]
fn demo_underlay_is_space() {
    let engine = GameEngine::new_demo_scene();
    assert_eq!(engine.tile_map().underlay(), Underlay::Space);
}

#[test]
fn demo_tiles_outside_hull_are_space_without_subfloor() {
    let engine = GameEngine::new_demo_scene();
    let tm = engine.tile_map();
    for (x, y) in [(10, 10), (143, 90), (117, 94), (61, 90)] {
        assert_eq!(
            tm.tile(x, y),
            Some(TileKind::Space),
            "({x}, {y}) should be Space"
        );
        assert!(!tm.has_subfloor(x, y), "({x}, {y}) should have no subfloor");
    }
}

#[test]
fn demo_hull_tiles_have_subfloor() {
    let engine = GameEngine::new_demo_scene();
    let tm = engine.tile_map();
    assert_eq!(tm.tile(64, 78), Some(TileKind::Wall));
    assert!(
        tm.has_subfloor(64, 78),
        "(64, 78) hull wall should have subfloor"
    );
    assert_eq!(tm.tile(78, 98), Some(TileKind::Floor));
    assert!(
        tm.has_subfloor(78, 98),
        "(78, 98) floor should have subfloor"
    );
}

#[test]
fn demo_no_entity_on_space_tile() {
    let engine = GameEngine::new_demo_scene();
    let state = engine.sim_state();
    for entity in &state.entities {
        if let Some((grid, x, y, z)) = entity.position() {
            let tm = &engine
                .grids()
                .get(crate::game::GridId(grid))
                .and_then(|g| g.level(z))
                .expect("entity level exists")
                .tile_map;
            assert_ne!(
                tm.tile(x, y),
                Some(TileKind::Space),
                "entity id {} at ({}, {}) must not stand on a Space tile",
                entity.id,
                x,
                y
            );
        }
    }
}

#[test]
fn demo_validate_demo_routines_passes() {
    let engine = GameEngine::new_demo_scene();
    assert!(
        validate_routines(
            engine.grids(),
            engine.defs(),
            crate::game::routine::Station::Small
        ),
        "demo routines must validate"
    );
}

#[test]
fn demo_shuttle_starts_docked_with_air_and_power() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    assert_eq!(
        engine.grids().len(),
        4,
        "station, shuttle, outpost and derelict; the asteroids come with a ship"
    );
    let ship = engine.grids().get(crate::game::GridId(1)).expect("shuttle");
    assert!(!ship.anchored);
    assert_eq!(ship.transform, SHUTTLE_TRANSFORM);
    assert_eq!(
        ship.level(0).unwrap().tile_map.tile(2, 8),
        Some(TileKind::Airlock)
    );
    assert_eq!(
        ship.level(0)
            .unwrap()
            .tile_map
            .tile(SHUTTLE_HELM.0, SHUTTLE_HELM.1),
        Some(TileKind::Helm)
    );
    let link = engine.grids().docks.parent_link(ship.id).expect("docked");
    assert_eq!(link.parent.grid, crate::game::GridId::PRIMARY);
    assert_eq!(
        (link.parent.tile, link.child.tile),
        (STATION_PORT, SHUTTLE_PORT)
    );
    // The cockpit's and the cabin's wall lights are on the reactor's
    // network and powered.
    let power = &ship.level(0).unwrap().power;
    assert!(power.fixture_powered(4, 3, crate::game::world::Heading::N));
    assert!(power.fixture_powered(6, 11, crate::game::world::Heading::S));
    assert!(
        ship.level(0).unwrap().light.light(7, 6).level > 0,
        "the cabin is lit"
    );
    // The cabin holds air.
    assert!(ship.level(0).unwrap().atmos.mix(7, 6).pressure_pa() > 90_000);
}

/// Put the player on `pos`, facing `facing`.
fn place_player(engine: &mut GameEngine, pos: Position, facing: Heading) {
    let player = engine.player().expect("player");
    engine.ecs.entity_mut(player).insert((pos, facing));
}

/// The player's `command`, once the wait after their last step (crew
/// pace) is over.
fn step(engine: &mut GameEngine, command: PlayerCommand) {
    let player = engine.player().expect("player");
    for _ in 0..10 {
        let waiting = engine
            .ecs
            .get::<crate::game::world::StepCooldown>(player)
            .is_some_and(|c| c.0 > 0);
        if !waiting {
            break;
        }
        engine.tick();
    }
    engine.enqueue(command);
    engine.tick();
}

fn east() -> PlayerCommand {
    PlayerCommand::Move(crate::game::MoveIntent::right())
}

fn west() -> PlayerCommand {
    PlayerCommand::Move(crate::game::MoveIntent::left())
}

#[test]
fn the_player_walks_through_the_dock_both_ways() {
    let mut engine = GameEngine::new_demo_scene();
    let ship = crate::game::GridId(1);
    let station = crate::game::GridId::PRIMARY;
    place_player(
        &mut engine,
        Position::new(station, STATION_PORT.0 - 1, STATION_PORT.1, 0),
        Heading::E,
    );
    // Both ports start sealed.
    step(&mut engine, east());
    assert_eq!(
        engine.player_position().unwrap(),
        Position::new(station, STATION_PORT.0 - 1, STATION_PORT.1, 0)
    );
    step(&mut engine, PlayerCommand::Interact); // unseal the station port
    step(&mut engine, east());
    assert_eq!(
        engine.player_position().unwrap(),
        Position::new(station, STATION_PORT.0, STATION_PORT.1, 0)
    );
    // Heading out of the station port, E works the ship's port across.
    step(&mut engine, PlayerCommand::Interact);
    let ship_port = engine
        .grids()
        .get(ship)
        .unwrap()
        .level(0)
        .unwrap()
        .tile_map
        .state(2, 8);
    assert_eq!(ship_port, Some(TileState::Airlock { sealed: false }));
    step(&mut engine, east());
    assert_eq!(
        engine.player_position().unwrap(),
        Position::new(ship, 2, 8, 0)
    );
    assert_eq!(engine.player_facing(), Some(Heading::E));
    step(&mut engine, east());
    assert_eq!(
        engine.player_position().unwrap(),
        Position::new(ship, 3, 8, 0)
    );
    // And back.
    step(&mut engine, west());
    step(&mut engine, west());
    assert_eq!(
        engine.player_position().unwrap(),
        Position::new(station, STATION_PORT.0, STATION_PORT.1, 0)
    );
}

#[test]
fn air_crosses_an_open_dock_and_does_not_leak() {
    let mut engine = GameEngine::new_demo_scene();
    let ship = crate::game::GridId(1);
    for (g, (x, y)) in [
        (crate::game::GridId::PRIMARY, STATION_PORT),
        (ship, SHUTTLE_PORT),
    ] {
        let map = &mut engine
            .grids_mut()
            .get_mut(g)
            .unwrap()
            .level_mut(0)
            .unwrap()
            .tile_map;
        let _ = map.set_state(x, y, TileState::Airlock { sealed: false });
    }
    // Empty the ship's cabin: station air flows in through the ports.
    let empty = crate::game::atmosphere::GasMix::empty();
    {
        let s = engine.grids_mut().get_mut(ship).unwrap();
        for y in 0..SHUTTLE_HEIGHT {
            for x in 0..SHUTTLE_WIDTH {
                let _ = s.level_mut(0).unwrap().atmos.set_mix(x, y, empty);
            }
        }
    }
    // The derelict's breached store leaks by design: not counted.
    let derelict = derelict::derelict(&engine);
    let total = |engine: &GameEngine| -> u64 {
        engine
            .grids()
            .iter()
            .filter(|g| g.id != derelict)
            .map(|g| {
                // Nitrogen: breathing and life support make and take only
                // the others. Every level: air moves between them too.
                let n2 = crate::game::atmosphere::Gas::N2.index();
                let levels = g.levels.iter();
                levels
                    .flat_map(|(_, l)| &l.atmos.amounts[n2])
                    .map(|&n| u64::from(n))
                    .sum::<u64>()
            })
            .sum()
    };
    // Nothing moves the air but itself: the air supplies would make more.
    // The suit room's vent and pump go by their wire only when it changes.
    for grid in engine.grids_mut().iter_mut() {
        for (_, level) in grid.levels.iter_mut() {
            let map = &mut level.tile_map;
            let (w, h) = (map.width(), map.height());
            for (x, y) in (0..w).flat_map(|x| (0..h).map(move |y| (x, y))) {
                let kind = map.tile(x, y).unwrap();
                if crate::game::pipes::MOVERS.contains(&kind) {
                    let off = crate::game::world::TileState::Machine { on: false };
                    map.set_state(x, y, off).unwrap();
                }
            }
        }
    }
    let before = total(&engine);
    for _ in 0..200 {
        engine.tick();
    }
    // The port's chamber: the door to the cabin is shut.
    let chamber = engine
        .grids()
        .get(ship)
        .unwrap()
        .level(0)
        .unwrap()
        .atmos
        .mix(3, 8)
        .total();
    assert!(chamber > 0, "air reached the ship");
    // Nothing leaked out of the open station port into space.
    assert_eq!(total(&engine), before);
}

#[test]
fn a_cable_at_each_port_joins_the_power_networks() {
    let mut engine = GameEngine::new_demo_scene();
    let station = crate::game::GridId::PRIMARY;
    // A lamp on the station by its port, wired only to the port.
    {
        let map = &mut engine
            .grids_mut()
            .get_mut(station)
            .unwrap()
            .level_mut(0)
            .unwrap()
            .tile_map;
        let _ = map.lay(
            STATION_PORT.0 - 1,
            90,
            crate::game::world::SubfloorKind::Cable,
        );
        let _ = map.set_tile(STATION_PORT.0 - 1, 89, TileKind::Lamp);
    }
    engine.tick();
    let station_power = &engine.grids().get(station).unwrap().level(0).unwrap().power;
    assert!(
        station_power.powered.contains(&(STATION_PORT.0 - 1, 89)),
        "fed by the shuttle's reactor"
    );
    // Undocked, the lamp has no supply.
    take_the_helm(&mut engine);
    step(&mut engine, PlayerCommand::Undock);
    assert_eq!(engine.take_notice(), Some("Undocked"));
    let station_power = &engine.grids().get(station).unwrap().level(0).unwrap().power;
    assert!(!station_power.powered.contains(&(STATION_PORT.0 - 1, 89)));
}

/// Items in a port don't keep it from undocking: the port seals and
/// pushes them out.
#[test]
fn undocking_pushes_items_out_of_the_port() {
    let mut engine = GameEngine::new_demo_scene();
    let ship = crate::game::GridId(1);
    let (px, py) = SHUTTLE_PORT;
    let port = Position::new(ship, px, py, 0);
    let item = engine.spawn_with_id((port, crate::game::items::item_of_kind(1, 3)));
    take_the_helm(&mut engine);
    step(&mut engine, PlayerCommand::Undock);
    assert_eq!(engine.take_notice(), Some("Undocked"));
    let at = *engine.ecs.get::<Position>(item).unwrap();
    assert_ne!(at, port, "pushed out of the sealed port");
    let map = &engine.grids().get(ship).unwrap().level(0).unwrap().tile_map;
    assert!(!map.is_blocked(at.x, at.y));
}

/// A port taken down while docked takes the link with it: nobody can
/// step across from the floor left behind.
#[test]
fn deconstructing_a_docked_port_drops_the_link() {
    let mut engine = GameEngine::new_demo_scene();
    assert_eq!(engine.grids().docks.links().len(), 1);
    let (px, py) = STATION_PORT;
    engine
        .tile_map_mut()
        .set_tile(px, py, TileKind::Floor)
        .unwrap();
    engine.tick();
    assert!(engine.grids().docks.links().is_empty());
    let floor = Position::primary(px, py);
    assert_eq!(engine.grids().docks.step_across(floor, (1, 0)), None);
}

/// Put the player at the shuttle's helm and take it.
fn take_the_helm(engine: &mut GameEngine) {
    let ship = crate::game::GridId(1);
    let (hx, hy) = SHUTTLE_HELM;
    place_player(engine, Position::new(ship, hx, hy + 1, 0), Heading::N);
    step(engine, PlayerCommand::Interact);
    assert_eq!(engine.take_notice(), Some("At the helm"));
}

#[test]
fn undock_and_dock_again_from_the_helm() {
    let mut engine = GameEngine::new_demo_scene();
    let ship = crate::game::GridId(1);
    // Away from the helm, the helm commands are refused.
    place_player(&mut engine, Position::new(ship, 7, 6, 0), Heading::E);
    step(&mut engine, PlayerCommand::Undock);
    assert_eq!(engine.take_notice(), Some("Take the helm first"));
    assert!(engine.grids().docks.parent_link(ship).is_some());
    take_the_helm(&mut engine);
    assert!(engine.piloted_grid_docked());
    // Someone in the port keeps it from undocking.
    let crew = crate::game::test_support::station_crew(&engine)[0];
    let (px, py) = SHUTTLE_PORT;
    engine.ecs.entity_mut(crew).insert((
        Position::new(ship, px, py, 0),
        crate::game::world::Path(vec![]),
    ));
    step(&mut engine, PlayerCommand::Undock);
    assert_eq!(engine.take_notice(), Some("The port is not clear"));
    engine
        .ecs
        .entity_mut(crew)
        .insert(Position::new(ship, 7, 10, 0));
    step(&mut engine, PlayerCommand::Undock);
    assert_eq!(engine.take_notice(), Some("Undocked"));
    assert!(engine.grids().docks.links().is_empty());
    // The shuttle has not moved, so it is still in range.
    assert_eq!(engine.dock_check(), Ok(()));
    step(&mut engine, PlayerCommand::Dock);
    assert_eq!(engine.take_notice(), Some("Docked"));
    assert!(engine.grids().docks.parent_link(ship).is_some());
    // Fly away and the station port is out of range.
    step(&mut engine, PlayerCommand::Undock);
    step(
        &mut engine,
        PlayerCommand::Helm {
            forward: 0,
            strafe: 1,
            turn: 0,
        },
    );
    for _ in 0..20 {
        engine.tick();
    }
    assert_eq!(engine.dock_check(), Err("No free port in range"));
    step(&mut engine, PlayerCommand::Dock);
    assert_eq!(engine.take_notice(), Some("No free port in range"));
    // Fly back and dock again.
    step(
        &mut engine,
        PlayerCommand::Helm {
            forward: 0,
            strafe: -1,
            turn: 0,
        },
    );
    for _ in 0..20 {
        engine.tick();
    }
    step(
        &mut engine,
        PlayerCommand::Helm {
            forward: 0,
            strafe: 0,
            turn: 0,
        },
    );
    step(&mut engine, PlayerCommand::Dock);
    assert_eq!(engine.take_notice(), Some("Docked"));
    let shuttle = engine.grids().get(ship).unwrap();
    assert_eq!(shuttle.transform, SHUTTLE_TRANSFORM);
}

#[test]
fn crew_on_the_shuttle_walk_home_across_the_dock() {
    let mut engine = GameEngine::new_demo_scene();
    let ship = crate::game::GridId(1);
    for (g, (x, y)) in [
        (crate::game::GridId::PRIMARY, STATION_PORT),
        (ship, SHUTTLE_PORT),
    ] {
        let map = &mut engine
            .grids_mut()
            .get_mut(g)
            .unwrap()
            .level_mut(0)
            .unwrap()
            .tile_map;
        let _ = map.set_state(x, y, TileState::Airlock { sealed: false });
    }
    let crew = crate::game::test_support::station_crew(&engine)[0];
    engine.ecs.entity_mut(crew).insert((
        Position::new(ship, 7, 6, 0),
        crate::game::world::Path(vec![]),
    ));
    let mut crossed = false;
    for _ in 0..600 {
        engine.tick();
        if engine.ecs.get::<Position>(crew).unwrap().grid == crate::game::GridId::PRIMARY {
            crossed = true;
            break;
        }
    }
    assert!(crossed, "the crew member walked back onto the station");
}

#[test]
fn saves_keep_the_dock() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(loaded.grids().docks.links(), engine.grids().docks.links());
    loaded.tick();
    engine.tick();
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

#[test]
fn debug_boarding_moves_the_player_between_grids() {
    let mut engine = GameEngine::new_demo_scene();
    engine.enqueue(PlayerCommand::DebugBoardNextGrid);
    engine.tick();
    let on_ship = engine.player_position().expect("player");
    assert_eq!(on_ship.grid, crate::game::GridId(1));
    assert_eq!(on_ship.xy(), (7, 10), "the shuttle's centre tile");
    assert_eq!(engine.view_grid().id, crate::game::GridId(1));
    // The player walks on the shuttle's tiles now.
    engine.enqueue(PlayerCommand::Move(crate::game::MoveIntent::right()));
    engine.tick();
    assert_eq!(engine.player_position().unwrap().xy(), (8, 10));
    // Then the outpost, on its base level (0)...
    engine.enqueue(PlayerCommand::DebugBoardNextGrid);
    engine.tick();
    let on_outpost = engine.player_position().unwrap();
    assert_eq!((on_outpost.grid, on_outpost.z), (crate::game::GridId(2), 0));
    // ...then the derelict...
    engine.enqueue(PlayerCommand::DebugBoardNextGrid);
    engine.tick();
    assert_eq!(
        engine.player_position().unwrap().grid,
        derelict::derelict(&engine)
    );
    // ...and boarding again passes the asteroids, where there is nowhere to
    // stand, and wraps round to the station.
    engine.enqueue(PlayerCommand::DebugBoardNextGrid);
    engine.tick();
    let back = engine.player_position().unwrap();
    assert_eq!(back.grid, crate::game::GridId::PRIMARY);
    // Saves keep the command and the player's grid.
    engine.enqueue(PlayerCommand::DebugBoardNextGrid);
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    loaded.tick();
    engine.tick();
    assert_eq!(loaded.player_position(), engine.player_position());
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

#[test]
fn every_starting_pile_and_storage_unit_is_on_a_stockpile_that_suits_it() {
    use crate::game::equipment::{Contents, StorageUnit};
    use crate::game::read;
    use crate::game::storage::stockpile::{filter_at, zones};
    let engine = crate::game::GameEngine::new_demo_scene();
    let (grids, defs) = (engine.grids(), engine.defs());
    let ours = |p: &Position| grids.get(p.grid).unwrap().owner.is_player();
    let kind = |e| engine.ecs.get::<Item>(e).unwrap().item_type_id;
    let filter =
        |p: &Position| filter_at(grids, *p).unwrap_or_else(|| panic!("{p:?}: no stockpile"));
    let mut piles = 0;
    for (e, item) in read::with::<Item>(&engine.ecs) {
        if let Some(at) = e.get::<Position>().filter(|p| ours(p)) {
            assert!(
                defs.stockpile_takes(filter(at), item.item_type_id),
                "{at:?}"
            );
            piles += 1;
        }
    }
    assert_eq!(piles, LYING.len() + LYING_ON_SHUTTLE.len());
    let mut units = 0;
    for (e, unit) in read::with::<StorageUnit>(&engine.ecs) {
        let at = e.get::<Position>().unwrap();
        if unit.kind == TileKind::Locker {
            let stocked = STOCK.iter().any(|s| at == &Position::primary(s.0, s.1));
            let empty = e.get::<Contents>().is_none();
            assert_eq!(empty, !stocked, "{at:?}: only the bridge's hold anything");
        }
        // A recharger only holds what it charges: nothing is kept in it.
        if !ours(at) || unit.kind != TileKind::Storage {
            continue;
        }
        let takes = filter(at);
        let held = e.get::<Contents>().map_or(&[][..], |c| &c.0);
        let suits = held.iter().any(|&i| defs.stockpile_takes(takes, kind(i)));
        assert!(held.is_empty() || suits, "{at:?}: {takes:?}");
        units += 1;
    }
    assert_eq!(units, 20 + 3 + 4 + 5 + 5 + 3);
    // Crew have nothing to tidy when the game starts.
    assert!(crate::game::jobs::tidy::untidy(&engine.ecs, grids).is_empty());
    assert!(zones(grids).iter().all(|(p, _)| ours(p)));
}
