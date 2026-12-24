use super::*;

fn empty_10x10() -> TileMap {
    TileMap::filled(10, 10, TileKind::Floor)
}

#[test]
fn the_nearest_place_found_is_the_closest_by_steps_and_the_search_is_capped() {
    let defs = crate::game::defs::Defs::builtin();
    let mut engine = crate::game::GameEngine::new_with_test_room();
    let map = &mut engine.base_level_mut().tile_map;
    // A wall between (2, 4) and the goal at (4, 4): the way round is longer.
    for y in 2..=6 {
        map.set_tile(3, y, TileKind::Wall).unwrap();
    }
    let grids = engine.grids();
    let start = Position::primary(2, 4);
    let goals = [Position::primary(4, 4), Position::primary(2, 8)];
    let way = find_nearest_across(grids, defs, start, 1000, |p| goals.contains(&p))
        .expect("one is in reach");
    assert_eq!(
        way.last(),
        Some(&Position::primary(2, 8)),
        "four steps, not six"
    );
    assert_eq!(way.len(), 4);
    let here = find_nearest_across(grids, defs, start, 1000, |p| p == start);
    assert_eq!(here, Some(vec![]));
    let capped = find_nearest_across(grids, defs, start, 3, |p| goals.contains(&p));
    assert_eq!(capped, None, "gave up");
}

#[test]
fn crew_never_choose_to_step_onto_open() {
    let mut map = empty_10x10();
    map.set_tile(5, 5, TileKind::Open).unwrap();
    assert!(!crew_can_enter(
        crate::game::defs::Defs::builtin(),
        &map,
        5,
        5
    ));
    let path =
        find_path(crate::game::defs::Defs::builtin(), &map, (4, 5), (6, 5)).expect("a way round");
    assert!(!path.contains(&(5, 5)));
}

#[test]
fn crew_go_round_a_broken_window_unless_it_is_the_only_way() {
    let defs = crate::game::defs::Defs::builtin();
    let mut map = empty_10x10();
    for y in 0..10 {
        map.set_tile(5, y, TileKind::Wall).unwrap();
    }
    map.set_tile(5, 5, TileKind::BrokenWindow).unwrap();
    let through = find_path(defs, &map, (4, 5), (6, 5)).expect("the only way");
    assert!(through.contains(&(5, 5)));
    map.set_tile(5, 0, TileKind::Floor).unwrap();
    let round = find_path(defs, &map, (4, 5), (6, 5)).expect("a way round");
    assert!(!round.contains(&(5, 5)));
}

#[test]
fn path_10x10_room_length_14() {
    let map = empty_10x10();
    let path = find_path(crate::game::defs::Defs::builtin(), &map, (1, 1), (8, 8))
        .expect("path should exist");
    assert_eq!(path.len(), 14, "Manhattan distance from (1,1) to (8,8)");
    assert_eq!(path.last(), Some(&(8, 8)), "path ends at goal");
    // Every step is a 4-neighbor
    let mut prev = (1, 1);
    for &step in &path {
        assert!(
            step.0.abs_diff(prev.0) + step.1.abs_diff(prev.1) == 1,
            "step {:?} is not a 4-neighbor of {:?}",
            step,
            prev
        );
        prev = step;
    }
}

#[test]
fn start_equals_goal() {
    let map = empty_10x10();
    assert_eq!(
        find_path(crate::game::defs::Defs::builtin(), &map, (5, 5), (5, 5)),
        Some(vec![])
    );
}

#[test]
fn goal_inside_wall_returns_none() {
    let mut map = empty_10x10();
    let _ = map.set_tile(5, 5, TileKind::Wall);
    assert_eq!(
        find_path(crate::game::defs::Defs::builtin(), &map, (1, 1), (5, 5)),
        None
    );
}

#[test]
fn goal_walled_off_returns_none() {
    let mut map = empty_10x10();
    // Surround (5,5) with walls so it cannot be entered.
    for (x, y) in [(4, 5), (6, 5), (5, 4), (5, 6)] {
        let _ = map.set_tile(x, y, TileKind::Wall);
    }
    assert_eq!(
        find_path(crate::game::defs::Defs::builtin(), &map, (1, 1), (5, 5)),
        None
    );
}

#[test]
fn determinism_pinned_path() {
    let map = empty_10x10();
    let mut paths = Vec::new();
    for _ in 0..100 {
        paths.push(find_path(
            crate::game::defs::Defs::builtin(),
            &map,
            (1, 1),
            (5, 5),
        ));
    }
    let first = &paths[0];
    for p in &paths {
        assert_eq!(p, first, "path must be deterministic");
    }
    // Pin the exact path (tie-breaking must be fixed).
    let expected: Vec<(u16, u16)> = vec![
        (2, 1),
        (3, 1),
        (4, 1),
        (5, 1),
        (5, 2),
        (5, 3),
        (5, 4),
        (5, 5),
    ];
    assert_eq!(
        paths[0].clone(),
        Some(expected.clone()),
        "exact path should match pinned tie-broken route"
    );
}

