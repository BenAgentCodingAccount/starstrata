//! Unit tests for saving and loading the simulation.

use super::*;
use crate::game::construction::SiteAction;
use crate::game::state::ComponentRecord;
use crate::game::test_support::*;
use crate::game::world::{PersistId, Position};
use crate::game::world::{PlayerCommand, TileState};

#[test]
fn from_sim_state_restores_layers_on_a_map_over_65535_tiles() {
    // 300 x 300 = 90000 tiles: indexes past u16::MAX must not wrap.
    let engine = GameEngine::new_with_test_room();
    let mut state = engine.sim_state();
    let grid = &mut state.grids[0].levels[0];
    grid.map_width = 300;
    grid.map_height = 300;
    grid.tiles = vec![1; 300 * 300];
    grid.subfloor = vec![false; 300 * 300];
    grid.laid = vec![0; 300 * 300];
    // A whole new map: air to fit it, and none of the old map's states.
    for gas in &mut grid.atmos_amounts {
        *gas = vec![0; 300 * 300];
    }
    grid.atmos_temperatures = vec![0; 300 * 300];
    grid.atmos_energy = vec![0; 300 * 300];
    grid.tile_states.clear();
    grid.tile_headings.clear();
    grid.tile_overrides.clear();
    grid.underlay = 1;
    let last = 300 * 300 - 1;
    grid.tiles[last] = 8; // Space at (299, 299)
    grid.subfloor[last - 1] = true; // subfloor at (298, 299)
    let restored = GameEngine::from_sim_state(&state).unwrap();
    let tm = restored.tile_map();
    assert_eq!(tm.underlay(), crate::game::world::Underlay::Space);
    assert_eq!(tm.tile(299, 299), Some(TileKind::Space));
    assert!(tm.has_subfloor(298, 299));
    assert!(!tm.has_subfloor(299, 299));
    assert!(
        !tm.has_subfloor(162, 81),
        "(162, 81) is where a wrapped u16 index lands"
    );
}

#[test]
fn save_load_keeps_machine_state_and_power_status() {
    let mut engine = GameEngine::new_demo_scene();

    // Switch off the machine at (76, 95): stand the player at its front, south of it.
    if let Some(player) = engine.player() {
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 76;
            pos.y = 96;
        }
        engine.ecs.entity_mut(player).insert(Heading::N);
    }
    engine.enqueue(PlayerCommand::Interact);
    engine.tick();
    assert_eq!(
        engine.tile_map().state(76, 95),
        Some(TileState::Machine { on: false })
    );

    // The stove has settled on what to cook, and draws for it from the next.
    engine.tick();
    let hash_before = engine.canonical_hash();
    let status_before = engine.power_status().clone();

    let dir = tempdir().unwrap();
    let path = dir.path().join("test_power.ssave");
    save_game(&engine, &path).expect("save should succeed");
    let loaded = load_game(&path).expect("load should succeed");

    // Machine state intact after load.
    assert_eq!(
        loaded.tile_map().state(76, 95),
        Some(TileState::Machine { on: false })
    );

    // Hash matches after save/load.
    assert_eq!(loaded.canonical_hash(), hash_before);

    // PowerStatus recomputed after load equals the one before saving, but
    // for what the batteries hold: it is a tick further on.
    let but_stored = |status: &crate::game::power::PowerStatus| {
        let mut status = status.clone();
        status.networks.iter_mut().for_each(|n| n.stored = 0);
        status
    };
    assert_eq!(
        but_stored(loaded.power_status()),
        but_stored(&status_before)
    );
}

#[test]
fn power_status_not_in_canonical_hash() {
    // PowerStatus is derived each tick and is not part of SimState, so two
    // engines with identical state hash identically regardless of
    // PowerStatus.
    let mut a = GameEngine::new_demo_scene();
    let mut b = GameEngine::new_demo_scene();
    a.tick();
    b.tick();
    assert_eq!(a.canonical_hash(), b.canonical_hash());
    assert_eq!(a.power_status(), b.power_status());
}

#[test]
fn door_state_changes_hash() {
    let mut a = GameEngine::new_demo_scene();
    let mut b = GameEngine::new_demo_scene();

    // Move player to door position in both
    for engine in [&mut a, &mut b] {
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 94;
                pos.y = 91;
            }
        }
    }

    // Open door in a only
    a.enqueue_move(MoveIntent::down());
    a.tick();

    assert_ne!(a.canonical_hash(), b.canonical_hash());
}

#[test]
fn save_load_roundtrip_preserves_door_state() {
    let mut engine = GameEngine::new_demo_scene();

    // Move player to door and open it
    if let Some(player) = engine.player() {
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 94;
            pos.y = 91;
        }
    }
    engine.enqueue_move(MoveIntent::down());
    engine.tick();

    // Verify door is open
    assert!(!engine.tile_map().is_blocked(94, 92));

    // Save and load
    let state = engine.sim_state();
    let loaded = GameEngine::from_sim_state(&state).unwrap();

    // Door should still be open
    assert!(!loaded.tile_map().is_blocked(94, 92));
    assert_eq!(
        loaded.tile_map().state(94, 92),
        Some(crate::game::world::TileState::Door { open: true })
    );
}

