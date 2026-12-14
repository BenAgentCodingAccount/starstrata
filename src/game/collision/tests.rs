use super::geometry::{square_overlap, Turn};
use super::*;
use crate::game::grid::Grid;
use crate::game::trig::QUARTER_TURN;
use crate::game::world::TileKind;

const U: i64 = TRANSFORM_UNITS_PER_TILE;

#[test]
fn squares_side_by_side_only_touch() {
    let turn = Turn::new(0);
    assert_eq!(square_overlap(&turn, U, 0), 0, "edge to edge");
    assert_eq!(square_overlap(&turn, U, U), 0, "corner to corner");
    assert_eq!(square_overlap(&turn, U - U / 4, 0), U / 4);
    assert_eq!(square_overlap(&turn, 0, 0), U, "on top");
}

#[test]
fn a_turned_square_reaches_further() {
    // At 45 degrees a tile's corner sticks out sqrt(2)/2 of a tile.
    let turn = Turn::new(QUARTER_TURN / 2);
    assert!(square_overlap(&turn, U, 0) > 0, "its corner pokes in");
    assert_eq!(square_overlap(&turn, U + U / 4, 0), 0, "past its corner");
    // A quarter turn is square again.
    let quarter = Turn::new(QUARTER_TURN);
    assert_eq!(square_overlap(&quarter, U, 0), 0);
    assert_eq!(square_overlap(&quarter, U / 2, 0), U / 2);
}

/// A station of one wall tile at (0, 0) and a ship of one wall tile at
/// `ship`, both one level at world level 0.
fn two_grids(ship: GridTransform) -> Grids {
    let mut grids = Grids::new();
    for (id, transform, anchored) in [
        (GridId(0), GridTransform::IDENTITY, true),
        (GridId(1), ship, false),
    ] {
        let map = TileMap::filled(1, 1, TileKind::Wall);
        grids
            .insert(Grid::new(id, map, transform, anchored))
            .unwrap();
    }
    grids
}

fn collides() -> Collides {
    collides_by_kind(Defs::builtin())
}

#[test]
fn space_and_open_do_not_collide() {
    let c = collides();
    assert!(!c[TileKind::Space as usize]);
    assert!(!c[TileKind::Open as usize]);
    assert!(c[TileKind::Wall as usize] && c[TileKind::Floor as usize]);
}

#[test]
fn a_ship_stops_at_contact() {
    let mut grids = two_grids(GridTransform::at_tile(3, 0, 0));
    grids.get_mut(GridId(1)).unwrap().velocity.x = -3 * U;
    let (impacts, stopped) = motion::fly(&mut grids, &collides());
    let ship = grids.get(GridId(1)).unwrap();
    assert!(ship.transform.x >= U, "never inside: {}", ship.transform.x);
    assert!(
        ship.transform.x < U + U / 100,
        "within a hundredth of a tile"
    );
    assert_eq!(ship.velocity.x, ship.transform.x - 3 * U);
    assert_eq!(stopped.len(), 1);
    let tiles: Vec<GridId> = impacts.iter().map(|i| i.at.grid).collect();
    assert_eq!(tiles, [GridId(1), GridId(0)], "one impact per tile");
    assert_eq!(impacts[0].strength, 3 * U as u32);
}

#[test]
fn a_clear_move_goes_all_the_way() {
    let mut grids = two_grids(GridTransform::at_tile(3, 0, 0));
    grids.get_mut(GridId(1)).unwrap().velocity.y = U;
    let (impacts, stopped) = motion::fly(&mut grids, &collides());
    assert!(impacts.is_empty() && stopped.is_empty());
    assert_eq!(grids.get(GridId(1)).unwrap().transform.y, U);
}

#[test]
fn a_fast_ship_does_not_tunnel_through() {
    // Eight tiles in one tick, past a one-tile wall: sub-steps catch it.
    let mut grids = two_grids(GridTransform::at_tile(4, 0, 0));
    grids.get_mut(GridId(1)).unwrap().velocity.x = -8 * U;
    let (_, stopped) = motion::fly(&mut grids, &collides());
    assert_eq!(stopped.len(), 1);
    assert!(grids.get(GridId(1)).unwrap().transform.x >= U);
}

#[test]
fn grids_on_other_world_levels_pass() {
    let mut grids = two_grids(GridTransform::at_tile(3, 0, 0));
    let ship = grids.get_mut(GridId(1)).unwrap();
    ship.transform.level = 1;
    ship.velocity.x = -3 * U;
    let (_, stopped) = motion::fly(&mut grids, &collides());
    assert!(stopped.is_empty());
    assert_eq!(grids.get(GridId(1)).unwrap().transform.x, 0);
}

#[test]
fn an_overlapping_ship_can_back_out_but_not_in() {
    let mut grids = two_grids(GridTransform {
        x: U / 2,
        ..GridTransform::IDENTITY
    });
    grids.get_mut(GridId(1)).unwrap().velocity.x = -U / 4;
    let (_, stopped) = motion::fly(&mut grids, &collides());
    assert_eq!(stopped.len(), 1, "deeper is refused");
    assert_eq!(grids.get(GridId(1)).unwrap().transform.x, U / 2);
    grids.get_mut(GridId(1)).unwrap().velocity.x = U;
    let (_, stopped) = motion::fly(&mut grids, &collides());
    assert!(stopped.is_empty(), "out is fine");
    assert_eq!(grids.get(GridId(1)).unwrap().transform.x, U / 2 + U);
}

#[test]
fn a_turn_into_a_wall_is_stopped() {
    // A 1x3 ship standing beside the wall, turning about its corner.
    let mut grids = two_grids(GridTransform::at_tile(1, -1, 0));
    let ship = TileMap::filled(1, 3, TileKind::Wall);
    grids.get_mut(GridId(1)).unwrap().levels = ship.into();
    grids.get_mut(GridId(1)).unwrap().velocity.angle = (QUARTER_TURN / 4) as i16;
    let (_, stopped) = motion::fly(&mut grids, &collides());
    assert_eq!(stopped.len(), 1);
    assert_eq!(
        grids.get(GridId(1)).unwrap().transform.angle,
        0,
        "it could not turn at all"
    );
}

#[test]
fn trees_resolve_in_id_order_against_moved_grids() {
    // Two ships racing for the same spot beside the station: the lower id
    // gets there first, and the other stops against it.
    let mut grids = two_grids(GridTransform::at_tile(3, 0, 0));
    let map = TileMap::filled(1, 1, TileKind::Wall);
    grids
        .insert(Grid::new(
            GridId(2),
            map,
            GridTransform::at_tile(1, 3, 0),
            false,
        ))
        .unwrap();
    grids.get_mut(GridId(1)).unwrap().velocity.x = -2 * U;
    grids.get_mut(GridId(2)).unwrap().velocity.y = -3 * U;
    let (_, stopped) = motion::fly(&mut grids, &collides());
    assert_eq!(grids.get(GridId(1)).unwrap().transform.x, U);
    assert_eq!(stopped.len(), 1);
    assert_eq!(stopped[0].root, GridId(2));
    assert!(grids.get(GridId(2)).unwrap().transform.y >= U);
}
