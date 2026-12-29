use super::*;
use crate::game::blueprint::{place_blueprint, Blueprint};
use crate::game::construction::{SiteAction, Structure};
use crate::game::demo_scene::STATION_MIN_X;
use crate::game::medical::GasTank;
use crate::game::spacewalk::is_suited;
use crate::game::view::AlertKind;
use crate::game::world::{TileKind, TileState};
use crate::game::GameEngine;

/// The station's own airlock, at the corridor's west end.
const LOCK: (u16, u16) = (STATION_MIN_X, 90);
/// Out in space, two along the hull from it.
const PLACE: (u16, u16) = (STATION_MIN_X - 1, 92);

fn plan(engine: &mut GameEngine, (x, y): (u16, u16), action: SiteAction) {
    let grids = std::mem::take(engine.grids_mut());
    let at = Position::primary(x, y);
    let planned = place_blueprint(&mut engine.ecs, &grids, at, action, true);
    *engine.grids_mut() = grids;
    planned.unwrap();
}

fn floor() -> SiteAction {
    SiteAction::Build(Structure::Subfloor)
}

fn tile(engine: &GameEngine, (x, y): (u16, u16)) -> TileKind {
    engine.tile_map().tile(x, y).unwrap()
}

fn out(engine: &GameEngine) -> Vec<Entity> {
    read::with::<Outing>(&engine.ecs)
        .map(|(e, _)| e.id())
        .collect()
}

fn until(engine: &mut GameEngine, ticks: u32, done: impl Fn(&GameEngine) -> bool) -> bool {
    (0..ticks).any(|_| {
        engine.tick();
        done(engine)
    })
}

#[test]
fn crew_suit_up_build_on_the_hull_and_put_the_suit_away() {
    let mut engine = GameEngine::new_demo_scene();
    assert_eq!(tile(&engine, PLACE), TileKind::Space);
    plan(&mut engine, PLACE, floor());
    let air = engine.base_level().atmos.mix(LOCK.0 + 8, LOCK.1);
    assert!(until(&mut engine, 100, |e| out(e).len() == 1));
    let who = out(&engine)[0];
    let mut sealed = true;
    let mut suited = false;
    let mut hurt = false;
    // Doors opening on the way, and a plate in space, are no rooms that lost
    // their air.
    let built = until(&mut engine, 6000, |e| {
        assert_eq!(e.alerts(), []);
        tile(e, PLACE) == TileKind::Subfloor
    });
    assert!(built, "{:?}", engine.ecs.get::<Outing>(who));
    suited |= is_suited(&engine.ecs, who);
    let lit = engine.base_level().light.light(PLACE.0, PLACE.1);
    assert!(!lit.is_dark(), "by the lamp on the helmet");
    let gone = |e: &GameEngine| out(e).is_empty();
    for _ in 0..3000 {
        engine.tick();
        let lock = engine.tile_map().state(LOCK.0, LOCK.1);
        sealed &= lock == Some(TileState::Airlock { sealed: true });
        let body = engine.ecs.get::<crate::game::medical::Body>(who).unwrap();
        hurt |= body.oxy > 0;
        if gone(&engine) {
            break;
        }
    }
    assert!(
        gone(&engine),
        "back in: {:?}",
        engine.ecs.get::<Outing>(who)
    );
    assert!(sealed && suited && !hurt, "{sealed} {suited} {hurt}");
    assert!(!is_suited(&engine.ecs, who), "the suit is off");
    // Every piece of gear is put by, none left lying about.
    let gear = engine.defs().spacewalk;
    let loose = read::with_both::<Item, Position>(&engine.ecs)
        .filter(|(_, i, _)| [gear.suit, gear.helmet, gear.tank].contains(&i.item_type_id))
        .count();
    assert_eq!(loose, 0);
    assert_eq!(engine.alerts(), []);
    let after = engine.base_level().atmos.mix(LOCK.0 + 8, LOCK.1);
    assert!(after.pressure_pa() > air.pressure_pa() * 95 / 100);
}

#[test]
fn whoever_goes_out_shuts_their_visor_first() {
    use crate::game::medical::gear::VisorOpen;
    use crate::game::spacewalk::is_outside;
    let mut engine = GameEngine::new_demo_scene();
    plan(&mut engine, PLACE, floor());
    let who = |e: &GameEngine| out(e).first().copied();
    assert!(until(&mut engine, 3000, |e| {
        who(e).is_some_and(|w| is_suited(&e.ecs, w))
    }));
    let who = who(&engine).unwrap();
    engine.ecs.entity_mut(who).insert(VisorOpen);
    engine.tick();
    assert!(is_suited(&engine.ecs, who), "at once, still inside");
    assert!(until(&mut engine, 3000, |e| {
        let at = *e.ecs.get::<Position>(who).unwrap();
        assert!(!is_outside(e.grids(), at) || is_suited(&e.ecs, who));
        is_outside(e.grids(), at)
    }));
}

#[test]
fn nobody_goes_out_without_a_full_enough_tank() {
    let mut engine = GameEngine::new_demo_scene();
    let tank = engine.defs().spacewalk.tank;
    let tanks: Vec<Entity> = read::with::<Item>(&engine.ecs)
        .filter(|(_, i)| i.item_type_id == tank)
        .map(|(e, _)| e.id())
        .collect();
    assert!(!tanks.is_empty());
    let units = read::with::<StorageUnit>(&engine.ecs)
        .filter(|(e, _)| storage::unit_def(&engine.ecs, e.id()).is_some_and(|d| d.tank_fill > 0))
        .count();
    println!("{units} fill tanks");
    for t in tanks {
        let mut gas = tank_gas(&engine.ecs, t);
        gas.amounts = gas.amounts.map(|a| a / 10);
        engine.ecs.entity_mut(t).insert(GasTank(gas));
    }
    plan(&mut engine, PLACE, floor());
    assert!(!until(&mut engine, 60, |e| !out(e).is_empty()));
}

