//! Tests of the alerts: each comes when its condition holds, and goes when
//! it no longer does.

use super::*;
use crate::game::atmosphere::{GasMix, STANDARD_AMOUNT};
use crate::game::power::fuel::ReactorFuel;
use crate::game::test_room::Crew;

fn kinds(engine: &GameEngine) -> Vec<AlertKind> {
    engine.alerts().iter().map(|a| a.kind).collect()
}

fn alert(engine: &GameEngine, kind: AlertKind) -> Option<Position> {
    engine
        .alerts()
        .iter()
        .find(|a| a.kind == kind)
        .map(|a| a.at)
}

/// A station crew member, the lowest `PersistId`.
fn crew(engine: &GameEngine) -> Entity {
    let mut all: Vec<(u64, Entity)> = read::with::<Crew>(&engine.ecs)
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    all.sort_unstable();
    all[0].1
}

/// A tile of the station's corridor, which holds air.
const CORRIDOR: (u16, u16) = (80, 90);

#[test]
fn the_demo_starts_with_nothing_wrong_and_stays_so() {
    let mut engine = GameEngine::new_demo_scene();
    assert_eq!(kinds(&engine), []);
    for _ in 0..600 {
        engine.tick();
    }
    assert_eq!(kinds(&engine), [], "the derelict's raider is no alert");
}

#[test]
fn a_reactor_low_on_fuel_is_an_alert_until_refuelled() {
    let mut engine = GameEngine::new_demo_scene();
    let mut reactors: Vec<(u64, Entity, Position)> = read::with::<Decoration>(&engine.ecs)
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id(), *e.get::<Position>()?)))
        .filter(|(_, _, at)| at.grid == GridId::PRIMARY)
        .collect();
    reactors.sort_unstable_by_key(|&(id, ..)| id);
    let (_, reactor, at) = reactors[0];
    let (_, def) = fuel_of(&engine.ecs, reactor).unwrap();
    engine
        .ecs
        .entity_mut(reactor)
        .insert(ReactorFuel(def.refuel_below));
    assert_eq!(
        alert(&engine, AlertKind::LowFuel),
        None,
        "at the line: not yet"
    );
    engine
        .ecs
        .entity_mut(reactor)
        .insert(ReactorFuel(def.refuel_below - 1));
    assert_eq!(alert(&engine, AlertKind::LowFuel), Some(at));
    // The derelict's empty reactor is not the player's: no alert of its own.
    engine
        .ecs
        .entity_mut(reactor)
        .insert(ReactorFuel(def.capacity));
    assert_eq!(kinds(&engine), []);
}

#[test]
fn thin_air_and_foul_air_are_alerts_where_they_are() {
    let mut engine = GameEngine::new_demo_scene();
    let at = Position::primary(CORRIDOR.0, CORRIDOR.1);
    let level = engine.base_level_mut();
    let good = level.atmos.mix(at.x, at.y);
    level.atmos.set_mix(at.x, at.y, GasMix::empty()).unwrap();
    assert_eq!(kinds(&engine), [AlertKind::Vacuum]);
    assert_eq!(alert(&engine, AlertKind::Vacuum), Some(at));
    // Standard air with a tenth of it carbon dioxide: past the first
    // hypercapnia tier (5 000 Pa).
    let mut foul = good;
    foul.amounts[Gas::CO2.index()] = STANDARD_AMOUNT / 10;
    let level = engine.base_level_mut();
    level.atmos.set_mix(at.x, at.y, foul).unwrap();
    assert_eq!(kinds(&engine), [AlertKind::HighCo2]);
    assert_eq!(alert(&engine, AlertKind::HighCo2), Some(at));
    engine
        .base_level_mut()
        .atmos
        .set_mix(at.x, at.y, good)
        .unwrap();
    assert_eq!(kinds(&engine), []);
}

#[test]
fn hostiles_are_an_alert_only_where_they_can_reach_the_player_s_people() {
    let mut engine = GameEngine::new_demo_scene();
    assert_eq!(
        alert(&engine, AlertKind::Hostiles),
        None,
        "alone on the derelict"
    );
    let at = Position::primary(CORRIDOR.0, CORRIDOR.1);
    let raider = crate::game::ai::raiders::spawn_raider(
        &mut engine.ecs,
        at,
        crate::game::ai::raiders::RAIDER_FACTION,
    );
    assert_eq!(alert(&engine, AlertKind::Hostiles), Some(at));
    // Down, it is no threat.
    engine.ecs.get_mut::<Body>(raider).unwrap().knocked_ticks = 50;
    assert_eq!(alert(&engine, AlertKind::Hostiles), None);
}

#[test]
fn someone_of_ours_down_is_an_alert_until_up_or_dead() {
    let mut engine = GameEngine::new_demo_scene();
    let who = crew(&engine);
    let at = *engine.ecs.get::<Position>(who).unwrap();
    engine.ecs.get_mut::<Body>(who).unwrap().knocked_ticks = 50;
    assert_eq!(kinds(&engine), [AlertKind::CrewDown]);
    assert_eq!(alert(&engine, AlertKind::CrewDown), Some(at));
    engine.ecs.get_mut::<Body>(who).unwrap().dead = true;
    assert_eq!(kinds(&engine), [], "the dead are past helping");
    engine.ecs.get_mut::<Body>(who).unwrap().dead = false;
    engine.ecs.get_mut::<Body>(who).unwrap().knocked_ticks = 0;
    assert_eq!(kinds(&engine), []);
}
