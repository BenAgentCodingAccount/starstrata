//! Unit tests for crew systems.

use super::*;
use crate::game::test_support::*;

#[test]
fn crew_moves_along_path_at_speed_3() {
    let mut engine = GameEngine::new_with_test_room();
    let crew_x = 3;
    let crew_y = 4; // clear of the player, on row 5
    spawn_crew_at(&mut engine, crew_x, crew_y);

    // Path: two steps to the right.
    set_crew_path(
        &mut engine,
        crew_x,
        crew_y,
        vec![(crew_x + 1, crew_y), (crew_x + 2, crew_y)],
    );

    // StepCooldown(0): move immediately on tick 1.
    engine.tick();
    assert!(
        crew_at(&mut engine, crew_x + 1, crew_y),
        "moved after tick 1"
    );
    // Ticks 2-3: cooldown 2->1->0, no move.
    for _ in 0..2 {
        engine.tick();
        assert!(crew_at(&mut engine, crew_x + 1, crew_y), "still at x+1");
        assert!(!crew_at(&mut engine, crew_x + 2, crew_y), "not at x+2 yet");
    }
    // Tick 4: cooldown 0 -> move to (x+2, y).
    engine.tick();
    assert!(
        crew_at(&mut engine, crew_x + 2, crew_y),
        "moved to x+2 after tick 4"
    );
    // Stays put after that (path empty).
    engine.tick();
    assert!(crew_at(&mut engine, crew_x + 2, crew_y), "stays at x+2");
}

#[test]
fn crew_moves_every_tick_at_speed_1() {
    let mut engine = GameEngine::new_with_test_room();
    let crew_x = 3;
    let crew_y = 4; // clear of the player, on row 5

    // Spawn crew with speed 1 (ticks_per_step = 1).
    crate::game::spawn_with_id(
        &mut engine.ecs,
        (
            Position::primary(crew_x, crew_y),
            Crew,
            Path(vec![]),
            MoveSpeed { ticks_per_step: 1 },
            StepCooldown(0),
            OpenedDoor(Vec::new()),
            Heading::S,
        ),
    );

    // Path: three steps to the right.
    set_crew_path(
        &mut engine,
        crew_x,
        crew_y,
        vec![
            (crew_x + 1, crew_y),
            (crew_x + 2, crew_y),
            (crew_x + 3, crew_y),
        ],
    );

    // StepCooldown(0): move immediately on tick 1.
    engine.tick();
    assert!(
        crew_at(&mut engine, crew_x + 1, crew_y),
        "moved after tick 1"
    );
    // With speed 1 (ticks_per_step = 1), cooldown = 0, so move every tick.
    engine.tick();
    assert!(
        crew_at(&mut engine, crew_x + 2, crew_y),
        "moved to x+2 after tick 2"
    );
    engine.tick();
    assert!(
        crew_at(&mut engine, crew_x + 3, crew_y),
        "moved to x+3 after tick 3"
    );
    // Path empty, stays put.
    engine.tick();
    assert!(crew_at(&mut engine, crew_x + 3, crew_y), "stays at x+3");
}

#[test]
fn crew_processing_ordered_by_persist_id() {
    let mut engine = GameEngine::new_with_test_room();

    // Spawn crew B first (lower PersistId), then crew A (higher PersistId).
    // Both get the same path. Final positions should be identical regardless
    // of spawn order because processing is by PersistId.
    let pos_a = (3, 5);
    let pos_b = (7, 5);

    // Spawn B first
    crate::game::spawn_with_id(
        &mut engine.ecs,
        (
            Position::primary(pos_b.0, pos_b.1),
            Crew,
            Path(vec![]),
            MoveSpeed { ticks_per_step: 1 },
            StepCooldown(0),
            OpenedDoor(Vec::new()),
            Heading::S,
        ),
    );
    let persist_b = engine
        .ecs
        .query::<(&crate::game::world::PersistId, &Crew)>()
        .iter(&engine.ecs)
        .map(|(pid, _)| pid.0)
        .max()
        .unwrap();

    // Spawn A
    crate::game::spawn_with_id(
        &mut engine.ecs,
        (
            Position::primary(pos_a.0, pos_a.1),
            Crew,
            Path(vec![]),
            MoveSpeed { ticks_per_step: 1 },
            StepCooldown(0),
            OpenedDoor(Vec::new()),
            Heading::S,
        ),
    );
    let persist_a = engine
        .ecs
        .query::<(&crate::game::world::PersistId, &Crew)>()
        .iter(&engine.ecs)
        .map(|(pid, _)| pid.0)
        .max()
        .unwrap();

    assert!(persist_a > persist_b);

    // Give each crew its own path: move right 1.
    if let Some(e) = crew_entity_at(&mut engine, pos_a.0, pos_a.1) {
        if let Some(mut p) = engine.ecs.get_mut::<Path>(e) {
            p.0.push(Position::primary(pos_a.0 + 1, pos_a.1));
        }
    }
    if let Some(e) = crew_entity_at(&mut engine, pos_b.0, pos_b.1) {
        if let Some(mut p) = engine.ecs.get_mut::<Path>(e) {
            p.0.push(Position::primary(pos_b.0 + 1, pos_b.1));
        }
    }

    engine.tick();

    // Both should have moved right by 1 (speed 1)
    assert!(crew_at(&mut engine, pos_a.0 + 1, pos_a.1), "crew A moved");
    assert!(crew_at(&mut engine, pos_b.0 + 1, pos_b.1), "crew B moved");
}

