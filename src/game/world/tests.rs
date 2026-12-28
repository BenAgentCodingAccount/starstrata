//! Unit tests for tiles, positions, inventories and moves.

use super::*;

#[test]
fn in_bounds_respects_edges() {
    let map = TileMap::filled(4, 3, TileKind::Floor);
    assert!(map.in_bounds(0, 0));
    assert!(map.in_bounds(3, 2));
    assert!(!map.in_bounds(4, 2));
    assert!(!map.in_bounds(3, 3));
    assert!(!map.in_bounds(0, 5));
}

#[test]
fn out_of_bounds_is_blocked() {
    let map = TileMap::filled(4, 3, TileKind::Floor);
    assert!(map.is_blocked(4, 0));
    assert!(map.is_blocked(0, 3));
    assert!(!map.is_blocked(1, 1));
}

#[test]
fn wall_is_blocked_floor_is_not() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    let _ = map.set_tile(2, 1, TileKind::Wall);
    assert!(map.is_blocked(2, 1));
    assert!(!map.is_blocked(1, 1));
}

#[test]
fn row_major_layout() {
    let mut map = TileMap::filled(3, 2, TileKind::Floor);
    let _ = map.set_tile(2, 1, TileKind::Wall);
    assert_eq!(map.tile(2, 1), Some(TileKind::Wall));
    assert_eq!(map.tile(1, 0), Some(TileKind::Floor));
}

#[test]
fn door_blocks_when_closed() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Door).unwrap();
    assert!(map.is_blocked(2, 1));
}

#[test]
fn door_allows_when_open() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Door).unwrap();
    map.set_state(2, 1, TileState::Door { open: true }).unwrap();
    assert!(!map.is_blocked(2, 1));
}

#[test]
fn airlock_blocks_when_sealed() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Airlock).unwrap();
    assert!(map.is_blocked(2, 1));
}

#[test]
fn airlock_allows_when_unsealed() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Airlock).unwrap();
    map.set_state(2, 1, TileState::Airlock { sealed: false })
        .unwrap();
    assert!(!map.is_blocked(2, 1));
}

#[test]
fn set_tile_to_the_same_kind_keeps_its_state() {
    // A switched-off machine, an open door and an unsealed airlock: none is
    // reset by setting the tile to its own kind again.
    for (kind, changed) in [
        (TileKind::Machine, TileState::Machine { on: false }),
        (TileKind::Door, TileState::Door { open: true }),
        (TileKind::Airlock, TileState::Airlock { sealed: false }),
    ] {
        let mut map = TileMap::filled(4, 3, TileKind::Floor);
        map.set_tile(2, 1, kind).unwrap();
        map.set_state(2, 1, changed).unwrap();
        map.set_tile(2, 1, kind).unwrap();
        assert_eq!(map.state(2, 1), Some(changed), "{kind:?}");
    }
}

#[test]
fn set_tile_to_another_kind_starts_its_state_afresh() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Door).unwrap();
    map.set_state(2, 1, TileState::Door { open: true }).unwrap();
    map.set_tile(2, 1, TileKind::Airlock).unwrap();
    assert_eq!(map.state(2, 1), Some(TileState::Airlock { sealed: true }));
    // A new machine has no state: it counts as on.
    map.set_tile(2, 1, TileKind::Machine).unwrap();
    assert_eq!(map.state(2, 1), None);
}

#[test]
fn set_tile_door_initializes_state() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Door).unwrap();
    assert_eq!(map.state(2, 1), Some(TileState::Door { open: false }));
}

#[test]
fn set_tile_airlock_initializes_state() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Airlock).unwrap();
    assert_eq!(map.state(2, 1), Some(TileState::Airlock { sealed: true }));
}

#[test]
fn tile_headings_are_sparse_and_default_to_south() {
    let mut map = TileMap::filled(4, 3, TileKind::Machine);
    assert_eq!(map.heading(1, 1), Heading::S);
    map.set_heading(1, 1, Heading::W).unwrap();
    assert_eq!(map.heading(1, 1), Heading::W);
    assert_eq!(map.headings().len(), 1);
    map.set_heading(1, 1, Heading::S).unwrap();
    assert!(map.headings().is_empty(), "south is stored as nothing");
    assert!(map.set_heading(9, 9, Heading::N).is_err());
}

#[test]
fn changing_a_tile_resets_its_heading() {
    let mut map = TileMap::filled(4, 3, TileKind::Machine);
    map.set_heading(2, 1, Heading::E).unwrap();
    map.set_tile(2, 1, TileKind::Machine).unwrap();
    assert_eq!(map.heading(2, 1), Heading::E, "same kind keeps it");
    map.set_tile(2, 1, TileKind::Floor).unwrap();
    assert_eq!(map.heading(2, 1), Heading::S);
    assert!(map.headings().is_empty());
}

#[test]
fn set_tile_other_clears_state() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Door).unwrap();
    map.set_state(2, 1, TileState::Door { open: true }).unwrap();
    map.set_tile(2, 1, TileKind::Floor).unwrap();
    assert_eq!(map.state(2, 1), None);
}

#[test]
fn facing_default_is_down() {
    let f = Heading::default();
    assert_eq!(f, Heading::S);
}

#[test]
fn facing_from_move_intent() {
    let intent = MoveIntent::right();
    let f = intent.heading();
    assert_eq!(f, Heading::E);
}

