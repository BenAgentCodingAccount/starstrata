//! Tests of the alerts: each comes when its condition holds, and goes when
//! it no longer does.

use super::*;
use crate::game::atmosphere::{GasMix, STANDARD_AMOUNT};
use crate::game::power::fuel::{fuel_of, ReactorFuel};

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
    crate::game::test_support::station_crew(engine)[0]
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

/// The fuelled objects of the station, by `PersistId`: which, and where.
fn reactors(engine: &GameEngine) -> Vec<(Entity, Position)> {
    let mut found: Vec<(u64, Entity, Position)> = read::with::<Decoration>(&engine.ecs)
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id(), *e.get::<Position>()?)))
        .filter(|&(_, e, at)| at.grid == GridId::PRIMARY && fuel_of(&engine.ecs, e).is_some())
        .collect();
    found.sort_unstable_by_key(|r| r.0);
    found.into_iter().map(|(_, e, at)| (e, at)).collect()
}

#[test]
fn a_network_low_on_fuel_is_one_alert_with_the_minutes_left_in_all_of_it() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let fuelled = reactors(&engine);
    assert_eq!(fuelled.len(), 5);
    let fill = |engine: &mut GameEngine, each: u32| {
        for (reactor, _) in read::with::<ReactorFuel>(&engine.ecs)
            .map(|(e, _)| (e.id(), ()))
            .collect::<Vec<_>>()
        {
            engine.ecs.entity_mut(reactor).insert(ReactorFuel(each));
        }
    };
    let low = |engine: &GameEngine| {
        let all = engine.alerts().into_iter();
        all.filter(|a| a.kind == AlertKind::LowFuel && a.at.grid == GridId::PRIMARY)
            .collect::<Vec<_>>()
    };
    let (_, def) = fuel_of(&engine.ecs, fuelled[0].0).unwrap();
    fill(&mut engine, def.capacity);
    engine
        .ecs
        .entity_mut(fuelled[1].0)
        .insert(ReactorFuel(def.per_item));
    assert_eq!(low(&engine), [], "one of them low: the others have enough");
    fill(&mut engine, 6_000);
    engine.ecs.entity_mut(fuelled[2].0).insert(ReactorFuel(10));
    let alerts = low(&engine);
    let [one] = &alerts[..] else {
        panic!("{alerts:?}");
    };
    assert_eq!(one.at, fuelled[2].1, "the lowest of them");
    assert!(one.what.contains(" min left in 5 reactors"), "{}", one.what);
    assert!(one.what.ends_with("13 in stock"), "{}", one.what);
    // Once dry they put out nothing, and are still one network.
    fill(&mut engine, 0);
    engine.tick();
    engine.tick();
    let alerts = low(&engine);
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    let what = &alerts[0].what;
    assert!(what.contains("out of fuel in 5 reactors"), "{what}");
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
