//! Tests of flying through a crew member from the free camera.

use super::*;
use crate::game::atmosphere::{Atmosphere, GasMix, GAS_COUNT};
use crate::game::defs::BreakKind;
use crate::game::demo_scene::SHUTTLE_HELM;
use crate::game::grid::GridId;
use crate::game::medical::DamageKind;
use crate::game::world::TileKind;

const SHIP: GridId = GridId(1);
/// Long enough to walk to the shuttle from anywhere in the station.
const WALK: usize = 6000;

fn helm() -> Position {
    let (x, y) = SHUTTLE_HELM;
    Position::new(SHIP, x, y, 0)
}

/// The demo with nobody possessed.
fn free() -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    engine.release_player();
    engine.tick();
    engine
}

/// The demo flown through a crew member, and who.
fn flown() -> (GameEngine, Entity) {
    let mut engine = free();
    let who = engine.take_controls(helm(), &[]).expect("someone goes");
    assert!(engine.pilot().is_none(), "they have to get there first");
    assert_eq!(engine.on_way_to_helm(helm()), Some(who));
    for _ in 0..WALK {
        engine.tick();
        if engine.pilot().is_some() {
            break;
        }
    }
    assert_eq!(engine.pilot(), Some(who));
    (engine, who)
}

/// The shuttle's air.
fn air(engine: &mut GameEngine) -> &mut Atmosphere {
    let ship = engine.grids_mut().get_mut(SHIP).unwrap();
    &mut ship.level_mut(0).unwrap().atmos
}

fn ticks(engine: &mut GameEngine, n: usize) {
    for _ in 0..n {
        engine.tick();
    }
}

#[test]
fn somebody_free_goes_to_the_helm_and_the_player_flies_through_them() {
    let (mut engine, who) = flown();
    assert_eq!(engine.at_helm(helm()), Some(who));
    assert_eq!(engine.on_way_to_helm(helm()), None);
    assert_eq!(engine.view_grid().id, SHIP, "the view is on the ship");
    assert!(engine.flies_from_afar() && engine.helm_view().is_some());
    engine.enqueue(PlayerCommand::Helm {
        forward: 1,
        strafe: 0,
        turn: 0,
    });
    engine.tick();
    assert_eq!(engine.piloting().map(|p| p.forward), Some(1));
}

#[test]
fn they_stay_past_their_shift() {
    let (mut engine, who) = flown();
    // Every shift there is comes round in a day. One pair of lungs would use
    // up the shuttle's air by then.
    let fresh = air(&mut engine).clone();
    for _ in 0..12 {
        ticks(&mut engine, 1200);
        assert_eq!(engine.pilot(), Some(who), "{:?}", engine.take_bulletin());
        *air(&mut engine) = fresh.clone();
    }
}

#[test]
fn handing_back_lets_them_go() {
    let (mut engine, who) = flown();
    assert_eq!(engine.hand_back_controls(), Some(who));
    assert!(engine.is_camera_free());
    assert_eq!(engine.view_grid().id, SHIP, "the view stays");
    ticks(&mut engine, 2);
    assert_eq!(engine.at_helm(helm()), None);
    assert!(engine.ecs.get::<OrderQueue>(who).is_none());
    assert_eq!(engine.hand_back_controls(), None);
}

#[test]
fn whoever_is_at_the_helm_already_is_flown_through_at_once() {
    let (mut engine, who) = flown();
    engine.set_player(who);
    assert_eq!(engine.controls_holder(), None);
    assert!(engine.piloting().is_some(), "still at the helm");
    engine.release_player();
    assert!(engine.is_camera_free());
    assert_eq!(engine.take_controls(helm(), &[]), Ok(who));
    assert_eq!(engine.pilot(), Some(who));
}

#[test]
fn possessing_somebody_else_hands_back() {
    let (mut engine, who) = flown();
    let other = engine.roster().iter().map(|r| r.id).collect::<Vec<_>>();
    let other = other.into_iter().filter_map(|id| engine.body_by_id(id));
    let other = other.into_iter().find(|&w| w != who).unwrap();
    engine.set_player(other);
    engine.tick();
    assert_eq!(engine.controls_holder(), None);
    assert_eq!(engine.at_helm(helm()), None);
}

/// Everything said is over, and `words` were said of it.
fn lost(engine: &mut GameEngine, words: &str) {
    let mut said = Vec::new();
    for _ in 0..3 {
        engine.tick();
        said.extend(engine.take_bulletin());
    }
    assert!(engine.is_camera_free() && engine.controls_holder().is_none());
    assert!(said.iter().any(|s| s.contains(words)), "{said:?}");
    assert_eq!(engine.view_grid().id, SHIP, "the view stays");
}

#[test]
fn the_player_loses_them_with_a_pilot_who_is_down() {
    let (mut engine, who) = flown();
    engine.take_bulletin();
    let hurt = PlayerCommand::DebugHurt {
        kind: DamageKind::Toxin,
        part: None,
        amount: 20_000,
    };
    engine.enqueue_for(who, hurt);
    lost(&mut engine, "is down");
}

#[test]
fn and_with_one_who_breaks_down() {
    let (mut engine, who) = flown();
    crate::game::mood::breakdown::break_down(&mut engine.ecs, who, BreakKind::Refuse);
    lost(&mut engine, "broke down and left the helm");
}

#[test]
fn and_when_the_air_goes_bad() {
    let (mut engine, _) = flown();
    let grid = engine.grids_mut().get_mut(SHIP).unwrap();
    let level = grid.level_mut(0).unwrap();
    let (w, h) = (level.tile_map.width(), level.tile_map.height());
    for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
        level
            .atmos
            .set_mix(
                x,
                y,
                GasMix {
                    amounts: [0; GAS_COUNT],
                    temperature: 0,
                },
            )
            .unwrap();
    }
    lost(&mut engine, "the air is bad");
}

#[test]
fn and_without_a_helm() {
    let (mut engine, _) = flown();
    let (x, y) = SHUTTLE_HELM;
    let grid = engine.grids_mut().get_mut(SHIP).unwrap();
    let map = &mut grid.level_mut(0).unwrap().tile_map;
    map.set_tile(x, y, TileKind::Floor).unwrap();
    lost(&mut engine, "no helm left");
}

#[test]
fn a_loaded_game_is_still_flown() {
    let (engine, who) = flown();
    let id = engine
        .ecs
        .get::<crate::game::world::PersistId>(who)
        .copied();
    let loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    let pilot = loaded.pilot().expect("still flown");
    let same = loaded.ecs.get::<crate::game::world::PersistId>(pilot);
    assert_eq!(same.copied(), id);
}

#[test]
fn the_selected_go_first_and_a_wall_is_no_helm() {
    let mut engine = free();
    let crew = engine.roster();
    let last = crew.last().and_then(|r| engine.body_by_id(r.id)).unwrap();
    assert_eq!(engine.take_controls(helm(), &[last]), Ok(last));
    let wall = Position::primary(1, 1);
    assert_eq!(engine.take_controls(wall, &[]), Err(NO_HELM));
    assert_eq!(engine.controls_holder(), Some(last), "nothing changed");
}