#[test]
fn tile_kind_discriminants_round_trip() {
    let kinds = [
        TileKind::Wall,
        TileKind::Floor,
        TileKind::Door,
        TileKind::Airlock,
        TileKind::Machine,
        TileKind::Storage,
        TileKind::Ground,
        TileKind::Space,
        TileKind::Subfloor,
        TileKind::Lamp,
        TileKind::Helm,
        TileKind::Open,
        TileKind::Stairs,
        TileKind::Ladder,
        TileKind::CableRiser,
        TileKind::Window,
        TileKind::Table,
        TileKind::Bunk,
        TileKind::Locker,
        TileKind::Hydroponics,
        TileKind::OperatingTable,
        TileKind::MedicalBed,
        TileKind::IvStand,
        TileKind::Sleeper,
        TileKind::BodyScanner,
        TileKind::Recharger,
        TileKind::BrokenWindow,
        TileKind::BrokenMachine,
    ];
    // 6 was Cable, now laid on the subfloor: never reused.
    let expected: Vec<u8> = (0..=28)
        .filter(|&d| d != 6)
        .chain([29, 30, 31, 32, 33, 34]) // Scrubber to RareOreVein
        .collect();
    for (i, kind) in kinds.iter().enumerate() {
        assert_eq!(tile_to_discriminant(*kind), expected[i]);
        assert_eq!(discriminant_to_tile(expected[i]).unwrap(), *kind);
    }
    assert!(discriminant_to_tile(6).is_err());
    assert!(discriminant_to_tile(64).is_err());
    assert!(discriminant_to_tile(255).is_err());
}

#[test]
fn tile_map_filled_defaults_to_ground_underlay_no_subfloor() {
    let map = TileMap::filled(4, 3, TileKind::Floor);
    assert_eq!(map.underlay(), Underlay::Ground);
    for y in 0..map.height() {
        for x in 0..map.width() {
            assert!(!map.has_subfloor(x, y));
        }
    }
    assert_eq!(map.generation(), 0);
}

#[test]
fn tile_map_new_defaults_to_ground_underlay_no_subfloor() {
    let map = TileMap::new(4, 3);
    assert_eq!(map.underlay(), Underlay::Ground);
    assert_eq!(map.tile(0, 0), Some(TileKind::Floor));
    for y in 0..map.height() {
        for x in 0..map.width() {
            assert!(!map.has_subfloor(x, y));
        }
    }
}

#[test]
fn set_subfloor_in_bounds_works_and_bumps_generation() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    let gen = map.generation();
    assert!(map.set_subfloor(2, 1, true).is_ok());
    assert!(map.has_subfloor(2, 1));
    assert!(!map.has_subfloor(2, 2));
    assert_eq!(map.generation(), gen + 1);
    let gen2 = map.generation();
    assert!(map.set_subfloor(2, 1, false).is_ok());
    assert!(!map.has_subfloor(2, 1));
    assert_eq!(map.generation(), gen2 + 1);
}

#[test]
fn set_subfloor_out_of_bounds_returns_err_and_no_change() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    let gen = map.generation();
    assert!(map.set_subfloor(4, 0, true).is_err());
    assert!(map.set_subfloor(0, 3, true).is_err());
    assert!(map.set_subfloor(9, 9, true).is_err());
    assert!(!map.has_subfloor(4, 0));
    assert_eq!(map.generation(), gen);
}

#[test]
fn has_subfloor_out_of_bounds_returns_false() {
    let map = TileMap::filled(4, 3, TileKind::Floor);
    assert!(!map.has_subfloor(4, 0));
    assert!(!map.has_subfloor(0, 3));
    assert!(!map.has_subfloor(9, 9));
}

#[test]
fn space_is_blocked_ground_and_subfloor_are_not() {
    let mut map = TileMap::new(4, 3);
    // Underlay defaults to Ground; an untouched tile is Floor here.
    assert!(!map.is_blocked(1, 1));
    let _ = map.set_tile(1, 1, TileKind::Space);
    assert!(map.is_blocked(1, 1));
    let _ = map.set_tile(1, 1, TileKind::Ground);
    assert!(!map.is_blocked(1, 1));
    let _ = map.set_subfloor(1, 1, true);
    let _ = map.set_tile(1, 1, TileKind::Subfloor);
    assert!(!map.is_blocked(1, 1));
}

#[test]
fn set_underlay_changes_underlay() {
    let mut map = TileMap::new(4, 3);
    assert_eq!(map.underlay(), Underlay::Ground);
    map.set_underlay(Underlay::Space);
    assert_eq!(map.underlay(), Underlay::Space);
    map.set_underlay(Underlay::Ground);
    assert_eq!(map.underlay(), Underlay::Ground);
}

#[test]
fn each_generation_moves_with_what_its_readers_ask_about() {
    let mut map = TileMap::new(10, 10);
    map.set_tile(2, 2, TileKind::Door).unwrap();
    map.set_tile(3, 3, TileKind::Machine).unwrap();
    let all = |m: &TileMap| {
        [
            m.generation(),
            m.doorless_generation(),
            m.built_generation(),
            m.air_generation(),
        ]
    };
    let mut before = all(&map);
    // Which of them moved.
    let mut moved = |m: &TileMap| {
        let last = std::mem::replace(&mut before, all(m));
        [0, 1, 2, 3].map(|i| all(m)[i] != last[i])
    };
    assert!(map.open_closed_door(2, 2));
    assert_eq!(moved(&map), [true, false, false, true], "a door");
    map.set_state(2, 2, TileState::Door { open: true }).unwrap();
    assert_eq!(moved(&map), [false; 4], "open already");
    map.set_state(3, 3, TileState::Machine { on: false })
        .unwrap();
    assert_eq!(moved(&map), [true, true, false, false], "a switch");
    map.set_laid(4, 4, SubfloorSet::EMPTY).unwrap();
    assert_eq!(moved(&map), [true, true, true, false], "a cable");
    map.set_tile(5, 5, TileKind::Wall).unwrap();
    assert_eq!(moved(&map), [true; 4], "a wall");
}