#[test]
fn with_little_oxygen_left_they_come_in() {
    let mut engine = GameEngine::new_demo_scene();
    plan(&mut engine, PLACE, floor());
    let who = |e: &GameEngine| out(e).first().copied();
    assert!(until(&mut engine, 3000, |e| {
        who(e).is_some_and(|w| is_suited(&e.ecs, w))
    }));
    let who = who(&engine).unwrap();
    let tank = worn(&engine.ecs, who).tank.unwrap();
    let mut gas = tank_gas(&engine.ecs, tank);
    gas.amounts = gas.amounts.map(|a| a / 10);
    engine.ecs.entity_mut(tank).insert(GasTank(gas));
    assert!(until(&mut engine, 2000, |e| {
        e.ecs.get::<Outing>(who).is_none_or(|o| o.coming_in)
    }));
    assert!(until(&mut engine, 2000, |e| !is_suited(&e.ecs, who)));
    let body = engine.ecs.get::<crate::game::medical::Body>(who).unwrap();
    assert!(!body.dead && body.oxy == 0);
}

#[test]
fn a_wall_out_there_is_built_from_the_side_open_to_space() {
    let mut engine = GameEngine::new_demo_scene();
    let (x, y) = PLACE;
    // A floor laid already, to wall in.
    let map = engine.tile_map_mut();
    map.set_tile(x, y, TileKind::Floor).unwrap();
    let wall = SiteAction::Build(Structure::Wall);
    plan(&mut engine, (x, y), wall);
    assert!(until(&mut engine, 6000, |e| tile(e, PLACE) == TileKind::Wall));
    assert!(
        until(&mut engine, 3000, |e| out(e).is_empty()),
        "and gets in"
    );
}

#[test]
fn a_hole_in_the_hull_is_closed_from_a_room_without_air() {
    let mut engine = GameEngine::new_demo_scene();
    crate::game::test_support::know_every_site(&mut engine);
    // A stretch of hull wall with a room behind it and space before it.
    let map = engine.tile_map();
    let hole = (70..95)
        .flat_map(|x| (60..88).map(move |y| (x, y)))
        .find(|&(x, y)| {
            map.tile(x, y) == Some(TileKind::Wall)
                && map.tile(x, y - 1) == Some(TileKind::Space)
                && map.tile(x, y + 1) == Some(TileKind::Floor)
        })
        .unwrap();
    let inside = (hole.0, hole.1 + 1);
    let map = engine.tile_map_mut();
    map.set_tile(hole.0, hole.1, TileKind::Floor).unwrap();
    let inside = Position::primary(inside.0, inside.1);
    let bad = |e: &GameEngine| !safe_unsuited(e.defs(), e.grids(), inside);
    assert!(until(&mut engine, 3000, bad), "{hole:?}");
    let told = |e: &GameEngine| {
        let mut kinds = e.alerts().into_iter().map(|a| a.kind);
        kinds.any(|k| matches!(k, AlertKind::Vacuum | AlertKind::LowOxygen))
    };
    assert!(until(&mut engine, 600, told), "{:?}", engine.alerts());
    plan(&mut engine, hole, SiteAction::Build(Structure::Wall));
    let built = until(&mut engine, 6000, |e| tile(e, hole) == TileKind::Wall);
    assert!(
        built,
        "{hole:?} {:?}",
        engine.ecs.query::<&Blueprint>().iter(&engine.ecs).count()
    );
}

/// Planned from the far end in, so built in order they would each float
/// loose and break up.
#[test]
fn a_row_of_plates_grows_out_from_the_hull() {
    let mut engine = GameEngine::new_demo_scene();
    let row = [3, 2, 1].map(|out| (STATION_MIN_X - out, PLACE.1));
    for at in row {
        plan(&mut engine, at, floor());
    }
    let laid = |e: &GameEngine| row.iter().all(|&at| tile(e, at) == TileKind::Subfloor);
    assert!(until(&mut engine, 9000, laid));
    // What goes on a plate is brought to it from inside.
    plan(&mut engine, row[0], SiteAction::Build(Structure::Floor));
    let floored = |e: &GameEngine| tile(e, row[0]) == TileKind::Floor;
    assert!(until(&mut engine, 3000, floored));
}

/// With both hands full, they make room for the suit.
#[test]
fn full_hands_keep_nobody_from_suiting_up() {
    let mut engine = GameEngine::new_demo_scene();
    for who in crate::game::test_support::station_crew(&engine) {
        crate::game::test_support::fill_hands(&mut engine, who);
    }
    plan(&mut engine, PLACE, floor());
    let suited = |e: &GameEngine| out(e).first().is_some_and(|&w| is_suited(&e.ecs, w));
    assert!(until(&mut engine, 3000, suited));
}

/// Someone whose shift ends while they get ready goes off it like the rest.
#[test]
fn the_end_of_a_shift_ends_an_outing() {
    use crate::game::clock::{Schedule, Slot};
    let mut engine = GameEngine::new_demo_scene();
    plan(&mut engine, PLACE, floor());
    assert!(until(&mut engine, 3000, |e| {
        out(e).first().is_some_and(|&w| is_suited(&e.ecs, w))
    }));
    let who = out(&engine)[0];
    engine
        .ecs
        .entity_mut(who)
        .insert(Schedule([Slot::Sleep; 24]));
    assert!(until(&mut engine, 6000, |e| {
        !out(e).contains(&who) && !is_suited(&e.ecs, who)
    }));
    assert!(until(&mut engine, 6000, |e| crate::game::sleep::is_asleep(
        &e.ecs, who
    )));
}