#[test]
fn save_load_roundtrip_keeps_levels_below_zero() {
    use crate::game::grid::GridTransform;
    use crate::game::level::{Level, Levels};
    use crate::game::world::{Item, TileKind, TileMap};
    let mut engine = engine_with_test_room();
    let floor = |kind| Level::new(TileMap::filled(4, 3, kind));
    let levels = Levels::from_levels(-1, vec![floor(TileKind::Ground), floor(TileKind::Floor)])
        .expect("two levels of one size");
    let mut transform = GridTransform::at_tile(20, 0, 0);
    transform.level = -3;
    let id = engine.grids_mut().spawn_grid(levels, transform, true);
    let deep = engine
        .grids_mut()
        .get_mut(id)
        .unwrap()
        .level_mut(-1)
        .unwrap();
    deep.tile_map.set_tile(2, 1, TileKind::Wall).unwrap();
    let item = engine.defs().new_item(1, 2);
    engine.spawn_with_id((Position::new(id, 1, 1, -1), item));

    let state = engine.sim_state();
    let mut loaded = GameEngine::from_sim_state(&state).unwrap();
    assert_eq!(loaded.sim_state(), state);
    let grid = loaded.grids().get(id).unwrap();
    assert_eq!((grid.levels.lowest(), grid.levels.highest()), (-1, 0));
    assert_eq!(grid.transform.level, -3);
    assert_eq!(
        grid.level(-1).unwrap().tile_map.tile(2, 1),
        Some(TileKind::Wall)
    );
    let at = loaded
        .ecs
        .query::<(&Position, &Item)>()
        .iter(&loaded.ecs)
        .find(|(p, _)| p.grid == id)
        .map(|(p, _)| *p);
    assert_eq!(at, Some(Position::new(id, 1, 1, -1)));
}

#[test]
fn save_load_roundtrip_preserves_tile_headings() {
    use crate::game::heading::Heading;
    let mut engine = engine_with_test_room();
    engine
        .tile_map_mut()
        .set_tile(2, 2, TileKind::Machine)
        .unwrap();
    engine.tile_map_mut().set_heading(2, 2, Heading::E).unwrap();
    let state = engine.sim_state();
    assert_eq!(
        state.grids[0].levels[0].tile_headings.len(),
        1,
        "only the non-default is saved"
    );
    let loaded = GameEngine::from_sim_state(&state).unwrap();
    assert_eq!(loaded.tile_map().heading(2, 2), Heading::E);
    assert_eq!(loaded.tile_map().headings().len(), 1);
}

#[test]
fn save_load_roundtrip_preserves_tile_damage() {
    let mut engine = engine_with_test_room();
    engine.tile_map_mut().set_damage(0, 0, 30).unwrap();
    let mut state = engine.sim_state();
    let loaded = GameEngine::from_sim_state(&state).unwrap();
    assert_eq!(loaded.tile_map().damage(0, 0), 30);
    assert_eq!(loaded.tile_map().damaged().len(), 1);
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    // Damage off the map is refused.
    state.grids[0].levels[0].tile_damage.insert((999, 0), 1);
    assert!(GameEngine::from_sim_state(&state).is_err());
}

#[test]
fn save_load_roundtrip_preserves_facing() {
    let mut engine = engine_with_test_room();

    // Move right to set facing
    engine.enqueue_move(MoveIntent::right());
    engine.tick();

    // Verify facing is right
    let facing = engine
        .player()
        .and_then(|p| engine.ecs.get::<Heading>(p).copied());
    assert_eq!(facing, Some(Heading::E));

    // Save and load
    let state = engine.sim_state();
    let loaded = GameEngine::from_sim_state(&state).unwrap();

    // Heading should be preserved
    let loaded_facing = loaded
        .player()
        .and_then(|p| loaded.ecs.get::<Heading>(p).copied());
    assert_eq!(loaded_facing, Some(Heading::E));
}

#[test]
fn save_load_roundtrip_preserves_queued_interact() {
    let mut engine = engine_with_test_room();
    engine.enqueue(crate::game::world::PlayerCommand::Interact);
    engine.enqueue_move(MoveIntent::right());

    let state = engine.sim_state();
    let loaded = GameEngine::from_sim_state(&state).unwrap();

    // Queue should be preserved
    assert_eq!(loaded.queued_intents(), 2);
}

#[test]
fn save_load_preserves_inventory_and_dropped_items() {
    let mut engine = GameEngine::new_demo_scene();

    // Move to Wrench and pick it up
    if let Some(player) = engine.player() {
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 77;
            pos.y = 100;
        }
    }
    let wrench_id = ground_item_id_at_player(&mut engine, 1).expect("wrench at 77,100");
    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: wrench_id,
        count: u16::MAX,
    });
    engine.tick();

    // Drop the Wrench
    engine.enqueue(crate::game::world::PlayerCommand::Drop {
        item: wrench_id,
        count: u16::MAX,
    });
    engine.tick();

    // Save state
    let state = engine.sim_state();
    let mut loaded = GameEngine::from_sim_state(&state).unwrap();

    // The wrench is no longer carried (we dropped it).
    let player = loaded.player().unwrap();
    assert_eq!(
        crate::game::equipment::carried::count_kind(&loaded.ecs, player, 1),
        0,
        "the wrench is not carried after load"
    );

    // Verify Wrench is on the tile
    let wrench_on_tile = loaded
        .ecs
        .query::<(Entity, &Position, &crate::game::world::Item)>()
        .iter(&loaded.ecs)
        .any(|(_, pos, item)| pos.x == 77 && pos.y == 100 && item.item_type_id == 1);
    assert!(wrench_on_tile, "Wrench should be on tile after load");

    // Hash should match
    assert_eq!(engine.canonical_hash(), loaded.canonical_hash());
}

#[test]
fn save_load_preserves_partial_stack_drop() {
    // Acceptance criteria save/load test: partial drop, save, load, then
    // sim_state() equals the state before the save.
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().expect("player");
    let player_pos = engine
        .ecs
        .get::<Position>(player)
        .copied()
        .expect("player position");
    // Spawn a Ration x5 on the player's tile.
    engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
    let ration_id = ground_item_id_at_player(&mut engine, 2).expect("ration on tile");
    engine.enqueue(PlayerCommand::PickUp {
        item: ration_id,
        count: u16::MAX,
    });
    engine.tick();

    // Drop 2 of 5: the hand keeps x3, the ground gets a new x2.
    engine.enqueue(crate::game::world::PlayerCommand::Drop {
        item: ration_id,
        count: 2,
    });
    engine.tick();

    let state_before = engine.sim_state();
    let loaded = GameEngine::from_sim_state(&state_before).unwrap();
    assert_eq!(engine.sim_state(), loaded.sim_state());
}