#[test]
fn node_limit_none_in_under_one_second() {
    let mut map = TileMap::filled(180, 180, TileKind::Floor);
    // Wall off a target region completely.
    for y in 90..=94 {
        for x in 90..=94 {
            let _ = map.set_tile(x, y, TileKind::Wall);
        }
    }
    let start = std::time::Instant::now();
    let result = find_path(crate::game::defs::Defs::builtin(), &map, (0, 0), (92, 92));
    let elapsed = start.elapsed();
    assert!(result.is_none(), "walled-off target should be unreachable");
    assert!(
        elapsed.as_secs_f64() < 1.0,
        "node limit test should finish in under 1s, took {:?}",
        elapsed
    );
}

#[test]
fn door_cost_prefers_longer_open_route() {
    // 6x6 all-floor map with a closed Door at (2,2).
    // Direct route: (0,2)->(1,2)->(2,2 door)->(3,2) = 3 steps.
    // Around route (avoid door): (0,2)->(0,1)->(1,1)->(2,1)->(3,1)->(3,2) = 5 steps.
    //
    // Closed door: direct cost = 3 + 3 = 6, around = 5 -> around preferred.
    // Open door:   direct cost = 3, around = 5 -> direct preferred.
    let mut map = TileMap::filled(6, 6, TileKind::Floor);
    let _ = map.set_tile(2, 2, TileKind::Door);

    let start = (0, 2);
    let goal = (3, 2);

    let path_closed = find_path(crate::game::defs::Defs::builtin(), &map, start, goal)
        .expect("path should exist");
    assert_eq!(
        path_closed.len(),
        5,
        "closed door: longer open route preferred"
    );
    assert!(
        !path_closed.contains(&(2, 2)),
        "closed door route must avoid the door tile"
    );

    let _ = map.set_state(2, 2, TileState::Door { open: true });
    let path_open = find_path(crate::game::defs::Defs::builtin(), &map, start, goal)
        .expect("path should exist");
    assert_eq!(
        path_open,
        vec![(1, 2), (2, 2), (3, 2)],
        "open door: shorter through-door route taken"
    );
}

fn demo_station_map() -> TileMap {
    let mut map = TileMap::filled(
        TileMap::DEMO_ROOM_WIDTH,
        TileMap::DEMO_ROOM_HEIGHT,
        TileKind::Floor,
    );
    crate::game::demo_scene::build_demo_station(&mut map);
    map
}

#[test]
fn demo_path_through_closed_door() {
    let map = demo_station_map();
    // SE room's only entrance is the closed Door at (103, 93).
    let path = find_path(
        crate::game::defs::Defs::builtin(),
        &map,
        (90, 90),
        (103, 100),
    )
    .expect("path into SE room should exist");
    assert!(
        path.contains(&(103, 93)),
        "path must go through the closed Door at (103, 93)"
    );
    assert_eq!(path.last(), Some(&(103, 100)), "path ends at the goal");
}

#[test]
fn demo_path_past_sealed_airlock_returns_none() {
    let map = demo_station_map();
    // (117, 90) is outside the hull past the sealed airlock at (116, 90).
    assert_eq!(
        find_path(
            crate::game::defs::Defs::builtin(),
            &map,
            (90, 90),
            (117, 90)
        ),
        None
    );
}

#[test]
fn space_tile_blocks_pathfinding() {
    // A 5-wide corridor of Floor with a 1-wide Space gap at x=2.
    let mut map = TileMap::filled(5, 1, TileKind::Floor);
    let _ = map.set_tile(2, 0, TileKind::Space);
    // No path across the Space gap.
    assert_eq!(
        find_path(crate::game::defs::Defs::builtin(), &map, (0, 0), (4, 0)),
        None
    );
    // But each side is reachable from its own side.
    assert_eq!(
        find_path(crate::game::defs::Defs::builtin(), &map, (0, 0), (1, 0)),
        Some(vec![(1, 0)])
    );
    assert_eq!(
        find_path(crate::game::defs::Defs::builtin(), &map, (3, 0), (4, 0)),
        Some(vec![(4, 0)])
    );
}

#[test]
fn path_goes_around_space_tile() {
    // A 3x3 Floor block with Space in the center; path from one corner
    // to the opposite corner must go around the Space tile.
    let mut map = TileMap::filled(3, 3, TileKind::Floor);
    let _ = map.set_tile(1, 1, TileKind::Space);
    let path = find_path(crate::game::defs::Defs::builtin(), &map, (0, 0), (2, 2))
        .expect("path should exist around Space");
    assert!(
        !path.contains(&(1, 1)),
        "path must not cross the Space tile"
    );
    assert_eq!(path.last(), Some(&(2, 2)));
}
