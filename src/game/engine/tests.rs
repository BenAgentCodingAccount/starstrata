//! Unit tests for `GameEngine`: construction, ticks, queued commands and accessors.

use super::*;
use crate::game::construction::{SITE_WORK, WORK_PER_TICK};
use crate::game::test_support::*;

#[test]
fn tick_count_increments_and_queue_persists() {
    let mut engine = engine_with_test_room();
    engine.enqueue_move(MoveIntent::right());
    engine.enqueue_move(MoveIntent::right());
    assert_eq!(engine.queued_intents(), 2);

    engine.tick();
    assert_eq!(engine.tick_count(), 1);
    assert_eq!(player_pos(&engine), Position::primary(6, 5));
    assert_eq!(engine.queued_intents(), 1, "second intent stays queued");

    engine.tick();
    assert_eq!(engine.tick_count(), 2);
    assert_eq!(player_pos(&engine), Position::primary(7, 5));
    assert_eq!(engine.queued_intents(), 0);

    engine.tick();
    assert_eq!(engine.tick_count(), 3);
    assert_eq!(player_pos(&engine), Position::primary(7, 5));
}

#[test]
fn one_command_per_tick_whatever_the_order() {
    // Move runs before PickUp in the schedule, so before the rule
    // `[Move, PickUp]` finished in one tick and `[PickUp, Move]` in two.
    let pick = PlayerCommand::PickUp { item: 0, count: 0 };
    let walk = PlayerCommand::Move(MoveIntent::right());
    for order in [[walk, pick], [pick, walk]] {
        let mut engine = engine_with_test_room();
        order.into_iter().for_each(|c| engine.enqueue(c));
        engine.tick();
        assert_eq!(
            engine.queued_intents(),
            1,
            "{order:?}: one left after tick 1"
        );
        engine.tick();
        assert_eq!(engine.queued_intents(), 0, "{order:?}: done after tick 2");
    }
}

#[test]
fn tick_count_increments() {
    let mut engine = engine_with_test_room();
    for expected in 1..=3 {
        engine.tick();
        assert_eq!(engine.tick_count(), expected);
    }
}

#[test]
fn deterministic_100_tick_sequence() {
    let mut a = engine_with_test_room();
    let mut b = engine_with_test_room();
    let sequence = (0..100)
        .map(|i| match i % 4 {
            0 => MoveIntent::right(),
            1 => MoveIntent::right(),
            2 => MoveIntent::up(),
            _ => MoveIntent::down(),
        })
        .collect::<Vec<_>>();
    for intent in &sequence {
        a.enqueue_move(*intent);
        b.enqueue_move(*intent);
    }
    for _ in 0..100 {
        a.tick();
        b.tick();
    }
    assert_eq!(player_pos(&a), player_pos(&b));
    assert_eq!(a.tick_count(), b.tick_count());
    assert_eq!(a.tick_count(), 100);
    assert_eq!(player_pos(&a), Position::primary(8, 5));
}

#[test]
fn headless_dry_run_20_ticks() {
    let mut engine = GameEngine::new_with_test_room();

    let sequence = vec![
        MoveIntent::right(),
        MoveIntent::right(),
        MoveIntent::right(),
        MoveIntent::right(),
        MoveIntent::right(),
        MoveIntent::up(),
        MoveIntent::up(),
        MoveIntent::up(),
        MoveIntent::left(),
        MoveIntent::left(),
        MoveIntent::down(),
    ];
    for intent in sequence {
        engine.enqueue_move(intent);
    }

    for _ in 0..20 {
        engine.tick();
    }

    assert_eq!(engine.tick_count(), 20);
    assert_eq!(engine.player_position(), Some(Position::primary(6, 3)));
}

