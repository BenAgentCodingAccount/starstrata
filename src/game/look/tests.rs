//! Tests of `look_at`: what the player sees of a tile.

use super::*;

#[test]
fn look_at_a_door_names_its_state() {
    let engine = GameEngine::new_demo_scene();
    let look = engine.look_at(94, 92).expect("on the map");
    assert_eq!(look.tile, TileKind::Door);
    assert_eq!(look.tile_use, Use::Toggle);
    assert_eq!(look.tile_label(), "Door (closed)");
}

#[test]
fn look_at_lists_items_and_the_reactor() {
    let mut engine = GameEngine::new_demo_scene();
    let look = engine.look_at(77, 100).expect("on the map");
    assert_eq!(look.items.len(), 1);
    assert_eq!(look.items[0].name, "Wrench");
    assert_eq!(look.items[0].default_use, Use::PickUp);

    let reactor = engine.grids().primary().id;
    let pos = {
        let mut q = engine
            .ecs
            .query::<(&Position, &crate::game::world::Decoration)>();
        q.iter(&engine.ecs)
            .find(|(p, _)| p.grid == reactor)
            .map(|(p, _)| *p)
            .expect("the station has a reactor")
    };
    let look = engine.look_at(pos.x, pos.y).expect("on the map");
    let deco = look.decoration.expect("reactor seen");
    assert_eq!(deco.name, "Reactor");
    assert!(deco.power_output > 0);
    assert!(look.network.is_some(), "the reactor feeds a network");
}

#[test]
fn look_at_a_machine_reports_power() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let look = engine.look_at(76, 95).expect("on the map");
    assert_eq!(look.tile, TileKind::Machine);
    assert!(look.power_draw > 0);
    assert_eq!(look.tile_label(), "Machine (on)");
    assert!(look.network.is_some());
}

#[test]
fn looking_into_the_hole_names_what_is_below() {
    let mut engine = GameEngine::new_demo_scene();
    let (hx, hy) = crate::game::demo_levels::UPPER_DECK_HOLE.min;
    let player = engine.player().unwrap();
    *engine.ecs.get_mut::<Position>(player).unwrap() =
        Position::new(GridId::PRIMARY, hx - 1, hy, 1);
    let look = engine.look_at(hx, hy).expect("on the map");
    assert_eq!(look.tile, TileKind::Open);
    let below = look.below.expect("the hole shows level 0");
    assert_eq!((below.z, below.x, below.y), (0, hx, hy));
    assert_ne!(below.tile, TileKind::Open);
    assert!(below.below.is_none(), "level 0's floor stops the view");
    let floor = engine.look_at(hx - 1, hy).expect("on the map");
    assert!(floor.below.is_none(), "a floor hides the level below");
}

#[test]
fn looking_through_space_at_a_room_names_only_its_roof() {
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    let (dx, dy) = crate::game::demo_levels::UPPER_DECK.min;
    *engine.ecs.get_mut::<Position>(player).unwrap() =
        Position::new(GridId::PRIMARY, dx + 2, dy + 2, 1);
    // Engineering's machine, under Space on level +1.
    let look = engine.look_at(76, 95).expect("on the map");
    assert_eq!(look.tile, TileKind::Space);
    let below = look.below.expect("Space shows level 0");
    assert!(below.roof, "engineering is walled in");
    assert_eq!(below.tile, TileKind::Machine);
    assert!(below.crew.is_empty() && below.items.is_empty());
    assert!(below.below.is_none(), "the roof stops the view");
    let space = engine.look_at(2, 2).expect("on the map");
    assert!(space.below.is_none(), "space over space is just space");
}

#[test]
fn looking_down_a_hole_names_the_crew_on_the_level_below() {
    use crate::game::test_room::Crew;
    let mut engine = GameEngine::new_demo_scene();
    let (lx, ly) = crate::game::demo_levels::LOWER_DECK.min;
    let (x, y) = (lx + 3, ly + 3);
    engine
        .grids_mut()
        .primary_mut()
        .level_mut(0)
        .unwrap()
        .tile_map
        .set_tile(x, y, TileKind::Open)
        .unwrap();
    let player = engine.player().unwrap();
    *engine.ecs.get_mut::<Position>(player).unwrap() = Position::new(GridId::PRIMARY, x - 1, y, 0);
    let spawn = |engine: &mut GameEngine, z| {
        crate::game::spawn_with_id(
            &mut engine.ecs,
            (Position::new(GridId::PRIMARY, x, y, z), Crew),
        )
    };
    let lower = spawn(&mut engine, -1);
    let upper = spawn(&mut engine, 0);
    let id = |e| engine.ecs.get::<PersistId>(e).unwrap().0;
    let (lower, upper) = (id(lower), id(upper));

    let look = engine.look_at(x, y).expect("on the map");
    assert_eq!(look.tile, TileKind::Open);
    let ids = |l: &TileLook| l.crew.iter().map(|c| c.id).collect::<Vec<_>>();
    assert_eq!(ids(&look), vec![upper], "level 0 shows its own crew");
    let below = look.below.expect("the hole shows level -1");
    assert_eq!(below.z, -1);
    assert_eq!(ids(&below), vec![lower], "level -1 shows only its crew");
}

#[test]
fn a_hole_onto_space_is_named_space_and_shows_nothing_below() {
    let mut engine = GameEngine::new_demo_scene();
    let (x, y) = (10, 10); // Space on level -1, outside the lower deck.
    let player = engine.player().unwrap();
    *engine.ecs.get_mut::<Position>(player).unwrap() = Position::new(GridId::PRIMARY, x, y, 0);
    engine
        .grids_mut()
        .primary_mut()
        .level_mut(0)
        .unwrap()
        .tile_map
        .set_tile(x, y, TileKind::Open)
        .unwrap();
    let look = engine.look_at(x, y).expect("on the map");
    assert_eq!(look.tile, TileKind::Space);
    assert_eq!(look.tile_name, "Space");
    assert!(look.below.is_none(), "nothing but space below");
}

#[test]
fn look_off_the_map_is_none() {
    let engine = GameEngine::new_demo_scene();
    assert!(engine.look_at(u16::MAX, u16::MAX).is_none());
}

#[test]
fn looking_changes_nothing() {
    let engine = GameEngine::new_demo_scene();
    let before = engine.canonical_hash();
    let _ = engine.look_at(77, 100);
    assert_eq!(engine.canonical_hash(), before);
}
