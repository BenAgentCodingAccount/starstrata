use super::*;
use crate::game::grid::{GridTransform, Grids};
use crate::game::level::{Level, Levels};
use crate::game::world::Underlay;

fn defs() -> &'static Defs {
    Defs::builtin()
}

fn parts() -> Vec<RoomPart> {
    TileKind::ALL.iter().map(|k| defs().tile(*k).room).collect()
}

/// Draws `r` (inclusive corners) as a room: Wall on its outline, Floor in.
fn room(map: &mut TileMap, min: (u16, u16), max: (u16, u16)) {
    for y in min.1..=max.1 {
        for x in min.0..=max.0 {
            let edge = x == min.0 || x == max.0 || y == min.1 || y == max.1;
            let kind = if edge {
                TileKind::Wall
            } else {
                TileKind::Floor
            };
            map.set_tile(x, y, kind).unwrap();
        }
    }
}

/// A 12×12 grid, levels 0 and 1, both Space. Level 0 has a room with walls
/// from (2, 2) to (6, 6) and a floor at (9, 9) out in the open.
fn station() -> Grids {
    let mut lower = TileMap::filled(12, 12, TileKind::Space);
    room(&mut lower, (2, 2), (6, 6));
    lower.set_tile(9, 9, TileKind::Floor).unwrap();
    let mut upper = TileMap::filled(12, 12, TileKind::Space);
    upper.set_underlay(Underlay::Open);
    let levels =
        Levels::from_levels(0, vec![Level::new(lower), Level::new(upper)]).expect("same size");
    let mut grids = Grids::new();
    grids.spawn_grid(levels, GridTransform::default(), true);
    grids
}

fn set(grids: &mut Grids, x: u16, y: u16, z: i16, kind: TileKind) {
    let level = grids.primary_mut().level_mut(z).unwrap();
    level.tile_map.set_tile(x, y, kind).unwrap();
}

fn end(depth: u8, roof: bool) -> SightEnd {
    SightEnd { depth, roof }
}

#[test]
fn walls_shut_a_room_in_and_the_outside_reaches_the_rest() {
    let grids = station();
    let map = &grids.primary().level(0).unwrap().tile_map;
    let inside = inside_rooms(map, &parts());
    let at = |x: usize, y: usize| inside[y * 12 + x];
    assert!(at(4, 4) && at(3, 5), "the floor inside the walls");
    assert!(!at(2, 4), "a wall is a bound, not inside");
    assert!(!at(9, 9), "a floor out in space");
    assert!(!at(0, 0), "space");
}

#[test]
fn an_open_door_still_shuts_a_room_but_a_gap_does_not() {
    let mut grids = station();
    set(&mut grids, 4, 2, 0, TileKind::Door);
    let map = &grids.primary().level(0).unwrap().tile_map;
    assert!(inside_rooms(map, &parts())[4 * 12 + 4], "doors bound rooms");
    set(&mut grids, 4, 2, 0, TileKind::Floor);
    let map = &grids.primary().level(0).unwrap().tile_map;
    assert!(!inside_rooms(map, &parts())[4 * 12 + 4], "a gap opens it");
}

#[test]
fn a_floor_on_the_map_edge_is_open_to_beyond() {
    let mut map = TileMap::filled(5, 5, TileKind::Floor);
    room(&mut map, (1, 1), (3, 3));
    let inside = inside_rooms(&map, &parts());
    assert!(inside[2 * 5 + 2], "walled in");
    assert!(!inside[0], "the edge is outside");
}

#[test]
fn through_space_a_room_shows_its_roof_and_open_ground_shows_itself() {
    let grids = station();
    let mut view = SightDown::new(grids.primary(), defs());
    assert_eq!(view.from(4, 4, 1, SEE_BELOW_LEVELS), end(1, true));
    assert_eq!(view.from(9, 9, 1, SEE_BELOW_LEVELS), end(1, false));
    assert_eq!(view.from(2, 4, 1, SEE_BELOW_LEVELS), end(1, false), "wall");
}

#[test]
fn through_a_hole_a_room_shows_what_is_in_it() {
    let mut grids = station();
    set(&mut grids, 4, 4, 1, TileKind::Open);
    let mut view = SightDown::new(grids.primary(), defs());
    assert_eq!(view.from(4, 4, 1, SEE_BELOW_LEVELS), end(1, false));
}

#[test]
fn space_over_space_is_just_space() {
    let grids = station();
    let mut view = SightDown::new(grids.primary(), defs());
    assert_eq!(view.from(0, 0, 1, SEE_BELOW_LEVELS), end(0, false));
}

#[test]
fn a_floor_stops_the_view_and_the_lowest_level_sees_nothing() {
    let mut grids = station();
    set(&mut grids, 9, 9, 1, TileKind::Floor);
    let mut view = SightDown::new(grids.primary(), defs());
    assert_eq!(view.from(9, 9, 1, SEE_BELOW_LEVELS), end(0, false));
    assert_eq!(view.from(4, 4, 0, SEE_BELOW_LEVELS), end(0, false));
    assert_eq!(view.from(9, 9, 0, 0), end(0, false), "no limit left");
}