#[test]
fn crew_door_flow_through_closed_door() {
    let mut engine = GameEngine::new_demo_scene();

    // Spawn a crew just west of the closed Door at (94, 92).
    spawn_crew_at(&mut engine, 93, 90);

    // Path from (93, 90) to (94, 99) goes through the closed Door at (94, 92).
    let path = find_path(
        crate::game::defs::Defs::builtin(),
        engine.tile_map(),
        (93, 90),
        (94, 99),
    )
    .expect("path should exist");
    assert!(
        path.contains(&(94, 92)),
        "path must go through the closed Door at (94, 92)"
    );

    // Set the crew's path.
    set_crew_path(&mut engine, 93, 90, path.clone());

    // Door is initially closed.
    assert_eq!(
        engine.tile_map().state(94, 92),
        Some(TileState::Door { open: false }),
        "door starts closed"
    );

    // Tick until the crew arrives at (94, 99), recording door state.
    let crew_entity = crew_entity_at(&mut engine, 93, 90).expect("crew at spawn");
    let mut door_opened = false;
    let mut crew_stepped_on_door = false;
    let mut crew_stepped_past_door = false;
    for _ in 0..1000 {
        let crew_pos = engine.ecs.get::<Position>(crew_entity).map(|p| (p.x, p.y));
        if crew_pos == Some((94, 92)) {
            crew_stepped_on_door = true;
        }
        if crew_stepped_on_door && crew_pos == Some((94, 93)) {
            crew_stepped_past_door = true;
        }
        if crew_pos == Some((94, 99)) {
            break;
        }
        engine.tick();
        let state = engine.tile_map().state(94, 92);
        if state == Some(TileState::Door { open: true }) {
            door_opened = true;
        }
    }

    assert!(door_opened, "door should open while crew stands next to it");
    assert!(crew_stepped_on_door, "crew should step onto the door tile");
    assert!(crew_stepped_past_door, "crew should step past the door");
    assert!(
        crew_at(&mut engine, 94, 99),
        "crew should arrive at (94, 99)"
    );
    // Door should be closed again afterward.
    assert_eq!(
        engine.tile_map().state(94, 92),
        Some(TileState::Door { open: false }),
        "door should close after crew passes"
    );
    // OpenedDoor should be empty (no door left to close).
    let opened = engine.ecs.get::<OpenedDoor>(crew_entity);
    assert!(
        opened.is_none_or(|od| od.0.is_empty()),
        "OpenedDoor should be empty after door closes"
    );
}

#[test]
fn crew_door_player_blocks_close() {
    let mut engine = GameEngine::new_demo_scene();

    // Spawn a crew just west of the closed Door at (94, 92).
    spawn_crew_at(&mut engine, 93, 90);
    let path = find_path(
        crate::game::defs::Defs::builtin(),
        engine.tile_map(),
        (93, 90),
        (94, 99),
    )
    .expect("path should exist");
    set_crew_path(&mut engine, 93, 90, path);

    // Move the player onto the door tile (94, 92).
    let player = engine.player().expect("player exists");
    engine
        .ecs
        .entity_mut(player)
        .insert(Position::primary(94, 92));

    // Tick until the crew reaches the door tile (next to player).
    let crew_entity = crew_entity_at(&mut engine, 93, 90).expect("crew at spawn");
    for _ in 0..100 {
        engine.tick();
        let crew_pos = engine.ecs.get::<Position>(crew_entity).map(|p| (p.x, p.y));
        if crew_pos == Some((93, 92)) {
            // Crew is next to the door, door should be open
            break;
        }
    }

    // Door should be open (crew opened it).
    assert_eq!(
        engine.tile_map().state(94, 92),
        Some(TileState::Door { open: true }),
        "door should be open when crew reaches it"
    );

    // Player stands on the door; crew tries to close but can't.
    // Door should stay open while player is on it.
    engine.tick();
    assert_eq!(
        engine.tile_map().state(94, 92),
        Some(TileState::Door { open: true }),
        "door stays open while player stands on it"
    );

    // Move the player off the door.
    engine
        .ecs
        .entity_mut(player)
        .insert(Position::primary(94, 91));

    // Tick until door closes.
    for _ in 0..20 {
        engine.tick();
        if engine.tile_map().state(94, 92) == Some(TileState::Door { open: false }) {
            break;
        }
    }
    assert_eq!(
        engine.tile_map().state(94, 92),
        Some(TileState::Door { open: false }),
        "door should close after player leaves"
    );
}