#[test]
fn crew_round_trips_through_save_load() {
    let mut engine = GameEngine::new_demo_scene();
    spawn_crew_at(&mut engine, 102, 90);
    let path = find_path(
        crate::game::defs::Defs::builtin(),
        engine.tile_map(),
        (102, 90),
        (103, 100),
    )
    .expect("path should exist");
    set_crew_path(&mut engine, 102, 90, path);

    // Run 10 ticks.
    for _ in 0..10 {
        engine.tick();
    }
    let hash_10 = engine.canonical_hash();

    // Save and load.
    let path = std::env::temp_dir().join("crew_save_test.ssave");
    crate::launcher::save_system::save_game(&engine, &path).expect("save");
    let mut loaded = crate::launcher::save_system::load_game(&path).expect("load");
    let _ = std::fs::remove_file(&path);

    // Run 20 more ticks on the loaded engine.
    for _ in 0..20 {
        loaded.tick();
    }

    // Compare with 30 uninterrupted ticks.
    let mut expected = GameEngine::new_demo_scene();
    spawn_crew_at(&mut expected, 102, 90);
    let path = find_path(
        crate::game::defs::Defs::builtin(),
        expected.tile_map(),
        (102, 90),
        (103, 100),
    )
    .expect("path should exist");
    set_crew_path(&mut expected, 102, 90, path);
    for _ in 0..30 {
        expected.tick();
    }

    assert_eq!(
        loaded.canonical_hash(),
        expected.canonical_hash(),
        "save/load mid-walk round-trips correctly"
    );
    // Sanity check: hash changed after 10 ticks (movement happened).
    assert_ne!(
        hash_10,
        expected.canonical_hash(),
        "movement changed the hash"
    );
}

/// Test that 1000 ticks + save/load + 2000 ticks equals 3000 ticks (determinism).
#[test]
fn crew_save_load_roundtrip_3000_ticks() {
    let mut engine = GameEngine::new_demo_scene();

    // Run 1000 ticks
    for _ in 0..1000 {
        engine.tick();
    }
    let hash_1000 = engine.canonical_hash();

    // Save and load
    let path = std::env::temp_dir().join("crew_routine_3000_test.ssave");
    crate::launcher::save_system::save_game(&engine, &path).expect("save");
    let mut loaded = crate::launcher::save_system::load_game(&path).expect("load");
    let _ = std::fs::remove_file(&path);

    // Run 2000 more ticks on loaded engine
    for _ in 0..2000 {
        loaded.tick();
    }
    let hash_loaded = loaded.canonical_hash();

    // Compare with 3000 uninterrupted ticks
    let mut expected = GameEngine::new_demo_scene();
    for _ in 0..3000 {
        expected.tick();
    }
    let hash_3000 = expected.canonical_hash();

    assert_eq!(
        hash_loaded, hash_3000,
        "save/load mid-run should match uninterrupted 3000 ticks"
    );
    // Hash should have changed from 1000 to 3000
    assert_ne!(hash_1000, hash_3000, "hash should change over 2000 ticks");
}

#[test]
fn save_load_mid_site_matches_no_save() {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    give(&mut engine, player, 4, 1);
    engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
        action: crate::game::construction::SiteAction::Build(
            crate::game::construction::Structure::Wall,
        ),
    });
    engine.tick();
    // Start working, save mid-progress.
    engine.enqueue(crate::game::world::PlayerCommand::Interact);
    engine.tick();
    for _ in 0..5 {
        engine.tick();
    }

    let path = std::env::temp_dir().join("mid_site_test.ssave");
    crate::launcher::save_system::save_game(&engine, &path).expect("save");
    let mut loaded = crate::launcher::save_system::load_game(&path).expect("load");
    let _ = std::fs::remove_file(&path);

    // Finish working on both.
    for _ in 0..14 {
        engine.tick();
        loaded.tick();
    }
    assert_eq!(
        loaded.canonical_hash(),
        engine.canonical_hash(),
        "save/load mid-site matches"
    );
}

#[test]
fn input_buffer_round_trip_placesite_and_cancelsite() {
    let engine = GameEngine::new_with_test_room();
    let place = PlayerCommand::PlaceSite {
        action: SiteAction::Build(crate::game::construction::Structure::Wall),
    };
    let state = engine.sim_state();
    let mut input = state.input_buffer.clone();
    let actor = state.player.unwrap();
    let orders = [place, PlayerCommand::CancelSite].map(|command| CommandRecord { actor, command });
    input.extend(orders);
    let mut state2 = state;
    state2.input_buffer = input;
    let restored = GameEngine::from_sim_state(&state2).unwrap();
    // Read back.
    let cmds: Vec<CommandRecord> = restored.sim_state().input_buffer;
    assert_eq!(cmds, orders);
}

#[test]
fn a_queued_pick_up_keeps_an_item_id_past_i16_through_a_save() {
    let mut engine = GameEngine::new_with_test_room();
    let pick_up = PlayerCommand::PickUp {
        item: 40_000,
        count: 3,
    };
    engine.enqueue(pick_up);
    let dir = tempdir().unwrap();
    let path = dir.path().join("pick_up.sav");
    save_game(&engine, &path).expect("save");
    let loaded = load_game(&path).expect("load");
    assert_eq!(
        loaded.sim_state().input_buffer,
        engine.sim_state().input_buffer
    );
    let saved = loaded.sim_state().input_buffer;
    assert_eq!(saved.last().map(|r| r.command), Some(pick_up));
}

#[test]
fn an_entity_saved_without_a_position_loads_without_one() {
    let engine = GameEngine::new_with_test_room();
    let mut state = engine.sim_state();
    let mut held = state.entities[0].clone();
    held.id = state.next_persist_id;
    // Its equipment would carry the player's items a second time.
    held.components.retain(|c| {
        !matches!(
            c,
            ComponentRecord::Position(_) | ComponentRecord::Equipment(_)
        )
    });
    state.next_persist_id += 1;
    state.entities.push(held.clone());
    let mut loaded = GameEngine::from_sim_state(&state).unwrap();
    let at = loaded
        .ecs
        .query::<(&PersistId, Option<&Position>)>()
        .iter(&loaded.ecs)
        .find(|(id, _)| id.0 == held.id)
        .map(|(_, p)| p.copied())
        .expect("the entity loads");
    assert_eq!(at, None, "no position is made up");
    let saved = loaded.sim_state();
    let again = saved.entities.iter().find(|e| e.id == held.id).unwrap();
    assert_eq!(again.position(), None);
}

