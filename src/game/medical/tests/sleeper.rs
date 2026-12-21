//! Tests of the sleeper: it keeps its occupant stable while powered, and
//! injects a dose at a time up to its limit.

use super::*;
use crate::game::world::{Position, TileKind};

/// The first machine tile of the station's level 0, which is powered.
fn a_machine(engine: &GameEngine) -> (u16, u16) {
    let map = engine.tile_map();
    (0..map.height())
        .flat_map(|y| (0..map.width()).map(move |x| (x, y)))
        .find(|&(x, y)| map.tile(x, y) == Some(TileKind::Machine))
        .expect("a machine")
}

/// The demo with a sleeper where its first machine was, the player lying
/// in it; the sleeper's place.
fn in_sleeper() -> (GameEngine, Position) {
    let mut engine = GameEngine::new_demo_scene();
    let (x, y) = a_machine(&engine);
    engine
        .tile_map_mut()
        .set_tile(x, y, TileKind::Sleeper)
        .expect("on the map");
    move_player(&mut engine, (x, y));
    engine.enqueue(PlayerCommand::Rest { down: true });
    engine.tick();
    (engine, Position::primary(x, y))
}

#[test]
fn a_powered_sleeper_keeps_a_critical_occupant_stable() {
    let (mut engine, at) = in_sleeper();
    assert!(
        engine.look_at(at.x, at.y).unwrap().powered,
        "the sleeper has power"
    );
    let player = engine.player().unwrap();
    let mut body = player_body(&engine);
    body.hurt(&def(), DamageKind::Toxin, None, 10500);
    engine.ecs.entity_mut(player).insert(body);
    let oxy = player_body(&engine).oxy;
    ticks(&mut engine, 20);
    assert_eq!(player_body(&engine).stage(&def()), Stage::Critical);
    assert_eq!(player_body(&engine).oxy, oxy, "no worse");
    // Out of the sleeper it gets worse.
    move_player(&mut engine, (at.x, at.y + 1));
    ticks(&mut engine, 5);
    assert!(player_body(&engine).oxy > oxy);
}

#[test]
fn it_injects_a_dose_at_a_time_up_to_its_limit() {
    let (mut engine, at) = in_sleeper();
    let player = engine.player().unwrap();
    // Someone beside it does the injecting: here, the sleeper itself is
    // used through the module, as the lying player can't.
    let sleeper = def().sleeper;
    let reagent = sleeper.reagents[0];
    let mut given = 0;
    for _ in 0..10 {
        let grids = std::mem::take(engine.grids_mut());
        let _ = crate::game::medical::sleeper::inject(&mut engine.ecs, &grids, player, at, reagent);
        *engine.grids_mut() = grids;
        given = player_body(&engine).reagents.get(reagent);
    }
    assert_eq!(given, sleeper.most);
    let grids = std::mem::take(engine.grids_mut());
    let full = crate::game::medical::sleeper::inject(&mut engine.ecs, &grids, player, at, reagent);
    let unstocked = crate::game::medical::sleeper::inject(
        &mut engine.ecs,
        &grids,
        player,
        at,
        Reagent::Peridaxon,
    );
    *engine.grids_mut() = grids;
    assert_eq!(
        full,
        Err(crate::game::medical::sleeper::SleeperRefusal::Full)
    );
    assert_eq!(
        unstocked,
        Err(crate::game::medical::sleeper::SleeperRefusal::NotStocked)
    );
}

#[test]
fn the_command_injects_whoever_lies_in_it_from_beside_it() {
    let mut engine = GameEngine::new_demo_scene();
    let (x, y) = a_machine(&engine);
    engine
        .tile_map_mut()
        .set_tile(x, y, TileKind::Sleeper)
        .expect("on the map");
    let mut crew: Vec<(u64, Entity)> =
        crate::game::read::with::<crate::game::test_room::Crew>(&engine.ecs)
            .map(|(e, _)| (e.get::<crate::game::world::PersistId>().unwrap().0, e.id()))
            .collect();
    crew.sort_unstable();
    let patient = crew[0].1;
    engine
        .ecs
        .entity_mut(patient)
        .insert((Position::primary(x, y), Lying))
        .remove::<crate::game::world::Routine>();
    move_player(&mut engine, (x, y + 1));
    let reagent = def().sleeper.reagents[1];
    engine.enqueue(PlayerCommand::SleeperInject {
        dx: 0,
        dy: -1,
        reagent,
    });
    engine.tick();
    // The dose, less one tick of metabolism.
    let given = body_of(&engine, patient).reagents.get(reagent);
    let dose = def().sleeper.dose;
    assert!(given > dose * 9 / 10 && given <= dose, "{given}");
}

#[test]
fn it_injects_nothing_into_the_dead() {
    let (mut engine, at) = in_sleeper();
    let player = engine.player().unwrap();
    let mut body = player_body(&engine);
    body.dead = true;
    engine.ecs.entity_mut(player).insert(body);
    let reagent = def().sleeper.reagents[0];
    let grids = std::mem::take(engine.grids_mut());
    let done = crate::game::medical::sleeper::inject(&mut engine.ecs, &grids, player, at, reagent);
    *engine.grids_mut() = grids;
    assert_eq!(
        done,
        Err(crate::game::medical::sleeper::SleeperRefusal::Dead)
    );
    assert_eq!(player_body(&engine).reagents.get(reagent), 0);
}