#[test]
fn crew_player_opened_door_stays_open() {
    let mut engine = GameEngine::new_demo_scene();

    // Player opens the door at (94, 92) via Interact.
    let player = engine.player().expect("player exists");
    engine
        .ecs
        .entity_mut(player)
        .insert(Position::primary(93, 92));
    engine.ecs.entity_mut(player).insert(Heading::E);
    engine.enqueue(crate::game::world::PlayerCommand::Interact);
    engine.tick();
    assert_eq!(
        engine.tile_map().state(94, 92),
        Some(TileState::Door { open: true }),
        "player opened the door"
    );

    // Spawn a crew west of the door with a path through it.
    spawn_crew_at(&mut engine, 93, 90);
    let path = find_path(
        crate::game::defs::Defs::builtin(),
        engine.tile_map(),
        (93, 90),
        (94, 99),
    )
    .expect("path should exist");
    set_crew_path(&mut engine, 93, 90, path);

    // Crew walks through the player-opened door.
    for _ in 0..100 {
        engine.tick();
        if crew_at(&mut engine, 94, 99) {
            break;
        }
    }
    assert!(crew_at(&mut engine, 94, 99), "crew walked through door");
    // Door stays open (player opened it, crew doesn't close it).
    assert_eq!(
        engine.tile_map().state(94, 92),
        Some(TileState::Door { open: true }),
        "player-opened door stays open after crew passes"
    );
}

#[test]
fn crew_path_cleared_when_tile_becomes_wall() {
    let mut engine = GameEngine::new_with_test_room();
    spawn_crew_at(&mut engine, 3, 5);

    // Path: move right to (4, 5).
    set_crew_path(&mut engine, 3, 5, vec![(4, 5)]);

    // Tick once to start moving.
    engine.tick();
    assert!(crew_at(&mut engine, 4, 5), "crew moved to (4, 5)");

    // Now make (5, 5) a wall while crew is at (4, 5) with path to (5, 5).
    // Give crew a path to (5, 5).
    set_crew_path(&mut engine, 4, 5, vec![(5, 5)]);
    engine
        .tile_map_mut()
        .set_tile(5, 5, TileKind::Wall)
        .expect("set wall");

    // Cooldown is 3 after the move; tick until it expires and the path
    // check runs.
    for _ in 0..4 {
        engine.tick();
    }
    let path = crew_path(&mut engine);
    assert_eq!(path, Some(vec![]), "path cleared when tile becomes wall");
    // Crew should not have moved into the wall.
    assert!(crew_at(&mut engine, 4, 5), "crew did not move into wall");
}

#[test]
fn crew_facing_updates_on_step() {
    let mut engine = GameEngine::new_with_test_room();
    spawn_crew_at(&mut engine, 5, 5);

    // Path: step left to (4, 5).
    set_crew_path(&mut engine, 5, 5, vec![(4, 5)]);

    // Tick until the crew moves left.
    for _ in 0..5 {
        engine.tick();
    }
    assert!(crew_at(&mut engine, 4, 5), "crew moved left");
    assert_eq!(
        crew_facing(&mut engine),
        Some((-1, 0)),
        "crew facing left after stepping left"
    );
}

#[test]
fn crew_can_enter_door_open_and_closed() {
    let mut map = TileMap::filled(5, 5, TileKind::Floor);
    map.set_tile(2, 2, TileKind::Door).unwrap();
    // Closed door: crew can enter.
    assert!(
        crew_can_enter(crate::game::defs::Defs::builtin(), &map, 2, 2),
        "closed door is passable for crew"
    );
    // Open door: crew can enter.
    map.set_state(2, 2, TileState::Door { open: true }).unwrap();
    assert!(
        crew_can_enter(crate::game::defs::Defs::builtin(), &map, 2, 2),
        "open door is passable for crew"
    );
    // Wall: cannot enter.
    map.set_tile(1, 2, TileKind::Wall).unwrap();
    assert!(
        !crew_can_enter(crate::game::defs::Defs::builtin(), &map, 1, 2),
        "wall is not passable"
    );
    // Out of bounds: cannot enter.
    assert!(
        !crew_can_enter(crate::game::defs::Defs::builtin(), &map, 5, 2),
        "out of bounds is not passable"
    );
}

// ---- Crew routine acceptance tests (issue #87) ----

/// Test that the routine table is valid: every home/work in the routines of the defs
/// passes crew_can_enter, and find_path from home to work is Some.
#[test]
fn crew_routine_validate_demo_routines() {
    let engine = GameEngine::new_demo_scene();
    assert!(
        crate::game::routine::validate_routines(
            engine.grids(),
            engine.defs(),
            crate::game::routine::Station::Small
        ),
        "all demo routines must be valid"
    );
}

/// Test that at tick 0, the crew are at their bunks (home positions).
#[test]
fn crew_at_bunks_at_tick_0() {
    let mut engine = GameEngine::new_demo_scene();
    // Crew 0: Engineer, home (85, 81)
    // Crew 1: Engineer, home (87, 81)
    // Crew 2: Quartermaster, home (89, 81)
    // Crew 3: Quartermaster, home (91, 81)
    // Crew 5: Medic, home (93, 83)
    let crew_positions: Vec<(u16, u16)> = engine
        .ecs
        .query_filtered::<(&Position, &Crew), bevy_ecs::query::Without<crate::game::test_room::Player>>()
        .iter(&engine.ecs)
        .map(|(pos, _)| (pos.x, pos.y))
        .collect();
    assert_eq!(crew_positions.len(), 5);
    assert!(
        crew_positions.contains(&(85, 81)),
        "crew 0 at home (85, 81)"
    );
    assert!(
        crew_positions.contains(&(87, 81)),
        "crew 1 at home (87, 81)"
    );
    assert!(
        crew_positions.contains(&(89, 81)),
        "crew 2 at home (89, 81)"
    );
    assert!(
        crew_positions.contains(&(91, 81)),
        "crew 3 at home (91, 81)"
    );
}