#[test]
fn save_load_roundtrip_preserves_queued_face() {
    let mut engine = GameEngine::new_with_test_room();
    engine.enqueue(PlayerCommand::Face { dx: -1, dy: 0 });
    let state = engine.sim_state();
    let mut loaded = GameEngine::from_sim_state(&state).unwrap();
    assert_eq!(loaded.queued_intents(), 1);
    loaded.tick();
    assert_eq!(loaded.player_facing(), Some(Heading::W));
}

#[test]
fn save_load_keeps_every_grid() {
    let mut engine = GameEngine::new_with_test_room();
    let ship = add_second_grid(&mut engine);
    let _ = engine
        .grids_mut()
        .get_mut(ship)
        .unwrap()
        .level_mut(0)
        .unwrap()
        .tile_map
        .set_tile(2, 3, TileKind::Wall);
    let _ = engine.spawn_with_id((
        Position::new(ship, 1, 2, 0),
        crate::game::world::Decoration { kind: 1 },
    ));
    engine.tick();

    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(loaded.grids().len(), 2);
    let (a, b) = (
        engine.grids().get(ship).unwrap(),
        loaded.grids().get(ship).unwrap(),
    );
    assert_eq!(b.transform, a.transform);
    assert!(!b.anchored);
    assert!(loaded.grids().primary().anchored);
    assert_eq!(
        b.level(0).unwrap().tile_map.tile(2, 3),
        Some(TileKind::Wall)
    );
    assert_eq!(
        b.level(0).unwrap().power.powered,
        a.level(0).unwrap().power.powered,
        "power rebuilt on load"
    );
    let reactor_at = loaded
        .ecs
        .query::<(&Position, &crate::game::world::Decoration)>()
        .iter(&loaded.ecs)
        .map(|(p, _)| *p)
        .next();
    assert_eq!(reactor_at, Some(Position::new(ship, 1, 2, 0)));
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    for _ in 0..20 {
        engine.tick();
        loaded.tick();
    }
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

#[test]
fn the_designated_player_survives_a_save_even_without_the_marker_at_first() {
    let mut engine = GameEngine::new_with_test_room();
    let old = engine.player().unwrap();
    let new = engine.spawn_with_id(Position::primary(3, 3));
    engine.set_player(new);
    assert!(engine
        .ecs
        .get::<crate::game::test_room::Player>(old)
        .is_none());
    let new_id = engine
        .ecs
        .get::<crate::game::world::PersistId>(new)
        .unwrap()
        .0;

    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    let player = loaded.player().expect("a player after loading");
    let id = loaded
        .ecs
        .get::<crate::game::world::PersistId>(player)
        .unwrap()
        .0;
    assert_eq!(id, new_id, "the player is the entity set_player named");
    let markers = loaded
        .ecs
        .query::<&crate::game::test_room::Player>()
        .iter(&loaded.ecs)
        .count();
    assert_eq!(markers, 1, "only the player has the marker");
}

/// The first level of the save that holds tile states.
fn stated(s: &mut crate::game::state::SimState) -> &mut crate::game::state::LevelRecord {
    s.grids
        .iter_mut()
        .flat_map(|g| g.levels.iter_mut())
        .find(|l| !l.tile_states.is_empty())
        .expect("a level with tile states")
}

#[test]
fn a_malformed_save_is_refused_not_a_panic() {
    use crate::game::state::SimState;
    type Break = fn(&mut SimState);
    let cases: [(&str, Break); 36] = [
        ("no grids", |s| s.grids.clear()),
        ("two grids, one id", |s| s.grids.push(s.grids[0].clone())),
        ("a grid with no levels", |s| s.grids[0].levels.clear()),
        ("a tile short", |s| {
            s.grids[0].levels[0].tiles.pop();
        }),
        ("an unknown tile", |s| s.grids[0].levels[0].tiles[0] = 255),
        ("two entities, one id", |s| {
            let first = s.entities[0].clone();
            s.entities.insert(1, first)
        }),
        ("an id not below next_persist_id", |s| {
            s.next_persist_id = s.entities.iter().map(|e| e.id).max().unwrap()
        }),
        ("entities out of id order", |s| s.entities.swap(0, 1)),
        ("an entity off the map", |s| {
            let at = s.entities[0].position().unwrap();
            set(
                &mut s.entities[0],
                ComponentRecord::Position((at.0, u16::MAX, at.2, at.3)),
            );
        }),
        ("a path step off the map", |s| {
            set(
                &mut s.entities[0],
                ComponentRecord::Path(vec![(0, 0, 0, i16::MAX)]),
            );
        }),
        ("a site of an unknown material", |s| {
            set(
                &mut s.entities[0],
                ComponentRecord::ConstructionSite(
                    SiteAction::BuildMaterial(crate::game::defs::MaterialId(u16::MAX)),
                    0,
                ),
            );
        }),
        ("a material on another kind of tile", |s| {
            let level = &mut s.grids[0].levels[0];
            level.tiles[0] = crate::game::world::tile_to_discriminant(TileKind::Floor);
            let id = crate::game::defs::MaterialId(1);
            level.tile_materials.insert((0, 0), id);
        }),
        ("a shape on a floor", |s| {
            use crate::game::world::{ShapeForm, TileShape};
            let level = &mut s.grids[0].levels[0];
            level.tiles[0] = crate::game::world::tile_to_discriminant(TileKind::Floor);
            let shape = TileShape::new(ShapeForm::Slant, 0, false);
            level.tile_shapes.insert((0, 0), shape);
        }),
        ("paint on no floor plate", |s| {
            let level = &mut s.grids[0].levels[0];
            level.tiles[0] = crate::game::world::tile_to_discriminant(TileKind::Space);
            level.tile_paint.insert((0, 0), paint(1));
        }),
        ("paint of an unknown colour", |s| {
            let level = &mut s.grids[0].levels[0];
            level.tiles[0] = crate::game::world::tile_to_discriminant(TileKind::Floor);
            level.tile_paint.insert((0, 0), paint(u16::MAX));
        }),
        ("a wreck on a whole tile", |s| {
            let level = &mut s.grids[0].levels[0];
            level.tiles[0] = crate::game::world::tile_to_discriminant(TileKind::Window);
            let wreck = crate::game::world::Wreck {
                was: TileKind::Window,
                heading: Default::default(),
            };
            level.tile_wrecks.insert((0, 0), wreck);
        }),
        ("an unknown routine", |s| {
            let e = s
                .entities
                .iter_mut()
                .find(|e| routine(e).is_some())
                .unwrap();
            let mut r = routine(e).unwrap();
            r.def_index = u8::MAX;
            set(e, ComponentRecord::Routine(r));
        }),
        ("an unknown routine phase", |s| {
            let e = s
                .entities
                .iter_mut()
                .find(|e| routine(e).is_some())
                .unwrap();
            let mut r = routine(e).unwrap();
            r.phase = 7;
            set(e, ComponentRecord::Routine(r));
        }),
        ("an item with a stack size of 0", |s| {
            set(
                &mut s.entities[0],
                ComponentRecord::Item(crate::game::state::ItemRecord {
                    item_type_id: 1,
                    stack_count: 0,
                    max_stack: 0,
                    variant: None,
                }),
            );
        }),
        ("contents naming no entity", |s| {
            let e = s
                .entities
                .iter_mut()
                .find(|e| contents(e).is_some())
                .unwrap();
            set(e, ComponentRecord::Contents(vec![u64::MAX]));
        }),
        ("an unknown crew role", |s| {
            set(&mut s.entities[0], ComponentRecord::CrewRole(u8::MAX));
        }),
        ("components out of order", |s| {
            let e = &mut s.entities[0];
            set(e, ComponentRecord::Crew);
            e.components.swap(0, 1);
        }),
        ("a component twice", |s| {
            let e = &mut s.entities[0];
            e.components.insert(0, e.components[0].clone());
        }),
        ("a player that isn't saved", |s| s.player = Some(u64::MAX)),
        ("a dock to a missing grid", |s| {
            s.docks[0].child.grid = GridId(999)
        }),
        ("a grid docked twice", |s| s.docks.push(s.docks[0])),
        ("an unknown underlay", |s| s.grids[0].levels[0].underlay = 9),
        ("an airlock state on a door", |s| {
            let level = &mut stated(s);
            level.tile_states[0].state = TileState::Airlock { sealed: true };
            let ts = &level.tile_states[0];
            let at = ts.y as usize * level.map_width as usize + ts.x as usize;
            level.tiles[at] =
                crate::game::world::tile_to_discriminant(crate::game::world::TileKind::Door);
        }),
        ("a tile state off the map", |s| {
            stated(s).tile_states[0].x = u16::MAX
        }),
        ("a door state on a wall", |s| {
            let level = &mut stated(s);
            level.tile_states[0].state = TileState::Door { open: false };
            let ts = &level.tile_states[0];
            let at = ts.y as usize * level.map_width as usize + ts.x as usize;
            level.tiles[at] =
                crate::game::world::tile_to_discriminant(crate::game::world::TileKind::Wall);
        }),
        ("a heading off the map", |s| {
            s.grids[0].levels[0]
                .tile_headings
                .insert((u16::MAX, 0), crate::game::Heading::N);
        }),
        ("an override off the map", |s| {
            let level = &mut s.grids[0].levels[0];
            level.tile_overrides.insert(
                (u16::MAX, 0),
                crate::game::grid::TileOverride {
                    kind: crate::game::world::TileKind::Floor,
                    stats: Default::default(),
                },
            );
        }),
        ("air arrays that don't fit", |s| {
            s.grids[0].levels[0].atmos_energy.pop();
        }),
        ("a queued helm control past 1", |s| {
            let command = PlayerCommand::Helm {
                forward: 2,
                strafe: 0,
                turn: 0,
            };
            let actor = s.player.unwrap();
            s.input_buffer.push(CommandRecord { actor, command })
        }),
        ("a command for someone not in the save", |s| {
            let command = PlayerCommand::Interact;
            let actor = s.next_persist_id;
            s.input_buffer.push(CommandRecord { actor, command })
        }),
        ("commands out of actor order", |s| {
            let command = PlayerCommand::Interact;
            let actors = [s.entities[1].id, s.entities[0].id];
            let records = actors.map(|actor| CommandRecord { actor, command });
            s.input_buffer.extend(records)
        }),
    ];
    let engine = GameEngine::new_demo_scene();
    let good = engine.sim_state();
    assert!(GameEngine::from_sim_state(&good).is_ok());
    for (what, break_it) in cases {
        let mut state = good.clone();
        break_it(&mut state);
        assert!(
            GameEngine::from_sim_state(&state).is_err(),
            "{what}: should be refused"
        );
    }
}

#[test]
fn a_dock_whose_port_is_gone_is_dropped_on_load() {
    // A save made in the tick a docked airlock was deconstructed.
    let engine = GameEngine::new_demo_scene();
    let mut state = engine.sim_state();
    let port = state.docks[0].parent;
    let grid = state
        .grids
        .iter_mut()
        .find(|g| g.id == port.grid.0)
        .unwrap();
    let level = &mut grid.levels[(port.z - grid.lowest) as usize];
    let at = port.tile.1 as usize * level.map_width as usize + port.tile.0 as usize;
    level.tiles[at] = crate::game::world::tile_to_discriminant(crate::game::world::TileKind::Wall);
    // Deconstructing the airlock took its state with it.
    level
        .tile_states
        .retain(|ts| (ts.x, ts.y) != (port.tile.0, port.tile.1));

    let loaded = GameEngine::from_sim_state(&state).expect("loads");
    assert!(loaded.grids().docks.links().is_empty());
}

/// Give `entity` `record`, replacing one of its kind, in kind order.
fn set(entity: &mut crate::game::state::EntityRecord, record: ComponentRecord) {
    entity.components.retain(|c| c.kind() != record.kind());
    let at = entity
        .components
        .partition_point(|c| c.kind() < record.kind());
    entity.components.insert(at, record);
}

/// The entity's saved routine, if it has one.
fn routine(entity: &crate::game::state::EntityRecord) -> Option<crate::game::state::RoutineRecord> {
    entity.components.iter().find_map(|c| match c {
        ComponentRecord::Routine(r) => Some(r.clone()),
        _ => None,
    })
}

/// The entity's saved contents, if it has any.
fn contents(entity: &crate::game::state::EntityRecord) -> Option<Vec<u64>> {
    entity.components.iter().find_map(|c| match c {
        ComponentRecord::Contents(ids) => Some(ids.clone()),
        _ => None,
    })
}

#[test]
fn every_saved_component_round_trips_in_codec_order() {
    use crate::game::state::{EntityRecord, ItemRecord, RoutineRecord};
    let engine = GameEngine::new_demo_scene();
    let mut state = engine.sim_state();
    let at = state.entities[0]
        .position()
        .expect("the first entity is placed");
    let item = ItemRecord {
        item_type_id: 1,
        stack_count: 2,
        max_stack: 10,
        variant: None,
    };
    let every = vec![
        ComponentRecord::Position(at),
        ComponentRecord::Crew,
        ComponentRecord::Item(item.clone()),
        ComponentRecord::Heading(crate::game::heading::Heading::E),
        ComponentRecord::Path(vec![at, at]),
        ComponentRecord::MoveSpeed(3),
        ComponentRecord::StepCooldown(2),
        ComponentRecord::OpenedDoor(vec![at, at]),
        ComponentRecord::CrewRole(1),
        ComponentRecord::Routine(RoutineRecord {
            def_index: 0,
            phase: 1,
            idle_ticks_left: 8,
            replan_ticks_left: 7,
        }),
        ComponentRecord::Decoration(1),
        ComponentRecord::ConstructionSite(SiteAction::Deconstruct, 4),
        ComponentRecord::WorkingOn(at),
        ComponentRecord::Piloting(at.0, at.3, at.1, at.2, 1, -1, 0),
        ComponentRecord::StatOverrides(crate::game::defs::StatOverrides::default()),
        ComponentRecord::Body(Box::new(crate::game::medical::Body {
            oxy: 300,
            ..Default::default()
        })),
        ComponentRecord::GasTank(crate::game::atmosphere::GasMix::standard()),
        ComponentRecord::Medicine(crate::game::medical::Reagents::of(&[(
            crate::game::medical::Reagent::Coagulant,
            300,
        )])),
        ComponentRecord::Treating(crate::game::medical::Treating {
            item: 1,
            patient: 1,
            part: crate::game::medical::BodyPart::Head,
            left: 2,
            total: 9,
            at: crate::game::world::Position::primary(1, 1),
            patient_at: crate::game::world::Position::primary(1, 1),
        }),
        ComponentRecord::Pulling(7),
        ComponentRecord::Lying,
        ComponentRecord::BloodLeft(500),
        ComponentRecord::IvLine(crate::game::medical::IvLine {
            stand: crate::game::world::Position::primary(1, 1),
            bag: 3,
        }),
        ComponentRecord::Operation(crate::game::medical::Operation {
            kind: crate::game::medical::OperationKind::Insert,
            organ: crate::game::medical::Organ::Heart,
            done: 1,
        }),
        ComponentRecord::OrganDamage(7),
        ComponentRecord::Rounds(3),
        ComponentRecord::GunLoad(crate::game::guns::GunLoad {
            fed: Some(3),
            chambered: false,
            clip: None,
        }),
        ComponentRecord::Stance(crate::game::guns::Stance {
            gun: 1,
            wielded: true,
            wait: 2,
            kick: 30,
            sway: 0,
            at: crate::game::world::Position::primary(1, 1),
        }),
        ComponentRecord::Projectile(crate::game::guns::Projectile {
            sector: crate::game::sector::SectorId::ASTEROID_BELT,
            at: (1, 2),
            level: 0,
            step: (3, 4),
            drift: (0, 0),
            flown: 5,
            aim: 6,
            weapon: crate::game::guns::Weapon::Gun(85),
            shooter: 1,
            from: crate::game::world::Position::primary(1, 1),
            aimed: Some(crate::game::world::Position::primary(2, 1)),
            meant: Some(5),
            damage: 1000,
            range: 1200,
        }),
        ComponentRecord::Orders(
            vec![crate::game::pawn_orders::PawnOrder::Repair(
                crate::game::world::Position::primary(1, 1),
            )],
            true,
        ),
        ComponentRecord::GraceWait(15),
        ComponentRecord::ReservedFor(crate::game::reservations::ReservedFor {
            owner: 9,
            hauler: Some(1),
        }),
        ComponentRecord::Blueprint(crate::game::blueprint::Blueprint {
            action: SiteAction::Deconstruct,
            needs: vec![crate::game::blueprint::Need {
                of: 4,
                pick: crate::game::fabricator::Pick::This(99.into()),
                count: 2,
                part: false,
                coming: false,
            }],
            auto: false,
        }),
        ComponentRecord::JobAssignment(crate::game::jobs::JobAssignment::new(
            crate::game::jobs::JobKind::WorkSite {
                site: 3,
                at: Position::primary(1, 1),
            },
        )),
        ComponentRecord::ReactorFuel(1234),
        ComponentRecord::Allegiance(crate::game::grid::GridOwner::Faction(7)),
        ComponentRecord::ItemCondition(17),
        ComponentRecord::Burning,
        ComponentRecord::Skills(crate::game::skills::Skills([4, 3, 1, 0, 2])),
        ComponentRecord::ReactorFault,
        ComponentRecord::Practice(crate::game::skills::Practice {
            xp: [1, 20, 300, 0, 5],
            grew: [None, Some(7), Some(900), None, None],
        }),
        ComponentRecord::TileFire(crate::game::fire::TileFire {
            left: 9,
            sparks: true,
        }),
        ComponentRecord::UnderArms(crate::game::defence::UnderArms {
            taken: vec![3],
            told: true,
            ..Default::default()
        }),
        ComponentRecord::Outing(crate::game::jobs::outside::Outing {
            taken: vec![3],
            off: vec![4],
            coming_in: true,
        }),
        ComponentRecord::Looting(crate::game::looting::Looting {
            from: 1,
            wanted: vec![3],
            all: true,
            left: 2,
            total: 9,
            at: Position::primary(1, 1),
            from_at: Position::primary(1, 1),
        }),
        ComponentRecord::Mood(crate::game::mood::Mood {
            level: 4200,
            memories: vec![(crate::game::mood::Cause::Raided, 7)],
            mourned: false,
            low: 3,
            broken: Some(crate::game::mood::breakdown::Breakdown {
                kind: crate::game::defs::BreakKind::Binge,
                left: 9,
            }),
            unmoved: 5,
            talk: None,
        }),
        ComponentRecord::Spot(crate::game::spots::Spot { x: -3, y: 9 }),
        ComponentRecord::LeftAlone,
        ComponentRecord::InstalledParts(crate::game::crafting::InstalledParts(vec![
            crate::game::crafting::InstalledPart {
                item: 146,
                variant: None,
            },
        ])),
        ComponentRecord::VisorOpen,
        ComponentRecord::MadeOf(crate::game::building::MadeOf::new(
            crate::game::Defs::builtin(),
            &Default::default(),
            [(4, 99.into())],
        )),
        ComponentRecord::Schedule(crate::game::clock::Schedule(
            [crate::game::clock::Slot::Free; 24],
        )),
        ComponentRecord::Rest(crate::game::sleep::Rest {
            level: 5,
            asleep: true,
            bunk: None,
        }),
        ComponentRecord::Fun(crate::game::fun::Fun { level: 7, at: None }),
        ComponentRecord::Traits(crate::game::traits::Traits(vec![
            crate::game::defs::Trait::Brave,
        ])),
        ComponentRecord::Encounter(crate::game::ai::encounter::Encounter {
            reaction: crate::game::ai::encounter::Reaction::Fight,
            foe: 9,
            foe_at: Position::primary(1, 1),
            since: 1,
            seen_at: 2,
            search: crate::game::ai::encounter::Search::Hold(5),
            looked: vec![Position::primary(1, 1)],
            fights_on: Some(true),
        }),
        ComponentRecord::TurnedBack(crate::game::ai::encounter::danger::TurnedBack(vec![(
            Position::primary(1, 1),
            30,
        )])),
        ComponentRecord::Holder(crate::game::remains::holder::Holder {
            slots: vec![crate::game::remains::holder::Slot {
                body: Some(3),
                things: vec![4],
                since: 5,
            }],
            open: Some(0),
            left: 6,
            rider: Some(7),
        }),
        ComponentRecord::Remains(crate::game::remains::Remains {
            fate: Some(crate::game::remains::Deed::Burn { strip: true }),
            worked: 8,
            ready: true,
            place: Some(Position::primary(1, 1)),
            to: Some(Position::primary(2, 1)),
            again: 9,
            laid: true,
        }),
        ComponentRecord::MedicalOrders(crate::game::medical::MedicalOrders(vec![
            crate::game::medical::MedicalOrder::Tend,
        ])),
        ComponentRecord::ArmedCharge(crate::game::breach::ArmedCharge {
            item: 167,
            push: (0, -1),
            left: 9,
        }),
        ComponentRecord::Swing(crate::game::melee::Swing(4)),
    ];
    let _ = item;
    // `Contents` and `Equipment` name other entities and can't sit on one
    // entity with the rest (an item with equipment is refused), nor can a
    // `StorageUnit` (never an item); the demo's outfits and stocked storage
    // round-trip them in the whole-save check below.
    let kinds: Vec<usize> = every.iter().map(ComponentRecord::kind).collect();
    let named = [
        ComponentRecord::Contents(Vec::new()).kind(),
        16,
        ComponentRecord::StorageUnit.kind(),
        // `Drifting`, never with a `Position`: `spacewalk::drift_tests`,
        // and `Flung`: `remains::tests`.
        51,
        63,
    ];
    assert_eq!(
        kinds,
        (0..ComponentRecord::KINDS)
            .filter(|k| !named.contains(k))
            .collect::<Vec<_>>(),
        "one of each, in order"
    );
    assert!(
        state.entities.iter().any(|e| contents(e).is_some()),
        "the demo saves contents"
    );
    let id = state.next_persist_id;
    state.next_persist_id += 1;
    state.entities.push(EntityRecord {
        id,
        components: every.clone(),
    });
    let loaded = GameEngine::from_sim_state(&state).expect("loads");
    let saved = loaded.sim_state();
    let again = saved.entities.iter().find(|e| e.id == id).expect("saved");
    assert_eq!(
        again.components, every,
        "each codec writes back what it read"
    );
    assert_eq!(saved, state, "the whole save round-trips");
}

#[test]
fn every_component_of_a_saved_entity_has_a_codec() {
    // The demo after a while: crew walking routines, the player working a
    // site and at the helm.
    let mut engine = GameEngine::new_demo_scene();
    for _ in 0..300 {
        engine.tick();
    }
    let saved: Vec<&str> = components::CODECS.iter().map(|c| (c.type_name)()).collect();
    // Saved apart from the component list: the id itself, and the player
    // marker (`SimState::player`). Never saved: the combat AI's mark,
    // set anew each tick before anyone reads it (the derelict's raider
    // has it).
    let elsewhere = [
        std::any::type_name::<PersistId>(),
        std::any::type_name::<crate::game::test_room::Player>(),
        std::any::type_name::<crate::game::ai::Engaged>(),
        std::any::type_name::<crate::game::spacing::MakingRoom>(),
    ];
    let entities: Vec<bevy_ecs::entity::Entity> = engine
        .ecs
        .query_filtered::<bevy_ecs::entity::Entity, bevy_ecs::query::With<PersistId>>()
        .iter(&engine.ecs)
        .collect();
    assert!(!entities.is_empty());
    for entity in entities {
        for info in engine.ecs.inspect_entity(entity) {
            let name = info.name();
            assert!(
                saved.contains(&name) || elsewhere.contains(&name),
                "{name} is on a saved entity but no codec saves it"
            );
        }
    }
}

#[test]
fn an_unknown_component_is_refused() {
    let engine = GameEngine::new_with_test_room();
    let text = ron::ser::to_string(&engine.sim_state()).unwrap();
    let broken = text.replacen("Heading(", "Mystery(", 1);
    assert_ne!(broken, text, "the save has a heading to rename");
    assert!(ron::de::from_str::<crate::game::state::SimState>(&broken).is_err());
}

/// A saved stack holding more than its size loads cut down to the size.
#[test]
fn an_overfull_saved_stack_loads_at_its_size() {
    use crate::game::state::ItemRecord;
    use crate::game::world::Item;
    let engine = GameEngine::new_demo_scene();
    let mut state = engine.sim_state();
    let over = ItemRecord {
        item_type_id: 1,
        stack_count: 9,
        max_stack: 5,
        variant: None,
    };
    // A ground item and a carried one.
    let item_of = |e: &crate::game::state::EntityRecord| {
        e.components
            .iter()
            .any(|c| matches!(c, ComponentRecord::Item(_)))
    };
    let ground = state
        .entities
        .iter()
        .position(|e| item_of(e) && e.position().is_some())
        .unwrap();
    let carried = state
        .entities
        .iter()
        .position(|e| item_of(e) && e.position().is_none())
        .unwrap();
    let ids = [state.entities[ground].id, state.entities[carried].id];
    set(
        &mut state.entities[ground],
        ComponentRecord::Item(over.clone()),
    );
    set(&mut state.entities[carried], ComponentRecord::Item(over));
    let mut loaded = GameEngine::from_sim_state(&state).expect("loads");
    for id in ids {
        let entity = loaded
            .ecs
            .query::<(bevy_ecs::entity::Entity, &crate::game::world::PersistId)>()
            .iter(&loaded.ecs)
            .find(|(_, p)| p.0 == id)
            .map(|(e, _)| e)
            .expect("the entity is loaded");
        assert_eq!(loaded.ecs.get::<Item>(entity).unwrap().stack_count, 5);
    }
}

/// A plate of paint colour `color` with a red border along its east.
fn paint(color: u16) -> crate::game::world::Paint {
    use crate::game::defs::{PaintColorId, PaintPatternId};
    crate::game::world::Paint {
        floor: Some(PaintColorId(color)),
        marking: Some(crate::game::world::Marking {
            pattern: PaintPatternId(1),
            turn: crate::game::heading::Heading::E,
            color: PaintColorId(5),
        }),
        art: None,
    }
}

#[test]
fn save_load_keeps_paint_bare_and_under_what_is_built() {
    let mut engine = GameEngine::new_with_test_room();
    let plain = engine.canonical_hash();
    let map = engine.tile_map_mut();
    map.set_paint(3, 3, paint(1)).unwrap();
    map.set_paint(4, 4, paint(2)).unwrap();
    map.set_tile(4, 4, TileKind::Wall).unwrap();
    let loaded = GameEngine::from_sim_state(&engine.sim_state()).expect("loads");
    assert_eq!(loaded.tile_map().paint(3, 3), paint(1));
    assert_eq!(loaded.tile_map().paint(4, 4), paint(2));
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    assert_ne!(engine.canonical_hash(), plain);
}

#[test]
fn save_load_keeps_tile_materials_wrecks_and_sites_of_them() {
    use crate::game::defs::MaterialId;
    let id = MaterialId(1);
    let mut engine = GameEngine::new_with_test_room();
    let map = engine.tile_map_mut();
    map.set_tile(3, 3, TileKind::Window).unwrap();
    map.set_material(3, 3, Some(id)).unwrap();
    map.set_tile(2, 2, TileKind::Window).unwrap();
    map.set_material(2, 2, Some(id)).unwrap();
    map.wreck_tile(2, 2, TileKind::BrokenWindow).unwrap();
    let wreck = map.wreck(2, 2);
    let site = crate::game::construction::ConstructionSite {
        action: SiteAction::BuildMaterial(id),
        progress: 7,
    };
    let at = crate::game::world::Position::primary(4, 4);
    engine.spawn_with_id((at, site));
    let loaded = GameEngine::from_sim_state(&engine.sim_state()).expect("loads");
    assert_eq!(loaded.tile_map().material(3, 3), Some(id));
    assert_eq!(loaded.tile_map().wreck(2, 2), wreck);
    assert_eq!(loaded.tile_map().material(2, 2), Some(id));
    assert!(wreck.is_some());
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    let sites = loaded.construction_sites_on(at.grid, at.z);
    assert_eq!(sites, vec![(4, 4, site.action, 7)]);
}

#[test]
fn grid_owners_are_saved_and_hashed() {
    use crate::game::grid::{GridId, GridOwner};
    let mut engine = GameEngine::new_demo_scene();
    let owners = |engine: &GameEngine| engine.grids().iter().map(|g| g.owner).collect::<Vec<_>>();
    let all = owners(&engine);
    let (ours, rest) = all.split_at(2);
    assert_eq!(ours, [GridOwner::Player; 2], "station and shuttle");
    let nobodys = |o: &GridOwner| *o == GridOwner::Neutral;
    assert!(rest.iter().all(nobodys), "outpost, derelict, asteroids");
    let before = engine.canonical_hash();
    let loaded = GameEngine::from_sim_state(&engine.sim_state()).expect("loads");
    assert_eq!(owners(&loaded), owners(&engine));
    assert_eq!(loaded.canonical_hash(), before);
    engine.grids_mut().get_mut(GridId(2)).unwrap().owner = GridOwner::Faction(3);
    assert_ne!(engine.canonical_hash(), before, "the owner is hashed");
}
