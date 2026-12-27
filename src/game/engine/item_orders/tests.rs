use super::*;
use crate::game::equipment::Equipment;
use crate::game::grid::GridOwner;
use crate::game::read;
use crate::game::test_support::*;
use crate::game::world::PersistId;

const STEEL: u16 = 4;
const RATION: u16 = 2;

/// The test room with a crew member at (2, 2), nobody possessed.
fn room() -> (GameEngine, Entity) {
    let mut engine = engine_with_test_room();
    spawn_crew_at(&mut engine, 2, 2);
    let who = crew_entity_at(&mut engine, 2, 2).unwrap();
    engine.ecs.entity_mut(who).insert(Equipment::default());
    engine.release_player();
    engine.tick();
    (engine, who)
}

fn lay(engine: &mut GameEngine, x: u16, y: u16, kind: u16, count: u16) -> u64 {
    let item = engine.defs().new_item(kind, count);
    let item = engine.spawn_with_id((Position::primary(x, y), item));
    engine.persist_id(item).unwrap()
}

/// Tick until `who` has done all their orders, and what the last had them do.
fn finish(engine: &mut GameEngine, who: Entity) {
    for _ in 0..600 {
        if engine.ecs.get::<OrderQueue>(who).is_none() {
            engine.tick();
            engine.tick();
            return;
        }
        engine.tick();
    }
    panic!("still at it: {:?}", engine.ecs.get::<OrderQueue>(who));
}

/// How many of `kind` lie at `at`.
fn lying(engine: &GameEngine, at: Position, kind: u16) -> u16 {
    let items = read::with::<Item>(&engine.ecs);
    let here = items.filter(|(e, i)| e.get::<Position>() == Some(&at) && i.item_type_id == kind);
    here.map(|(_, i)| i.stack_count).sum()
}

#[test]
fn a_thing_is_carried_where_it_was_pointed() {
    let (mut engine, who) = room();
    let id = lay(&mut engine, 5, 2, STEEL, 7);
    let to = Position::primary(7, 6);
    let went = engine.order_items(&[who], &[id], ItemOrder::CarryTo(to), false);
    assert_eq!(went, Ok(vec![who]));
    finish(&mut engine, who);
    assert_eq!(lying(&engine, to, STEEL), 7);
}

#[test]
fn a_stack_that_joins_one_in_hand_is_still_brought() {
    let (mut engine, who) = room();
    let first = lay(&mut engine, 3, 2, STEEL, 5);
    let second = lay(&mut engine, 5, 2, STEEL, 7);
    let fetched = engine.order_items(&[who], &[first], ItemOrder::Fetch, false);
    assert_eq!(fetched, Ok(vec![who]));
    let to = Position::primary(7, 6);
    engine
        .order_items(&[who], &[second], ItemOrder::CarryTo(to), true)
        .unwrap();
    finish(&mut engine, who);
    assert_eq!(lying(&engine, to, STEEL), 7);
    assert_eq!(held(&engine, who, STEEL), 5, "their own they keep");
}

#[test]
fn several_things_go_one_after_the_other_with_nobody_picked() {
    let (mut engine, who) = room();
    let ids = [(4, 2), (4, 4), (6, 2)].map(|(x, y)| lay(&mut engine, x, y, 1, 1));
    let to = Position::primary(7, 6);
    let went = engine.order_items(&[], &ids, ItemOrder::CarryTo(to), false);
    let went = went.unwrap();
    assert_eq!(went.len(), 3);
    assert!(went.iter().any(|&w| w != who), "shared out");
    for who in went {
        finish(&mut engine, who);
    }
    assert_eq!(lying(&engine, to, 1), 3);
}

#[test]
fn clothes_are_put_on_in_place_of_what_was_worn() {
    let (mut engine, who) = room();
    let defs = engine.defs();
    let helmets = defs
        .items
        .iter()
        .filter(|d| d.slots.contains(&crate::game::equipment::EquipSlot::Head) && d.gun.is_none());
    let kinds: Vec<u16> = helmets.map(|d| d.id).take(2).collect();
    for (x, &kind) in [(4, &kinds[0]), (6, &kinds[1])] {
        let id = lay(&mut engine, x, 2, kind, 1);
        let went = engine.order_items(&[who], &[id], ItemOrder::Use, false);
        assert_eq!(went, Ok(vec![who]));
        finish(&mut engine, who);
        let head = engine.ecs.get::<Equipment>(who).unwrap();
        let head = head.get(crate::game::equipment::EquipSlot::Head);
        assert_eq!(engine.persist_id(head.expect("worn")), Some(id));
    }
}

#[test]
fn nobody_full_is_sent_to_eat() {
    let (mut engine, who) = room();
    let id = lay(&mut engine, 4, 2, RATION, 1);
    assert_eq!(engine.item_use(id), Some(ItemUse::Eat));
    let went = engine.order_items(&[who], &[id], ItemOrder::Use, false);
    assert!(went.is_err());
}

#[test]
fn crew_leave_a_marked_thing_until_it_is_picked_up() {
    let (mut engine, who) = room();
    let grid = engine.view_grid().id;
    engine.grids_mut().get_mut(grid).unwrap().owner = GridOwner::Player;
    let id = lay(&mut engine, 5, 2, STEEL, 7);
    let untidy = |e: &GameEngine| crate::game::jobs::tidy::untidy(&e.ecs, e.grids()).len();
    assert_eq!(untidy(&engine), 1);
    engine.leave_alone(id, true);
    assert!(engine.is_left_alone(id));
    assert_eq!(untidy(&engine), 0);
    // A direct order wins, and the mark goes with it.
    engine
        .order_items(&[who], &[id], ItemOrder::Fetch, false)
        .unwrap();
    finish(&mut engine, who);
    assert_eq!(held(&engine, who, STEEL), 7);
    assert!(!engine.is_left_alone(id));
}

#[test]
fn the_possessed_take_what_is_beside_them_whichever_way_they_look() {
    let (mut engine, who) = room();
    engine.set_player(who);
    let near = lay(&mut engine, 1, 2, STEEL, 3);
    let far = lay(&mut engine, 6, 6, STEEL, 3);
    engine.ecs.entity_mut(who).insert(Heading::E);
    assert!(engine.take_here(far, false).is_err());
    engine.take_here(near, false).unwrap();
    for _ in 0..4 {
        engine.tick();
    }
    assert!(engine.player_has(near));
    assert!(engine.ecs.get::<PersistId>(who).is_some());
}