/// Test that crew #2 (Quartermaster, work at (104, 101)) reaches storage
/// within WANDER_RADIUS of work spot after path_len * 3 + 30 ticks.
#[test]
fn crew_2_reaches_storage() {
    let mut engine = GameEngine::new_demo_scene();
    crate::game::test_support::know_every_site(&mut engine);
    // Crew 2 is at index 2 (0-based), home (89, 81), work (104, 101), phase Work, 150 ticks
    // Find crew 2 entity
    let crew_entity = engine
        .ecs
        .query::<(Entity, &Position, &Crew, &Routine)>()
        .iter(&engine.ecs)
        .find_map(|(e, pos, _, routine)| {
            if routine.def_index == 2 && pos.x == 89 && pos.y == 81 {
                Some(e)
            } else {
                None
            }
        })
        .expect("crew 2 at home");

    // Calculate path from home to work
    let path = find_path(
        crate::game::defs::Defs::builtin(),
        engine.tile_map(),
        (89, 81),
        (104, 101),
    )
    .expect("path exists");
    let path_len = path.len();
    // Time = path_len * 3 (ticks_per_step) + 30 (buffer)
    let ticks_to_arrive = path_len * 3 + 30;

    // Run ticks
    for _ in 0..ticks_to_arrive {
        engine.tick();
    }

    // Verify crew 2 is within WANDER_RADIUS of work spot (104, 101)
    let crew_pos = engine
        .ecs
        .get::<Position>(crew_entity)
        .expect("crew position");
    let dx = crew_pos.x as i32 - 104;
    let dy = crew_pos.y as i32 - 101;
    let dist = dx.abs() + dy.abs();
    assert!(
        dist <= crate::game::routine::WANDER_RADIUS as i32,
        "crew 2 should be within WANDER_RADIUS of (104, 101), was at ({}, {}) dist={}",
        crew_pos.x,
        crew_pos.y,
        dist
    );
    // Print path length for final comment
    println!(
        "crew_2_reaches_storage: path_len={}, ticks_to_arrive={}",
        path_len, ticks_to_arrive
    );
}

/// Test that crew #0 (Engineer, work at (78, 98)) reaches engineering
/// within WANDER_RADIUS of work spot, and goes back to their bunk when their
/// hours say so.
#[test]
fn crew_0_work_then_home_cycle() {
    let mut engine = GameEngine::new_demo_scene();
    crate::game::test_support::know_every_site(&mut engine);
    // Crew 0: def_index=0, home (85, 81), work (78, 98)
    let crew_entity = engine
        .ecs
        .query::<(Entity, &Position, &Crew, &Routine)>()
        .iter(&engine.ecs)
        .find_map(|(e, pos, _, routine)| {
            if routine.def_index == 0 && pos.x == 85 && pos.y == 81 {
                Some(e)
            } else {
                None
            }
        })
        .expect("crew 0 at home");

    // Path from home (85, 81) to work (78, 98)
    let path_to_work = find_path(
        crate::game::defs::Defs::builtin(),
        engine.tile_map(),
        (85, 81),
        (78, 98),
    )
    .expect("path to work exists");
    let path_len_to_work = path_to_work.len();
    let ticks_to_work = path_len_to_work * 3 + 30;

    // Run until crew reaches work
    for _ in 0..ticks_to_work {
        engine.tick();
    }

    // Verify at work (within WANDER_RADIUS of (78, 98))
    let crew_pos = engine
        .ecs
        .get::<Position>(crew_entity)
        .expect("crew position");
    let dx = crew_pos.x as i32 - 78;
    let dy = crew_pos.y as i32 - 98;
    let dist = dx.abs() + dy.abs();
    assert!(
        dist <= crate::game::routine::WANDER_RADIUS as i32,
        "crew 0 should be within WANDER_RADIUS of work (78, 98), was at ({}, {}) dist={}",
        crew_pos.x,
        crew_pos.y,
        dist
    );

    // Without hours to keep they stay at work.
    let routine = engine.ecs.get::<Routine>(crew_entity).expect("routine");
    assert_eq!(
        routine.phase,
        crate::game::routine::Phase::Work,
        "phase should be Work"
    );

    // Now the hours they keep have them off.
    let free = crate::game::clock::Schedule([crate::game::clock::Slot::Free; 24]);
    // They have had their fill of fun.
    let fun = crate::game::fun::Fun {
        level: crate::game::fun::FULL,
        at: None,
    };
    engine.ecs.entity_mut(crew_entity).insert((free, fun));
    engine.tick();

    // Phase should now be Home
    let routine = engine.ecs.get::<Routine>(crew_entity).expect("routine");
    assert_eq!(
        routine.phase,
        crate::game::routine::Phase::Home,
        "phase should be Home off shift"
    );

    // Path from work (78, 98) to home (85, 81)
    let path_to_home = find_path(
        crate::game::defs::Defs::builtin(),
        engine.tile_map(),
        (78, 98),
        (85, 81),
    )
    .expect("path to home exists");
    let path_len_to_home = path_to_home.len();
    let ticks_to_home = path_len_to_home * 3 + 30;

    // Run until crew reaches home (total ~580 ticks from start)
    for _ in 0..ticks_to_home {
        engine.tick();
    }

    // Verify crew 0 is within WANDER_RADIUS of home (85, 81)
    let crew_pos = engine
        .ecs
        .get::<Position>(crew_entity)
        .expect("crew position");
    let dx = crew_pos.x as i32 - 85;
    let dy = crew_pos.y as i32 - 81;
    let dist = dx.abs() + dy.abs();
    assert!(
        dist <= crate::game::routine::WANDER_RADIUS as i32,
        "crew 0 should be within WANDER_RADIUS of home (85, 81), was at ({}, {}) dist={}",
        crew_pos.x,
        crew_pos.y,
        dist
    );

    println!("crew_0_work_then_home_cycle: path_to_work_len={}, path_to_home_len={}, ticks_to_work={}, ticks_to_home={}",
             path_len_to_work, path_len_to_home, ticks_to_work, ticks_to_home);
}

