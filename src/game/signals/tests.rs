use super::*;
use crate::game::pipes::SetFitting;
use crate::game::test_support::engine_with_test_room;
use crate::game::world::{Fixture, FixtureKind, Heading, PlayerCommand, SubfloorSet};
use crate::game::GameEngine;

const PINK: SubfloorKind = SubfloorKind::Wire1;
const TEAL: SubfloorKind = SubfloorKind::Wire2;

/// The test room with `kinds` along row 3 and a pink wire under them all.
fn row(kinds: &[(u16, TileKind)]) -> GameEngine {
    let mut engine = engine_with_test_room();
    let map = engine.tile_map_mut();
    for x in 2..8 {
        map.lay(x, 3, PINK).unwrap();
    }
    for &(x, kind) in kinds {
        map.set_tile(x, 3, kind).unwrap();
    }
    engine
}

fn at(x: u16) -> Position {
    Position::primary(x, 3)
}

fn on(engine: &GameEngine, x: u16) -> bool {
    crate::game::switching::is_on(engine.tile_map(), x, 3)
}

fn carries(engine: &GameEngine, x: u16) -> i32 {
    let signals = &engine.grids().primary().signals;
    signals.on(0, (x, 3), 1).unwrap()
}

fn ticks(engine: &mut GameEngine, n: u32) {
    (0..n).for_each(|_| engine.tick());
}

#[test]
fn a_button_opens_a_door_for_as_long_as_it_sends() {
    let mut engine = row(&[(2, TileKind::SignalButton), (6, TileKind::Door)]);
    ticks(&mut engine, 3);
    assert!(!on(&engine, 6), "a wire alone changes nothing");
    engine.set_wired(at(2), SetWired::Press);
    ticks(&mut engine, 3);
    assert_eq!(carries(&engine, 4), 1);
    assert!(on(&engine, 6));
    let most = engine.defs().signals.button_ticks;
    ticks(&mut engine, most);
    assert_eq!(carries(&engine, 4), 0);
    assert!(!on(&engine, 6));
}

#[test]
fn a_button_is_pressed_by_hand() {
    let mut engine = row(&[(5, TileKind::SignalButton)]);
    let player = engine.player().unwrap();
    engine
        .ecs
        .entity_mut(player)
        .insert((Position::primary(5, 4), Heading::N));
    engine.enqueue(PlayerCommand::Interact);
    ticks(&mut engine, 3);
    assert_eq!(carries(&engine, 7), 1);
}

#[test]
fn a_door_stays_open_while_somebody_stands_in_it() {
    let mut engine = row(&[(2, TileKind::SignalSwitch), (6, TileKind::Door)]);
    ticks(&mut engine, 2);
    engine.switch_machine(at(2), true);
    ticks(&mut engine, 3);
    assert!(on(&engine, 6));
    let player = engine.player().unwrap();
    engine.ecs.entity_mut(player).insert(at(6));
    engine.switch_machine(at(2), false);
    ticks(&mut engine, 5);
    assert!(on(&engine, 6), "never on anyone");
    engine.ecs.entity_mut(player).insert(at(4));
    ticks(&mut engine, 1);
    assert!(!on(&engine, 6), "as soon as they are out");
}

#[test]
fn a_switch_works_a_wall_light_and_a_machine() {
    let mut engine = row(&[(2, TileKind::SignalSwitch), (6, TileKind::Machine)]);
    let light = (4, 1, Heading::N);
    let map = engine.tile_map_mut();
    map.set_fixture(light, Some(Fixture::new(FixtureKind::WALL_LIGHT)))
        .unwrap();
    for y in 1..3 {
        map.lay(4, y, PINK).unwrap();
    }
    ticks(&mut engine, 2);
    assert!(on(&engine, 6), "as it was");
    for now in [true, false] {
        engine.switch_machine(at(2), now);
        ticks(&mut engine, 3);
        assert_eq!(on(&engine, 6), now);
        assert_eq!(engine.tile_map().fixture(light).unwrap().on, now);
    }
}

