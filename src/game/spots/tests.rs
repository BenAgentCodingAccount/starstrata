use super::*;
use crate::game::equipment::Equipment;
use crate::game::GameEngine;

const WRENCH: u16 = 1;

fn lay(engine: &mut GameEngine, at: Position) -> Entity {
    engine.spawn_with_id((at, Item::new(WRENCH, 1, 1)))
}

fn spot(engine: &GameEngine, item: Entity) -> Option<Spot> {
    engine.ecs.get::<Spot>(item).copied()
}

/// The player of the test room holding a wrench: them, it and its id.
fn holding() -> (GameEngine, Entity, Entity, u64) {
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().unwrap();
    engine.ecs.entity_mut(player).insert(Equipment::default());
    let at = *engine.ecs.get::<Position>(player).unwrap();
    let item = lay(&mut engine, at);
    rules::pick_up(&mut engine.ecs, player, item, 1).unwrap();
    let id = engine.ecs.get::<PersistId>(item).unwrap().0;
    (engine, player, item, id)
}

#[test]
fn things_on_one_tile_lie_side_by_side() {
    let mut engine = GameEngine::new_with_test_room();
    let at = Position::primary(3, 3);
    let items: Vec<Entity> = (0..12).map(|_| lay(&mut engine, at)).collect();
    let alone = lay(&mut engine, Position::primary(4, 3));
    engine.tick();
    assert_eq!(spot(&engine, alone), Some(Spot::default()), "in the middle");
    let spots: Vec<Spot> = items.iter().map(|&i| spot(&engine, i).unwrap()).collect();
    for (i, a) in spots[..9].iter().enumerate() {
        assert!(spots[..i].iter().all(|b| !a.is_on(*b)), "{a:?} is free");
    }
    // What is left stays where it was, and the next takes the gap.
    engine.ecs.despawn(items[0]);
    let next = lay(&mut engine, at);
    engine.tick();
    assert_eq!(spot(&engine, items[1]), Some(spots[1]));
    let on_first = spots[9..].iter().any(|s| s.is_on(spots[0]));
    assert!(on_first || spot(&engine, next) == Some(spots[0]));
}

#[test]
fn something_held_is_put_where_it_was_pointed_at() {
    let (mut engine, _, item, id) = holding();
    engine.tick();
    assert_eq!(spot(&engine, item), None, "carried things have none");
    let here = engine.player_position().unwrap();
    let chosen = Spot::at(0.2, 0.9);
    assert_eq!(chosen, Spot { x: -19, y: 20 });
    engine.enqueue(PlayerCommand::Face { dx: 1, dy: 0 });
    engine.enqueue(PlayerCommand::Place {
        item: id,
        count: u16::MAX,
        dx: 1,
        dy: 0,
        spot: chosen,
    });
    engine.tick();
    let at = here.with_xy(here.x + 1, here.y);
    assert_eq!(engine.ecs.get::<Position>(item), Some(&at));
    assert_eq!(spot(&engine, item), Some(chosen));
}

#[test]
fn nothing_goes_into_a_wall_or_behind_you() {
    let (mut engine, player, item, id) = holding();
    engine
        .tile_map_mut()
        .set_tile(6, 5, TileKind::Wall)
        .unwrap();
    engine.ecs.entity_mut(player).insert(Heading::E);
    for dx in [1, -1] {
        engine.enqueue(PlayerCommand::Place {
            item: id,
            count: u16::MAX,
            dx,
            dy: 0,
            spot: Spot::default(),
        });
        engine.tick();
        assert_eq!(engine.ecs.get::<Position>(item), None, "still held");
    }
}

#[test]
fn a_table_takes_things() {
    let mut engine = GameEngine::new_with_test_room();
    engine
        .tile_map_mut()
        .set_tile(6, 5, TileKind::Table)
        .unwrap();
    assert!(engine.can_carry_to(Position::primary(6, 5)));
}