/// Test that crew #0 passes through the engineering doorway at (80, 92).
#[test]
fn crew_0_passes_engineering_doorway() {
    let mut engine = GameEngine::new_demo_scene();
    crate::game::test_support::know_every_site(&mut engine);
    let crew_entity = engine
        .ecs
        .query::<(Entity, &Position, &Crew, &Routine)>()
        .iter(&engine.ecs)
        .find_map(|(e, pos, _, routine)| {
            if routine.def_index == 0 && pos.x == 85 && pos.y == 81 {
                Some(e)
            } else {
                None
            }
        })
        .expect("crew 0 at home");

    // Track if crew passes through (80, 92)
    let mut passed_doorway = false;
    let path_to_work = find_path(
        crate::game::defs::Defs::builtin(),
        engine.tile_map(),
        (85, 81),
        (78, 98),
    )
    .expect("path exists");

    // Run until crew reaches work
    for _ in 0..path_to_work.len() * 3 + 30 {
        let crew_pos = engine.ecs.get::<Position>(crew_entity).map(|p| (p.x, p.y));
        if crew_pos == Some((80, 92)) {
            passed_doorway = true;
        }
        engine.tick();
    }

    assert!(
        passed_doorway,
        "crew 0 should pass through engineering doorway at (80, 92)"
    );
}

/// Test that wandering stays inside the room over 3000 ticks.
#[test]
fn crew_wandering_stays_in_room() {
    let mut engine = GameEngine::new_demo_scene();
    crate::game::test_support::know_every_site(&mut engine);
    // Run 3000 ticks and verify all crew stay in their phase's room WHEN IDLE (wandering).
    // When walking (Path non-empty), they transit through the corridor.
    for _ in 0..3000 {
        engine.tick();
        let crew: Vec<(u64, Position, Routine)> = engine
            .ecs
            .query::<(&PersistId, &Position, &Crew, &Routine)>()
            .iter(&engine.ecs)
            .map(|(pid, pos, _, routine)| (pid.0, *pos, routine.clone()))
            .collect();

        for (persist_id, pos, routine) in crew {
            // Get the path separately to check if idle.
            let path = engine
                .ecs
                .query::<(&PersistId, &Path)>()
                .iter(&engine.ecs)
                .find_map(|(pid, p)| {
                    if pid.0 == persist_id {
                        Some(p.0.clone())
                    } else {
                        None
                    }
                });
            // Only check room containment when idle (Path is empty or None).
            // When Path is non-empty, crew are walking between rooms via the corridor.
            if path.is_none() || path.as_ref().unwrap().is_empty() {
                let def = engine.defs().routine(routine.def_index).unwrap();
                let room = crate::game::routine::routine_spot(def, routine.phase).room;
                // Check crew is inside their phase's room
                assert!(
                    pos.x >= room.min.0
                        && pos.x <= room.max.0
                        && pos.y >= room.min.1
                        && pos.y <= room.max.1,
                    "crew {} left room while idle: pos=({}, {}), room=({:?})",
                    persist_id,
                    pos.x,
                    pos.y,
                    room
                );
            }
        }
    }
}

/// Test that the closed door at (94, 92) stays closed over 3000 ticks
/// (no crew route through sealed SE room).
#[test]
fn sealed_door_stays_closed_3000_ticks() {
    let mut engine = GameEngine::new_demo_scene();

    // Verify door at (94, 92) is initially closed
    assert_eq!(
        engine.tile_map().state(94, 92),
        Some(TileState::Door { open: false }),
        "door at (94, 92) starts closed"
    );

    // Run 3000 ticks
    for _ in 0..3000 {
        engine.tick();
        // Door should remain closed
        let state = engine.tile_map().state(94, 92);
        assert_eq!(
            state,
            Some(TileState::Door { open: false }),
            "door at (94, 92) should stay closed, got {:?}",
            state
        );
    }
}