#[test]
fn between_changes_hands_have_their_way() {
    let mut engine = row(&[(2, TileKind::SignalSwitch), (6, TileKind::Machine)]);
    engine.switch_machine(at(2), true);
    ticks(&mut engine, 3);
    engine.switch_machine(at(6), false);
    ticks(&mut engine, 5);
    assert!(!on(&engine, 6), "nobody switches it back on");
    engine.set_wired(at(6), SetWired::Number(5));
    engine.set_wired(at(6), SetWired::Op(Op::Below));
    ticks(&mut engine, 1);
    assert!(on(&engine, 6), "a new rule is gone by at once");
}

#[test]
fn what_is_sent_on_one_wire_adds_up_and_layers_stay_apart() {
    let mut engine = row(&[(2, TileKind::SignalSwitch), (7, TileKind::SignalSwitch)]);
    engine.tile_map_mut().lay(2, 3, TEAL).unwrap();
    engine.set_wired(at(2), SetWired::Gives(5));
    engine.set_wired(at(7), SetWired::Gives(-2));
    for x in [2, 7] {
        engine.switch_machine(at(x), true);
    }
    ticks(&mut engine, 3);
    assert_eq!(carries(&engine, 4), 3);
    engine.set_wired(at(2), SetWired::Sends(Some(2)));
    ticks(&mut engine, 3);
    assert_eq!(carries(&engine, 4), -2);
    let signals = &engine.grids().primary().signals;
    assert_eq!(signals.on(0, (2, 3), 2), Some(5));
}

#[test]
fn a_cut_wire_carries_nothing_past_the_cut() {
    let mut engine = row(&[(2, TileKind::SignalSwitch)]);
    engine.switch_machine(at(2), true);
    ticks(&mut engine, 2);
    assert_eq!(carries(&engine, 7), 1);
    let map = engine.tile_map_mut();
    map.set_laid(5, 3, SubfloorSet::EMPTY).unwrap();
    ticks(&mut engine, 2);
    assert_eq!((carries(&engine, 4), carries(&engine, 7)), (1, 0));
}

#[test]
fn a_sensor_reads_the_air_and_the_people() {
    let mut engine = row(&[(4, TileKind::SignalSensor)]);
    let level = engine.base_level_mut();
    level.atmos = crate::game::atmosphere::Atmosphere::new_filled(&level.tile_map);
    let player = engine.player().unwrap();
    let read = |sense, engine: &mut GameEngine| {
        engine.set_wired(at(4), SetWired::Sense(sense));
        ticks(engine, 2);
        carries(engine, 4)
    };
    assert_eq!(read(Sense::Pressure, &mut engine), 101);
    assert_eq!(read(Sense::Oxygen, &mut engine), 210);
    assert_eq!(read(Sense::CarbonDioxide, &mut engine), 0);
    assert_eq!(read(Sense::Temperature, &mut engine), 20);
    assert_eq!(read(Sense::People, &mut engine), 0);
    engine
        .ecs
        .entity_mut(player)
        .insert(Position::primary(5, 4));
    assert_eq!(read(Sense::People, &mut engine), 1);
}

#[test]
fn a_loaded_game_goes_on_the_same() {
    let mut engine = row(&[
        (2, TileKind::SignalButton),
        (4, TileKind::SignalSensor),
        (6, TileKind::Door),
    ]);
    engine.set_wired(at(4), SetWired::Sense(Sense::People));
    engine.set_wired(at(2), SetWired::Press);
    ticks(&mut engine, 4);
    let saved = engine.sim_state();
    let mut loaded = GameEngine::from_sim_state(&saved).unwrap();
    for _ in 0..30 {
        engine.tick();
        loaded.tick();
        assert_eq!(engine.canonical_hash(), loaded.canonical_hash());
    }
}

