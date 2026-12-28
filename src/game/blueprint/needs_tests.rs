//! Tests of building with what was chosen: nothing else is brought, it is
//! set aside, and what is built is of it.

use super::*;
use crate::game::building::Picks;
use crate::game::construction::Structure;
use crate::game::equipment::stock;
use crate::game::fabricator::{Owned, Pick};
use crate::game::test_support::*;
use crate::game::world::PlayerCommand;
use crate::game::GameEngine;

const STEEL: u16 = 4;
const TITANIUM: u16 = 99;
const WALL: SiteAction = SiteAction::Build(Structure::Wall);

fn at(x: u16, y: u16) -> Position {
    Position::primary(x, y)
}

fn titanium() -> Pick {
    Pick::This(TITANIUM.into())
}

/// How many of `kind` lie about or are carried.
fn all_of(engine: &GameEngine, kind: u16) -> u32 {
    let its = read::with::<Item>(&engine.ecs).filter(|(_, i)| i.item_type_id == kind);
    its.map(|(_, i)| u32::from(i.stack_count)).sum()
}

fn plan(engine: &mut GameEngine, spot: Position, picks: &[Pick]) -> Entity {
    assert_eq!(engine.place_line(spot, spot, WALL, None, picks), 1);
    engine.plan_at(spot).expect("planned").0
}

/// The room with someone free to work.
fn crewed() -> GameEngine {
    let mut engine = engine_with_test_room();
    engine.release_player();
    spawn_crew_at(&mut engine, 5, 5);
    let who = crew_entity_at(&mut engine, 5, 5).unwrap();
    let hands = crate::game::equipment::Equipment::default();
    engine.ecs.entity_mut(who).insert(hands);
    engine
}

fn run_until(engine: &mut GameEngine, done: impl Fn(&GameEngine) -> bool) {
    for _ in 0..1500 {
        if done(engine) {
            return;
        }
        engine.tick();
    }
    panic!("not done in time");
}

#[test]
fn crew_build_of_what_was_chosen_and_it_comes_back() {
    let mut engine = crewed();
    let spot = at(3, 3);
    stock::put_down(&mut engine.ecs, at(4, 4), STEEL, 5);
    let steel = all_of(&engine, STEEL);
    plan(&mut engine, spot, &[titanium()]);
    for _ in 0..200 {
        engine.tick();
    }
    assert!(engine.plan_at(spot).is_some(), "steel won't do");
    assert_eq!(all_of(&engine, STEEL), steel);

    stock::put_down(&mut engine.ecs, at(6, 6), TITANIUM, 1);
    let is_wall = |e: &GameEngine| e.tile_map().tile(3, 3) == Some(TileKind::Wall);
    run_until(&mut engine, is_wall);
    let made = engine
        .tile_map()
        .made_top(3, 3)
        .cloned()
        .expect("of titanium");
    assert_eq!(made.ware(STEEL), TITANIUM.into());
    let plain = engine
        .defs()
        .tile(TileKind::Wall)
        .toughness
        .clone()
        .unwrap();
    let own = engine.defs().toughness_at(engine.tile_map(), 3, 3).unwrap();
    assert!(own.integrity > plain.integrity);

    // It is there still after a load, and comes back when it is taken down.
    let mut engine = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(engine.tile_map().made_top(3, 3), Some(&made));
    assert_eq!(engine.deconstruct_rect(spot, spot), 1);
    run_until(&mut engine, |e| !is_wall(e));
    assert_eq!(
        (all_of(&engine, TITANIUM), all_of(&engine, STEEL)),
        (1, steel)
    );
    assert_eq!(engine.tile_map().made_top(3, 3), None);
}

#[test]
fn what_is_chosen_is_set_aside() {
    let mut engine = engine_with_test_room();
    let steel = Pick::This(STEEL.into());
    let had = all_of(&engine, STEEL);
    let count = u16::try_from(had).unwrap() + 3;
    stock::put_down(&mut engine.ecs, at(6, 6), STEEL, 3);
    plan(&mut engine, at(3, 3), &[steel]);
    let owned = Owned::now(&engine.ecs, engine.grids());
    let free: u32 = owned.free_of(STEEL).map(|(_, n)| n).sum();
    assert_eq!(owned.of(STEEL) - free, 1);
    assert_eq!(
        set_aside(&engine.ecs, &Claims::of(&engine.ecs)).get(&STEEL.into()),
        Some(&1)
    );
    assert!(u32::from(count) > 1);
    // Not once it is to be of something else.
    assert!(engine.choose_materials(at(3, 3), &[titanium()], &[]));
    assert_eq!(
        set_aside(&engine.ecs, &Claims::of(&engine.ecs)).get(&STEEL.into()),
        None
    );
}

#[test]
fn choosing_again_frees_what_was_brought() {
    let mut engine = engine_with_test_room();
    let spot = at(3, 3);
    let bp = plan(&mut engine, spot, &[Pick::This(STEEL.into())]);
    let id = engine.ecs.get::<PersistId>(bp).unwrap().0;
    let item = engine.defs().new_item(STEEL, 1);
    let item = engine.spawn_with_id((spot, item));
    assert!(crate::game::reservations::reserve(
        &mut engine.ecs,
        item,
        id,
        None
    ));
    assert!(missing(&engine.ecs, bp).is_empty());
    assert!(engine.choose_materials(spot, &[titanium()], &[]));
    assert!(engine.ecs.get::<ReservedFor>(item).is_none());
    assert_eq!(missing_materials(&engine.ecs, bp), [(TITANIUM, 1)]);
    assert!(!engine.choose_materials(spot, &[], &[]), "one for each");
}

#[test]
fn the_possessed_build_of_what_they_chose_or_plan_it() {
    let mut engine = engine_with_test_room();
    let who = engine.player().unwrap();
    let picks: Picks = [titanium()].into_iter().collect();
    let place = PlayerCommand::PlaceMade {
        action: WALL,
        facing: None,
        picks,
    };
    let here = engine.player_position().unwrap();
    let ahead = engine.faced_plan(WALL, None).unwrap().at;
    engine.enqueue(place);
    engine.tick();
    let (bp, _) = engine.plan_at(ahead).expect("planned: they have none");
    assert_eq!(missing_materials(&engine.ecs, bp), [(TITANIUM, 1)]);

    stock::give(&mut engine.ecs, who, here, TITANIUM, 1);
    engine.enqueue(place);
    engine.tick();
    assert!(engine.plan_at(ahead).is_none(), "a site by now");
    let site = read::with::<ConstructionSite>(&engine.ecs)
        .next()
        .unwrap()
        .0;
    let made = site.get::<MadeOf>().expect("of titanium");
    assert_eq!(made.ware(STEEL), TITANIUM.into());
    assert_eq!(all_of(&engine, TITANIUM), 0);
}