/// 3000 ticks of the demo stay fast (about 1.7 s on a desktop, debug
/// build, since the air has had gases; CI's runners, busy with the tests
/// beside this one, take about twice that). A guard against big
/// slowdowns; `examples/bench_tick.rs` (release) is the close watch.
///
/// The clock also counts time lost to the tests running beside this one
/// and to a busy CI machine, so one slow try proves nothing: it fails only
/// when every try is over the limit.
#[test]
fn crew_3000_ticks_under_5_seconds() {
    const LIMIT: std::time::Duration = std::time::Duration::from_secs(5);
    const TRIES: usize = 3;
    let mut took = Vec::new();
    for _ in 0..TRIES {
        let mut engine = GameEngine::new_demo_scene();
        let start = std::time::Instant::now();
        for _ in 0..3000 {
            engine.tick();
        }
        let elapsed = start.elapsed();
        if elapsed < LIMIT {
            return;
        }
        took.push(elapsed);
    }
    panic!("3000 ticks took {took:?}, never under {LIMIT:?}");
}

/// Test crew facing: a crew member stepping left ends with Heading::W.
#[test]
fn crew_facing_left_step() {
    let mut engine = GameEngine::new_with_test_room();
    spawn_crew_at(&mut engine, 5, 5);
    // Path: step left to (4, 5)
    set_crew_path(&mut engine, 5, 5, vec![(4, 5)]);

    // Tick until the crew moves left (speed 3: tick 1 moves, ticks 2-3 cooldown, tick 4 moves if path not empty)
    for _ in 0..5 {
        engine.tick();
    }
    assert!(crew_at(&mut engine, 4, 5), "crew moved left");
    let facing = crew_facing(&mut engine);
    assert_eq!(
        facing,
        Some((-1, 0)),
        "crew facing left after stepping left, got {:?}",
        facing
    );
}

/// Items in the doorway don't keep a crew member's door open: it closes
/// behind them and pushes the items out.
#[test]
fn crew_close_their_door_on_items_and_push_them_out() {
    let mut engine = GameEngine::new_demo_scene();
    let door = Position::primary(94, 92);
    let _ = engine
        .tile_map_mut()
        .set_state(94, 92, TileState::Door { open: true });
    let crew = engine.spawn_with_id((
        crate::game::test_room::Crew,
        Position::primary(94, 94),
        Path(Vec::new()),
        MoveSpeed { ticks_per_step: 3 },
        StepCooldown(0),
        OpenedDoor(vec![door]),
    ));
    let item = engine.spawn_with_id((door, crate::game::items::item_of_kind(1, 3)));
    engine.tick();
    assert_eq!(
        engine.tile_map().state(94, 92),
        Some(TileState::Door { open: false })
    );
    assert_eq!(
        engine.ecs.get::<OpenedDoor>(crew),
        Some(&OpenedDoor(Vec::new()))
    );
    let at = *engine.ecs.get::<Position>(item).unwrap();
    assert_ne!(at, door);
    assert!(!engine.tile_map().is_blocked(at.x, at.y));
}

