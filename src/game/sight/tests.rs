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
    assert_eq!(
        view.from(2, 4, 1, SEE_BELOW_LEVELS),
        end(1, true),
        "its wall"
    );
    assert_eq!(view.from(2, 2, 1, SEE_BELOW_LEVELS), end(1, true), "corner");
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

#[test]
fn a_room_and_the_bounds_beside_it_are_roofed_but_a_lone_wall_is_not() {
    let mut grids = station();
    set(&mut grids, 9, 2, 0, TileKind::Wall);
    let map = &grids.primary().level(0).unwrap().tile_map;
    let roofed = roofed_tiles(map, &parts());
    let at = |x: usize, y: usize| roofed[y * 12 + x];
    assert!(at(4, 4), "inside");
    assert!(at(2, 4) && at(2, 2) && at(6, 6), "walls and corners");
    assert!(!at(9, 2), "a wall alone in space");
    assert!(!at(9, 9) && !at(0, 0), "outside");
}

#[test]
fn light_crosses_space_except_over_a_roof() {
    use crate::game::vertical::{openings, Through};
    let grids = station();
    let light = openings(grids.primary(), defs(), 0, Through::Light);
    assert!(light.contains(&(9, 9)), "over open ground");
    assert!(light.contains(&(0, 0)), "over space");
    assert!(!light.contains(&(4, 4)), "over a room");
    assert!(!light.contains(&(2, 4)), "over its wall");
    assert!(
        openings(grids.primary(), defs(), 0, Through::Air).is_empty(),
        "air never crosses space"
    );
}

#[test]
fn a_lit_room_under_a_roof_stays_dark_above_but_open_ground_lights_up() {
    use crate::game::grid::GridId;
    use crate::game::lighting::{compute_levels_light, LevelLight};
    use crate::game::power::PowerStatus;
    use crate::game::vertical::{openings, Through};
    use crate::game::world::Position;
    let grids = station();
    let grid = grids.primary();
    let none = PowerStatus::new();
    // A reactor (light 10) in the room and one on the open floor.
    let reactor = 1;
    let below = [
        (Position::new(GridId::PRIMARY, 4, 4, 0), reactor),
        (Position::new(GridId::PRIMARY, 9, 9, 0), reactor),
    ];
    let up = openings(grid, defs(), 0, Through::Light);
    let level = |z: i16| &grid.level(z).unwrap().tile_map;
    let maps = compute_levels_light(&[
        LevelLight {
            defs: defs(),
            tile_map: level(0),
            power: &none,
            decorations: &below,
            player: None,
            lamps: &[],
            up: &up,
            glows: &[],
        },
        LevelLight {
            defs: defs(),
            tile_map: level(1),
            power: &none,
            decorations: &[],
            player: None,
            lamps: &[],
            up: &[],
            glows: &[],
        },
    ]);
    let upper = &maps[1];
    assert_eq!(
        upper.light(9, 9).level,
        9,
        "straight up from the open floor"
    );
    assert_eq!(
        upper.light(4, 4).level,
        0,
        "the roof keeps the room's light in"
    );
    assert!(maps[0].light(4, 4).level > 0, "the room itself is lit");
}

#[test]
fn from_above_the_grid_its_top_is_seen_as_through_space() {
    // Another grid seen from two levels above its highest (level 1).
    let grids = station();
    let mut view = SightDown::new(grids.primary(), defs());
    assert_eq!(view.from(4, 4, 3, 3), end(3, true), "the room's roof");
    assert_eq!(
        view.from(9, 9, 3, 3),
        end(3, false),
        "the floor out in the open"
    );
    assert_eq!(view.from(0, 0, 3, 3), end(0, false), "space is just space");
    // Too far above: nothing of the grid is reached.
    assert_eq!(view.from(4, 4, 5, 3), end(0, false));
    let (depths, roofs) = view.all(3, 3);
    assert_eq!(depths.len(), 144);
    assert!(roofs[4 * 12 + 4]);
}

#[test]
fn a_hole_onto_space_shows_as_space_and_the_view_stops_on_it() {
    let mut grids = station();
    set(&mut grids, 10, 10, 1, TileKind::Open); // over Space on level 0
    set(&mut grids, 9, 9, 1, TileKind::Open); // over the floor out in the open
    let grid = grids.primary();
    assert_eq!(shown_kind(grid, 10, 10, 1), Some(TileKind::Space));
    assert_eq!(shown_kind(grid, 9, 9, 1), Some(TileKind::Open));
    assert_eq!(shown_kind(grid, 10, 10, 0), Some(TileKind::Space));
    let mut sight = SightDown::new(grid, defs());
    assert_eq!(
        sight.from(10, 10, 1, 3),
        end(0, false),
        "space, drawn as itself"
    );
    assert_eq!(
        sight.from(9, 9, 1, 3),
        end(1, false),
        "the floor below shows"
    );
}

#[test]
fn shown_as_changes_only_open_over_space() {
    for kind in TileKind::ALL {
        for below in [None, Some(TileKind::Floor), Some(TileKind::Space)] {
            let want = if kind == TileKind::Open && below == Some(TileKind::Space) {
                TileKind::Space
            } else {
                kind
            };
            assert_eq!(shown_as(kind, below), want, "{kind:?} over {below:?}");
        }
    }
}
