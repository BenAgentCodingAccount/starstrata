use super::*;
use crate::game::test_support::*;
use crate::game::world::{Piloting, TileState};
use crate::render::snapshot::build_snapshot;

/// A lit hall 30 wide and 11 high with a wall across it at x = 10, and the
/// viewer at (5, 5).
fn hall() -> GameEngine {
    let mut map = TileMap::filled(30, 11, TileKind::Floor);
    for y in 0..11 {
        map.set_tile(10, y, TileKind::Wall).unwrap();
    }
    let mut engine = GameEngine::new(map);
    let who = engine.spawn_with_id((Position::primary(5, 5), Heading::S));
    engine.set_player(who);
    engine
}

/// What is seen with every tile at light `level`.
fn look(engine: &GameEngine, level: u8) -> Option<SightField> {
    let mut snapshot = build_snapshot(engine);
    snapshot.light.fill(level);
    for other in &mut snapshot.grids.others {
        other.snapshot.light.fill(level);
    }
    look_around(engine, &snapshot)
}

fn set(engine: &mut GameEngine, x: u16, y: u16, kind: TileKind) {
    engine.tile_map_mut().set_tile(x, y, kind).unwrap();
}

#[test]
fn doors_hide_what_is_behind_them_until_they_open() {
    let mut engine = hall();
    set(&mut engine, 10, 5, TileKind::Door);
    let shut = look(&engine, 15).unwrap();
    assert!(shut.sees(10, 5) && shut.sees(9, 5) && !shut.sees(12, 5));
    let map = engine.tile_map_mut();
    assert!(map.open_closed_door(10, 5));
    let open = look(&engine, 15).unwrap();
    assert_eq!(open.hidden_at(12, 5), 0);
    assert!(!open.sees(12, 0), "only through the doorway");
}

#[test]
fn an_airlock_hides_while_sealed() {
    let mut engine = hall();
    set(&mut engine, 10, 5, TileKind::Airlock);
    assert_eq!(
        engine.tile_map().state(10, 5),
        Some(TileState::Airlock { sealed: true })
    );
    assert!(!look(&engine, 15).unwrap().sees(12, 5));
}

#[test]
fn glass_shortens_sight_and_darker_glass_more() {
    use crate::game::defs::MaterialId;
    let mut engine = hall();
    let furthest = |engine: &GameEngine| {
        let field = look(engine, 15).unwrap();
        (11..30).filter(|&x| field.sees(x, 5)).max().unwrap()
    };
    set(&mut engine, 10, 5, TileKind::Window);
    let plain = furthest(&engine);
    let map = engine.tile_map_mut();
    map.set_material(10, 5, Some(MaterialId(1))).unwrap();
    let strong = furthest(&engine);
    engine
        .tile_map_mut()
        .wreck_tile(10, 5, TileKind::BrokenWindow)
        .unwrap();
    let broken = furthest(&engine);
    assert!(
        strong < plain && plain <= broken,
        "{strong} {plain} {broken}"
    );
    assert_eq!(broken, 29, "nothing in the way");
}

#[test]
fn the_dark_is_seen_only_close_by() {
    let engine = hall();
    let dark = look(&engine, 0).unwrap();
    assert!(dark.sees(6, 5) && dark.sees(5, 7) && !dark.sees(9, 5));
    let dim = look(&engine, 1).unwrap();
    assert!(dim.sees(9, 5) && dim.hidden_at(9, 5) < dim.hidden_at(10, 5));
}

#[test]
fn a_docked_ship_is_seen_where_it_is() {
    // A ship of floor, two tiles past the hall's open east end.
    let mut engine = hall();
    for y in 0..11 {
        set(&mut engine, 10, y, TileKind::Floor);
    }
    let ship = add_second_grid(&mut engine);
    let grid = engine.grids_mut().get_mut(ship).unwrap();
    grid.transform = GridTransform {
        x: 32 * TILE,
        ..GridTransform::IDENTITY
    };
    grid.previous_transform = grid.transform;
    let map = &mut grid.level_mut(0).unwrap().tile_map;
    for y in 0..map.height() {
        map.set_tile(0, y, TileKind::Wall).unwrap();
        map.set_tile(1, y, TileKind::Floor).unwrap();
    }
    let field = look(&engine, 15).unwrap();
    assert!(field.sees(31, 5), "open space between them");
    assert!(field.sees(32, 5), "its hull");
    assert!(!field.sees(33, 5), "not through it");
}

#[test]
fn the_free_camera_the_helm_and_the_debug_light_show_everything() {
    let mut engine = hall();
    let mut snapshot = build_snapshot(&engine);
    assert!(look_around(&engine, &snapshot).is_some());
    snapshot.lighting_enabled = false;
    assert!(look_around(&engine, &snapshot).is_none());
    let who = engine.player().unwrap();
    let helm = Piloting::new(engine.view_grid().id, 0, (5, 4));
    engine.ecs.entity_mut(who).insert(helm);
    assert!(look(&engine, 15).is_none());
    engine.ecs.entity_mut(who).remove::<Piloting>();
    engine.release_player();
    assert!(look(&engine, 15).is_none());
}