/// A routine spot on another level (here: level 1, up the station's
/// stairs) is walked to across levels, and the crew member counts as at
/// the spot there: routines are no longer tied to the station's base level.
#[test]
fn a_routine_spot_on_another_level_is_reached() {
    let mut engine = GameEngine::new_demo_scene();
    crate::game::test_support::know_every_site(&mut engine);
    let defs = engine.defs().clone();
    let station = engine.grids().primary();
    let base = &station.level(0).unwrap().tile_map;
    let landing = (0..base.height())
        .flat_map(|y| (0..base.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| base.tile(x, y) == Some(TileKind::Stairs))
        .find_map(|(x, y)| {
            crate::game::vertical::stairs_up(station, &defs, Position::new(station.id, x, y, 0))
        })
        .expect("the demo station has stairs up");
    assert_eq!(landing.z, 1);

    let (crew_entity, def_index, start) = engine
        .ecs
        .query::<(Entity, &Position, &Crew, &Routine)>()
        .iter(&engine.ecs)
        .map(|(e, p, _, r)| (e, r.def_index, *p))
        .min_by_key(|(_, i, _)| *i)
        .expect("demo crew");
    let path = crate::game::pathfinding::find_path_across(engine.grids(), &defs, start, landing)
        .expect("a way up");

    {
        let mut defs = engine.ecs.resource_mut::<crate::game::defs::Defs>();
        let routine = &mut defs.routines[usize::from(def_index)];
        routine.work = crate::game::routine::RoutineSpot {
            grid: landing.grid.0,
            z: landing.z,
            x: landing.x,
            y: landing.y,
            room: crate::game::routine::RoomRect {
                min: (landing.x.saturating_sub(2), landing.y.saturating_sub(2)),
                max: (landing.x + 2, landing.y + 2),
            },
        };
        routine.home = routine.work;
    }
    for _ in 0..path.len() * 3 + 30 {
        engine.tick();
    }
    let at = *engine.ecs.get::<Position>(crew_entity).unwrap();
    let dist = at.x.abs_diff(landing.x) + at.y.abs_diff(landing.y);
    assert!(
        at.z == 1 && dist <= crate::game::routine::WANDER_RADIUS,
        "crew should be at its level-1 spot {landing:?}, is at {at:?}"
    );
}

/// A wander target that can't be reached (here: the crew member is walled
/// into a one-tile cell, and most targets within the wander radius are
/// floor beyond the walls) still starts the next idle wait. Before, the
/// failed search left `idle_ticks_left` at 0, so every tick drew a new
/// target from `SimRng` and ran A* again.
#[test]
fn an_unreachable_wander_target_waits_before_the_next_try() {
    let mut engine = GameEngine::new_demo_scene();
    let mut crew: Vec<(Entity, u8, Position)> = engine
        .ecs
        .query::<(Entity, &Position, &Crew, &Routine)>()
        .iter(&engine.ecs)
        .map(|(e, p, _, r)| (e, r.def_index, *p))
        .collect();
    crew.sort_by_key(|c| c.1);
    let (entity, def_index, spot) = crew[0];
    // Only this crew member draws from the RNG.
    for &(other, ..) in &crew[1..] {
        engine.ecs.despawn(other);
    }
    {
        let mut defs = engine.ecs.resource_mut::<crate::game::defs::Defs>();
        let routine = &mut defs.routines[usize::from(def_index)];
        routine.home = crate::game::routine::RoutineSpot {
            grid: spot.grid.0,
            z: spot.z,
            x: spot.x,
            y: spot.y,
            room: crate::game::routine::RoomRect {
                min: (spot.x - 2, spot.y - 2),
                max: (spot.x + 2, spot.y + 2),
            },
        };
        routine.work = routine.home;
    }
    // Walls round the spot; floor beyond them, inside the wander room.
    let map = &mut engine.base_level_mut().tile_map;
    for dy in -2i32..=2 {
        for dx in -2i32..=2 {
            let (x, y) = ((spot.x as i32 + dx) as u16, (spot.y as i32 + dy) as u16);
            let ring = dx.abs().max(dy.abs()) == 1;
            let kind = if ring {
                TileKind::Wall
            } else {
                TileKind::Floor
            };
            map.set_tile(x, y, kind).unwrap();
        }
    }
    engine.ecs.entity_mut(entity).insert((
        spot,
        Path(vec![]),
        Routine {
            def_index,
            phase: crate::game::routine::Phase::Home,
            idle_ticks_left: 0,
            replan_ticks_left: 0,
        },
    ));

    let rng = |engine: &GameEngine| engine.ecs.resource::<SimRng>().state();
    let ticks = 400;
    let mut draws = 0;
    for _ in 0..ticks {
        let before = rng(&engine);
        engine.tick();
        if rng(&engine) != before {
            draws += 1;
        }
    }
    assert_eq!(*engine.ecs.get::<Position>(entity).unwrap(), spot);
    // One try per idle wait at most (waits are at least WANDER_MIN_TICKS).
    let most = ticks / crate::game::routine::WANDER_MIN_TICKS as usize + 1;
    assert!(
        draws <= most,
        "{draws} ticks drew from the RNG, at most {most} should"
    );
}

/// A crew member who crosses a dock while someone stands in the door it
/// opened behind it still closes that door once the doorway is clear: the
/// door is remembered on its own grid, not forgotten at the dock.
#[test]
fn a_door_held_open_behind_a_dock_crossing_is_closed_later() {
    use crate::game::demo_scene::{SHUTTLE_PORT, STATION_PORT};
    let mut engine = GameEngine::new_demo_scene();
    let station = crate::game::GridId::PRIMARY;
    let ship = crate::game::GridId(1);
    // Open both ports; a door just inside the station's port, open.
    let door = Position::new(station, STATION_PORT.0 - 1, STATION_PORT.1, 0);
    for (g, (x, y)) in [(station, STATION_PORT), (ship, SHUTTLE_PORT)] {
        let map = &mut engine
            .grids_mut()
            .get_mut(g)
            .unwrap()
            .level_mut(0)
            .unwrap()
            .tile_map;
        map.set_state(x, y, TileState::Airlock { sealed: false })
            .unwrap();
    }
    {
        let map = &mut engine.base_level_mut().tile_map;
        map.set_tile(door.x, door.y, TileKind::Door).unwrap();
        map.set_state(door.x, door.y, TileState::Door { open: true })
            .unwrap();
    }
    // The crew member is on the station port, about to cross, having
    // opened the door; the player stands in the doorway.
    let crew = crate::game::test_support::station_crew(&engine)[0];
    let port = Position::new(station, STATION_PORT.0, STATION_PORT.1, 0);
    let across = Position::new(ship, SHUTTLE_PORT.0, SHUTTLE_PORT.1, 0);
    let mut c = engine.ecs.entity_mut(crew);
    c.remove::<Routine>();
    c.insert((
        port,
        Path(vec![across]),
        OpenedDoor(vec![door]),
        StepCooldown(0),
    ));
    let player = engine.player().unwrap();
    *engine.ecs.get_mut::<Position>(player).unwrap() = door;

    let door_open = |engine: &GameEngine| {
        engine.base_level().tile_map.state(door.x, door.y) == Some(TileState::Door { open: true })
    };
    for _ in 0..10 {
        // Only the walking: a whole tick would find them work to do.
        bevy_ecs::system::RunSystemOnce::run_system_once(&mut engine.ecs, crew_move_system);
        if engine.ecs.get::<Position>(crew).unwrap().grid == ship {
            break;
        }
    }
    assert_eq!(
        engine.ecs.get::<Position>(crew).unwrap().grid,
        ship,
        "crossed"
    );
    assert!(door_open(&engine), "held open by the player");
    // The player steps out of the doorway: the crew member closes it.
    *engine.ecs.get_mut::<Position>(player).unwrap() =
        Position::new(station, door.x - 1, door.y, 0);
    for _ in 0..10 {
        bevy_ecs::system::RunSystemOnce::run_system_once(&mut engine.ecs, crew_move_system);
    }
    assert!(!door_open(&engine), "closed once the doorway is clear");
    assert!(engine.ecs.get::<OpenedDoor>(crew).unwrap().0.is_empty());
}

/// A crew member remembers every door it opens, once each, and closes each
/// as soon as its doorway is clear: one held open by the player doesn't keep
/// the other open.
#[test]
fn crew_remember_and_close_two_doors() {
    let mut engine = GameEngine::new_demo_scene();
    let a = Position::primary(94, 92);
    // A second door, built where the demo has none.
    let b = Position::primary(91, 94);
    engine
        .tile_map_mut()
        .set_tile(b.x, b.y, TileKind::Door)
        .unwrap();
    for door in [a, b] {
        let _ = engine
            .tile_map_mut()
            .set_state(door.x, door.y, TileState::Door { open: true });
    }
    let crew = engine.spawn_with_id((
        crate::game::test_room::Crew,
        Position::primary(94, 94),
        Path(Vec::new()),
        MoveSpeed { ticks_per_step: 3 },
        StepCooldown(0),
        OpenedDoor(Vec::new()),
    ));
    remember_door(&mut engine.ecs, crew, a);
    remember_door(&mut engine.ecs, crew, b);
    remember_door(&mut engine.ecs, crew, a);
    assert_eq!(engine.ecs.get::<OpenedDoor>(crew).unwrap().0, vec![a, b]);

    let player = engine.player().unwrap();
    *engine.ecs.get_mut::<Position>(player).unwrap() = b;
    let open = |engine: &GameEngine, d: Position| {
        engine.tile_map().state(d.x, d.y) == Some(TileState::Door { open: true })
    };
    engine.tick();
    assert!(!open(&engine, a), "the clear doorway closes");
    assert!(open(&engine, b), "the player holds the other open");
    assert_eq!(engine.ecs.get::<OpenedDoor>(crew).unwrap().0, vec![b]);

    *engine.ecs.get_mut::<Position>(player).unwrap() = Position::primary(b.x, b.y + 1);
    for _ in 0..10 {
        engine.tick();
    }
    assert!(!open(&engine, b), "closed once its doorway is clear");
    assert!(engine.ecs.get::<OpenedDoor>(crew).unwrap().0.is_empty());
}

/// Crossing a dock to a grid turned to this one, a crew member faces in
/// from the far port, in the far grid's frame.
#[test]
fn crossing_a_turned_dock_faces_in_from_the_far_port() {
    use crate::game::demo_scene::{SHUTTLE_PORT, STATION_PORT};
    use crate::game::dock::DockLink;
    let mut engine = GameEngine::new_demo_scene();
    let station = crate::game::GridId::PRIMARY;
    let ship = crate::game::GridId(1);
    let port = Position::new(station, STATION_PORT.0, STATION_PORT.1, 0);
    let across = Position::new(ship, SHUTTLE_PORT.0, SHUTTLE_PORT.1, 0);
    // Turn the shuttle's side of the link: its port now opens north.
    let link = *engine.grids().docks.link_at(port).expect("docked");
    let (mut parent, mut child) = (link.parent, link.child);
    for side in [&mut parent, &mut child] {
        if side.grid == ship {
            side.normal = (0, -1);
        }
    }
    let docks = &mut engine.grids_mut().docks;
    docks.remove(link.child.grid);
    docks.add(DockLink::new(parent, child)).unwrap();
    for (g, (x, y)) in [(station, STATION_PORT), (ship, SHUTTLE_PORT)] {
        engine
            .grids_mut()
            .get_mut(g)
            .unwrap()
            .level_mut(0)
            .unwrap()
            .tile_map
            .set_state(x, y, TileState::Airlock { sealed: false })
            .unwrap();
    }
    let crew = crate::game::test_support::station_crew(&engine)[0];
    let mut c = engine.ecs.entity_mut(crew);
    c.remove::<Routine>();
    c.insert((port, Path(vec![across]), StepCooldown(0)));
    for _ in 0..10 {
        // Only the walking: a whole tick would see the turned shuttle
        // overlapping the station and undock it.
        bevy_ecs::system::RunSystemOnce::run_system_once(&mut engine.ecs, crew_move_system);
        if engine.ecs.get::<Position>(crew).unwrap().grid == ship {
            break;
        }
    }
    assert_eq!(engine.ecs.get::<Position>(crew).unwrap().grid, ship);
    assert_eq!(engine.ecs.get::<Heading>(crew), Some(&Heading::S));
}