#[test]
fn a_pump_goes_by_what_a_sensor_reads() {
    let mut engine = row(&[(2, TileKind::SignalSensor), (6, TileKind::GasPump)]);
    let level = engine.base_level_mut();
    level.atmos = crate::game::atmosphere::Atmosphere::new_filled(&level.tile_map);
    engine.set_fitting(at(6), SetFitting::Kpa(50));
    engine.set_wired(at(6), SetWired::Number(90));
    ticks(&mut engine, 3);
    assert!(on(&engine, 6));
    let level = engine.base_level_mut();
    level.atmos =
        crate::game::atmosphere::Atmosphere::new(level.tile_map.width(), level.tile_map.height());
    ticks(&mut engine, 3);
    assert!(!on(&engine, 6), "the room is empty");
}

/// A logic box at (5, 3) facing east, pink and teal wire behind it, each
/// with a switch, and pink ahead.
fn boxed(op: Op, number: i32) -> GameEngine {
    let mut engine = engine_with_test_room();
    let map = engine.tile_map_mut();
    for (x, kind) in [(3, PINK), (4, PINK), (6, PINK), (7, PINK)] {
        map.lay(x, 3, kind).unwrap();
    }
    for y in [3, 4] {
        map.lay(4, y, TEAL).unwrap();
    }
    map.set_tile(3, 3, TileKind::SignalSwitch).unwrap();
    map.set_tile(4, 4, TileKind::SignalSwitch).unwrap();
    map.set_tile(5, 3, TileKind::LogicBox).unwrap();
    map.set_heading(5, 3, Heading::E).unwrap();
    engine.set_wired(at(5), SetWired::Op(op));
    engine.set_wired(at(5), SetWired::Number(number));
    engine
}

/// Set the box's inputs and see what it sends after `n` ticks.
fn gives(engine: &mut GameEngine, (a, b): (i32, i32), n: u32) -> i32 {
    for (place, value) in [(at(3), a), (Position::primary(4, 4), b)] {
        engine.set_wired(place, SetWired::Gives(value));
        engine.switch_machine(place, true);
    }
    ticks(engine, n);
    carries(engine, 7)
}

#[test]
fn a_logic_box_adds_and_compares() {
    use Op::{Above, Add, Below, Both, Divide, Either, Equal, Multiply, Subtract, Unlike};
    let sums = [(Add, 12), (Subtract, 2), (Multiply, 35), (Divide, 1)];
    let asks = [
        (Above, 1),
        (Below, 0),
        (Equal, 0),
        (Unlike, 1),
        (Both, 1),
        (Either, 1),
    ];
    for (op, want) in sums.into_iter().chain(asks) {
        let mut engine = boxed(op, 5);
        assert_eq!(gives(&mut engine, (7, 0), 4), want, "{op:?} its own number");
        engine.set_wired(at(5), SetWired::Second(Some(2)));
        engine.set_wired(at(5), SetWired::Number(99));
        assert_eq!(gives(&mut engine, (7, 5), 4), want, "{op:?} the teal wire");
    }
    let mut engine = boxed(Divide, 0);
    assert_eq!(gives(&mut engine, (7, 0), 4), 0, "by nothing");
    let mut engine = boxed(Above, 5);
    engine.set_wired(at(5), SetWired::Gives(40));
    assert_eq!(gives(&mut engine, (7, 0), 4), 40);
}

#[test]
fn a_logic_box_holds_and_waits() {
    let mut engine = boxed(Op::Hold, 0);
    engine.set_wired(at(5), SetWired::Second(Some(2)));
    assert_eq!(gives(&mut engine, (0, 0), 4), 0);
    assert_eq!(gives(&mut engine, (1, 0), 4), 1);
    assert_eq!(gives(&mut engine, (0, 0), 4), 1, "held");
    assert_eq!(gives(&mut engine, (1, 1), 4), 0, "the second wins");
    let mut engine = boxed(Op::Wait, 20);
    assert_eq!(gives(&mut engine, (1, 0), 15), 0);
    assert_eq!(gives(&mut engine, (1, 0), 10), 1);
    assert_eq!(gives(&mut engine, (0, 0), 4), 0);
}
