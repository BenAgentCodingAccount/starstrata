use super::*;
use crate::game::spacewalk::test_kit::{pushed_off, suit_up, HOLD};
use crate::game::world::{PlayerCommand, Position};

fn give(engine: &mut GameEngine, command: PlayerCommand) {
    engine.enqueue(command);
    engine.tick();
}

#[test]
fn it_shows_with_a_sealing_helmet_and_flight_only_outside() {
    let mut engine = GameEngine::new_demo_scene();
    let who = engine.player().unwrap();
    assert_eq!(engine.suit_view(), None, "bareheaded");
    suit_up(&mut engine, who);
    let inside = engine.suit_view().unwrap();
    assert!(inside.sealed && inside.flight.is_none() && !inside.on_tank);
    assert_eq!(inside.tank.unwrap().permille(), 1000);
    assert_eq!(inside.module(SuitModule::Rcs), ModuleState::Waiting);
    let at = Position::primary(HOLD.0, HOLD.1);
    engine.ecs.entity_mut(who).insert((at, Heading::W));
    let hull = engine.suit_view().unwrap().flight.unwrap();
    assert!(!hull.adrift);
    assert_eq!((hull.speed, hull.nose, hull.course), (0, 270, None));
}

#[test]
fn a_helmet_with_no_suit_is_not_sealed_and_has_no_thrusters() {
    let mut engine = GameEngine::new_demo_scene();
    let who = engine.player().unwrap();
    suit_up(&mut engine, who);
    let mut worn = engine.ecs.get_mut::<Equipment>(who).unwrap();
    worn.set(EquipSlot::OuterSuit, None);
    let view = engine.suit_view().unwrap();
    assert!(!view.sealed);
    assert_eq!(view.module(SuitModule::Rcs), ModuleState::NotFitted);
}

#[test]
fn adrift_it_tells_speed_course_and_thrusters() {
    let (mut engine, _) = pushed_off(true);
    let view = engine.suit_view().unwrap();
    assert!(view.on_tank);
    assert_eq!(view.module(SuitModule::Rcs), ModuleState::Off);
    assert_eq!(view.module(SuitModule::Jetpack), ModuleState::NotFitted);
    assert_eq!(view.module(SuitModule::CombatHud), ModuleState::NotFitted);
    let flight = view.flight.unwrap();
    assert_eq!((flight.speed, flight.course), (150, Some(270)), "west");
    assert_eq!((flight.nose, flight.turning), (0, 0));
    assert_eq!(flight.hull, Some((90, 1)), "the wall they left");
    give(&mut engine, PlayerCommand::ToggleSuitRcs { on: true });
    let turn = PlayerCommand::SteerDrift {
        thrust: 0,
        strafe: 0,
        turn: 1,
    };
    give(&mut engine, turn);
    engine.tick();
    let view = engine.suit_view().unwrap();
    assert_eq!(view.module(SuitModule::Rcs), ModuleState::On);
    let flight = view.flight.unwrap();
    assert_eq!(flight.drive, DriveKind::EmergencyRcs);
    assert_eq!((flight.turning, flight.nose), (1, 0), "the view turns too");
    assert!(flight.heading_angle > 0 && flight.course.unwrap() < 270);
}