#[test]
fn demo_map_contains_all_7_tile_kinds() {
    let engine = GameEngine::new_demo_scene();
    let mut found = [false; 7];

    for y in 0..engine.tile_map().height() {
        for x in 0..engine.tile_map().width() {
            // Cables are laid under the floor, not tiles of their own.
            if engine
                .tile_map()
                .laid(x, y)
                .contains(crate::game::world::SubfloorKind::Cable)
            {
                found[6] = true;
            }
            if let Some(kind) = engine.tile_map().tile(x, y) {
                match kind {
                    TileKind::Wall => found[0] = true,
                    TileKind::Floor => found[1] = true,
                    TileKind::Door => found[2] = true,
                    TileKind::Airlock => found[3] = true,
                    TileKind::Machine => found[4] = true,
                    TileKind::Storage => found[5] = true,
                    TileKind::Ground
                    | TileKind::Space
                    | TileKind::Subfloor
                    | TileKind::Lamp
                    | TileKind::Helm
                    | TileKind::Open
                    | TileKind::Stairs
                    | TileKind::Ladder
                    | TileKind::CableRiser
                    | TileKind::Window
                    | TileKind::Table
                    | TileKind::CardTable
                    | TileKind::Arcade
                    | TileKind::MorgueDrawers
                    | TileKind::MorgueSlab
                    | TileKind::Incinerator
                    | TileKind::EjectionChute
                    | TileKind::OreBin
                    | TileKind::Bunk
                    | TileKind::Locker
                    | TileKind::Hydroponics
                    | TileKind::Scrubber
                    | TileKind::OxygenGenerator
                    | TileKind::Battery
                    | TileKind::AsteroidRock
                    | TileKind::OreVein
                    | TileKind::MiningModule
                    | TileKind::LaserTurret
                    | TileKind::Refinery
                    | TileKind::Fabricator
                    | TileKind::Telescope
                    | TileKind::PassiveRadar
                    | TileKind::ActiveRadar
                    | TileKind::SensorConsole
                    | TileKind::GasPump
                    | TileKind::PipeValve
                    | TileKind::GasTank
                    | TileKind::AirVent
                    | TileKind::AirIntake
                    | TileKind::GasFilter
                    | TileKind::AirSupply
                    | TileKind::SignalButton
                    | TileKind::SignalSwitch
                    | TileKind::SignalSensor
                    | TileKind::LogicBox
                    | TileKind::WaterMelter
                    | TileKind::WaterTank
                    | TileKind::Stove
                    | TileKind::Engine
                    | TileKind::ShipFrame
                    | TileKind::OperatingTable
                    | TileKind::MedicalBed
                    | TileKind::IvStand
                    | TileKind::Sleeper
                    | TileKind::BodyScanner
                    | TileKind::Recharger
                    | TileKind::BrokenWindow
                    | TileKind::BrokenMachine => {}
                }
            }
        }
    }

    for (i, &found_kind) in found.iter().enumerate() {
        assert!(found_kind, "TileKind {:?} not found in demo map", i);
    }
}

#[test]
fn player_action_reports_build_progress_until_done() {
    use crate::game::construction::{SiteAction, Structure};
    use crate::game::{PlayerAction, PlayerActionKind};
    let mut engine = GameEngine::new_with_test_room();
    plain_work(&mut engine);
    let player = engine.player().unwrap();
    assert_eq!(engine.player_action(), None, "idle player has no action");
    give(&mut engine, player, 4, 1);
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Build(Structure::Wall),
    });
    for _ in 0..13 {
        engine.tick();
    }
    let action = engine.player_action().expect("building");
    assert_eq!(
        action,
        PlayerAction {
            kind: PlayerActionKind::Build(Structure::Wall),
            progress: 26 * WORK_PER_TICK,
            total: SITE_WORK,
        }
    );
    assert_eq!(action.percent(), 65);
    for _ in 0..7 {
        engine.tick();
    }
    assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Wall));
    assert_eq!(
        engine.player_action(),
        None,
        "a finished build ends the action"
    );
}

#[test]
fn player_action_reports_what_is_deconstructed() {
    use crate::game::construction::SiteAction;
    use crate::game::PlayerActionKind;
    let mut engine = GameEngine::new_with_test_room();
    plain_work(&mut engine);
    let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Deconstruct,
    });
    engine.tick();
    let action = engine.player_action().expect("deconstructing");
    assert_eq!(
        action.kind,
        PlayerActionKind::Deconstruct(TileKind::Wall, None)
    );
    assert_eq!(action.progress, 2 * WORK_PER_TICK);
}

#[test]
fn player_action_ends_when_the_player_moves_or_turns_away() {
    use crate::game::construction::{SiteAction, Structure};
    for stop in [
        PlayerCommand::Face { dx: 1, dy: 0 },
        PlayerCommand::Move(MoveIntent::left()),
    ] {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        give(&mut engine, player, 4, 1);
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick();
        assert!(engine.player_action().is_some());
        engine.enqueue(stop);
        engine.tick();
        assert_eq!(engine.player_action(), None, "{stop:?} ends the action");
    }
}
