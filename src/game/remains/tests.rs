//! Tests of morgue trays, incinerators and ejection chutes worked by hand,
//! and of what flies off into space.

use super::flung::Flung;
use super::holder::{holder, is_kept_cold, Holder, HolderAct, Kind};
use super::*;
use crate::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
use crate::game::atmosphere::{Atmosphere, Gas};
use crate::game::grid::GridOwner;
use crate::game::heading::Heading;
use crate::game::pull::Pulling;
use crate::game::spacewalk::drift::Drifting;
use crate::game::test_support::*;
use crate::game::world::{Decoration, PlayerCommand, SubfloorKind, TileKind, TileMap, TileState};
use crate::game::GameEngine;

/// The machine under test, facing south but for the chute, which faces the
/// room from its west wall; and the tile before each.
pub(super) const AT: (u16, u16) = (6, 4);
pub(super) const FRONT: (u16, u16) = (6, 5);
pub(super) const CHUTE: (u16, u16) = (0, 6);
const BEFORE_CHUTE: (u16, u16) = (1, 6);

pub(super) fn at((x, y): (u16, u16)) -> Position {
    Position::primary(x, y)
}

/// A 12 x 12 room full of air with a `kind` at [`AT`] and a chute, both
/// powered, and someone of the player's possessed at `stands`.
pub(super) fn room(kind: TileKind, stands: (u16, u16)) -> (GameEngine, Entity) {
    let mut map = TileMap::filled(12, 12, TileKind::Floor);
    for i in 0..12 {
        for (x, y) in [(i, 0), (i, 11), (0, i), (11, i)] {
            map.set_tile(x, y, TileKind::Wall).unwrap();
        }
    }
    for x in 0..=10 {
        map.lay(x, 3, SubfloorKind::Cable).unwrap();
    }
    for y in 4..=6 {
        map.lay(0, y, SubfloorKind::Cable).unwrap();
    }
    map.set_tile(AT.0, AT.1, kind).unwrap();
    map.set_tile(CHUTE.0, CHUTE.1, TileKind::EjectionChute)
        .unwrap();
    map.set_heading(CHUTE.0, CHUTE.1, Heading::E).unwrap();
    let mut engine = GameEngine::new(map);
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    engine.spawn_with_id((at((1, 2)), Decoration { kind: 1 }));
    let who = spawn_raider(&mut engine.ecs, at(stands), GridOwner::Player);
    engine.set_player(who);
    engine.tick();
    (engine, who)
}

/// A dead raider at `(x, y)`.
pub(super) fn body(engine: &mut GameEngine, (x, y): (u16, u16)) -> Entity {
    let who = raider(engine, (x, y));
    engine.ecs.get_mut::<Body>(who).unwrap().dead = true;
    who
}

pub(super) fn raider(engine: &mut GameEngine, place: (u16, u16)) -> Entity {
    spawn_raider(&mut engine.ecs, at(place), RAIDER_FACTION)
}

pub(super) fn id(engine: &GameEngine, e: Entity) -> u64 {
    engine.ecs.get::<PersistId>(e).unwrap().0
}

pub(super) fn give(engine: &mut GameEngine, place: (u16, u16), act: HolderAct) {
    engine.enqueue(PlayerCommand::Holder { at: at(place), act });
    engine.tick();
}

fn is_on(engine: &mut GameEngine, (x, y): (u16, u16)) -> bool {
    engine.base_level_mut().tile_map.state(x, y) == Some(TileState::Working { on: true })
}

#[test]
fn a_body_is_laid_in_a_drawer_by_hand_and_taken_out_again() {
    let (mut engine, _) = room(TileKind::MorgueDrawers, (5, 5));
    let dead = body(&mut engine, (8, 8));
    give(&mut engine, AT, HolderAct::Open(1));
    assert!(is_on(&mut engine, AT), "a drawer is out");
    engine.ecs.entity_mut(dead).insert(at(FRONT));
    give(&mut engine, AT, HolderAct::Shut);
    assert!(!is_on(&mut engine, AT));
    assert!(engine.ecs.get::<Position>(dead).is_none());
    let who = id(&engine, dead);
    let kept = holder(&engine.ecs, Kind::Drawers, at(AT));
    assert_eq!(kept.slots.len(), 3);
    assert_eq!(kept.slots[1].body, Some(who));
    assert!(is_kept_cold(&engine.ecs, who));
    assert!(remains(&engine.ecs, dead).laid);
    // Another drawer brings nobody out; theirs does.
    give(&mut engine, AT, HolderAct::Open(0));
    assert!(engine.ecs.get::<Position>(dead).is_none());
    give(&mut engine, AT, HolderAct::Open(1));
    assert_eq!(engine.ecs.get::<Position>(dead), Some(&at(FRONT)));
    assert!(!is_kept_cold(&engine.ecs, who));
}

#[test]
fn what_is_pulled_goes_in_with_the_drawer() {
    let (mut engine, who) = room(TileKind::MorgueDrawers, (5, 5));
    let dead = body(&mut engine, (4, 5));
    give(&mut engine, AT, HolderAct::Open(0));
    // Still two tiles off: they stay out.
    let pulls = Pulling(id(&engine, dead));
    engine.ecs.entity_mut(who).insert(pulls);
    give(&mut engine, AT, HolderAct::Shut);
    assert!(engine.ecs.get::<Position>(dead).is_some());
    give(&mut engine, AT, HolderAct::Open(0));
    engine.ecs.entity_mut(who).insert(at((7, 5)));
    engine.ecs.entity_mut(dead).insert(at((7, 6)));
    engine.ecs.entity_mut(who).insert(pulls);
    give(&mut engine, AT, HolderAct::Shut);
    assert!(engine.ecs.get::<Position>(dead).is_none());
    assert!(engine.ecs.get::<Pulling>(who).is_none());
}

#[test]
fn nobody_works_one_from_afar_or_from_behind() {
    let (mut engine, _) = room(TileKind::MorgueDrawers, (9, 9));
    give(&mut engine, AT, HolderAct::Open(0));
    assert!(!is_on(&mut engine, AT));
    let (mut engine, _) = room(TileKind::MorgueDrawers, (6, 2));
    give(&mut engine, AT, HolderAct::Open(0));
    assert!(!is_on(&mut engine, AT));
}

#[test]
fn a_tray_torn_down_leaves_who_was_in_it() {
    let (mut engine, _) = room(TileKind::MorgueDrawers, (5, 5));
    let dead = body(&mut engine, FRONT);
    give(&mut engine, AT, HolderAct::Shut);
    give(&mut engine, AT, HolderAct::Open(2));
    engine.ecs.entity_mut(dead).insert(at(FRONT));
    give(&mut engine, AT, HolderAct::Shut);
    assert!(engine.ecs.get::<Position>(dead).is_none());
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(AT.0, AT.1, TileKind::Floor).unwrap();
    engine.tick();
    assert_eq!(engine.ecs.get::<Position>(dead), Some(&at(AT)));
    assert_eq!(read::with::<Holder>(&engine.ecs).count(), 0);
}

#[test]
fn the_incinerator_leaves_nothing_but_fumes() {
    let (mut engine, _) = room(TileKind::Incinerator, (5, 5));
    let dead = body(&mut engine, FRONT);
    let foul = |e: &mut GameEngine| -> u64 {
        let air = &e.base_level_mut().atmos;
        let all = (0..144).map(|i| u64::from(air.gas_at(i).amount(Gas::CO2)));
        all.sum()
    };
    let before = foul(&mut engine);
    give(&mut engine, AT, HolderAct::Run);
    assert!(!is_on(&mut engine, AT), "empty");
    give(&mut engine, AT, HolderAct::Load);
    assert!(engine.ecs.get::<Position>(dead).is_none());
    give(&mut engine, AT, HolderAct::Run);
    assert!(is_on(&mut engine, AT));
    give(&mut engine, AT, HolderAct::Unload);
    let ticks = engine.defs().bodies.burn_ticks;
    for _ in 0..ticks {
        engine.tick();
    }
    assert!(!is_on(&mut engine, AT));
    assert!(engine.ecs.get_entity(dead).is_none(), "burnt");
    assert!(foul(&mut engine) > before);
}

#[test]
fn a_chute_shoots_a_body_out_for_good() {
    let (mut engine, _) = room(TileKind::MorgueSlab, BEFORE_CHUTE);
    let dead = body(&mut engine, BEFORE_CHUTE);
    give(&mut engine, CHUTE, HolderAct::Load);
    give(&mut engine, CHUTE, HolderAct::Run);
    for _ in 0..12 {
        engine.tick();
    }
    let flung = *engine.ecs.get::<Flung>(dead).expect("flies off");
    assert!(flung.vx < 0 && flung.vy == 0, "straight out");
    assert!(engine.ecs.get::<Position>(dead).is_none());
    let (_, size) = flung.pose(65536, 50);
    assert!(size > 990);
    // The same after a save.
    let state = engine.sim_state();
    let again = GameEngine::from_sim_state(&state).unwrap();
    assert_eq!(again.canonical_hash(), engine.canonical_hash());
    // At the edge there is nobody any more; about a minute on.
    assert!((400..900).contains(&flung.of), "{}", flung.of);
    let mut last = flung;
    for _ in 0..flung.of {
        engine.tick();
        if let Some(&now) = engine.ecs.get::<Flung>(dead) {
            last = now;
        }
    }
    assert!(engine.ecs.get_entity(dead).is_none(), "gone");
    assert!(last.pose(65536, 50).1 < 510, "half its size");
}

#[test]
fn a_chute_needs_open_space_behind_it() {
    let (mut engine, _) = room(TileKind::MorgueSlab, (3, 6));
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(2, 6, TileKind::EjectionChute).unwrap();
    map.set_heading(2, 6, Heading::E).unwrap();
    engine.tick();
    let grids = engine.grids();
    assert!(holder::can_run(grids, Kind::Chute, at((2, 6))).is_err());
    assert!(holder::can_run(grids, Kind::Chute, at(CHUTE)).is_ok());
}

#[test]
fn whoever_climbs_in_drifts_and_can_come_back() {
    let (mut engine, who) = room(TileKind::MorgueSlab, BEFORE_CHUTE);
    give(&mut engine, CHUTE, HolderAct::Climb);
    for _ in 0..11 {
        engine.tick();
    }
    let out = *engine.ecs.get::<Drifting>(who).expect("adrift");
    assert!(out.vx < 0 && out.ejected);
    for _ in 0..20 {
        engine.tick();
    }
    let on = engine.ecs.get::<Drifting>(who).expect("the hull lets go");
    assert!(on.x < out.x);
    // Dead, they fly off like any body.
    engine.ecs.get_mut::<Body>(who).unwrap().dead = true;
    engine.tick();
    engine.tick();
    assert!(engine.ecs.get::<Flung>(who).is_some());
}

#[test]
fn only_enemies_who_are_down_are_shot_out_alive() {
    let (mut engine, who) = room(TileKind::MorgueSlab, BEFORE_CHUTE);
    let foe = raider(&mut engine, (1, 7));
    let hold = Pulling(id(&engine, foe));
    engine.ecs.get_mut::<Body>(foe).unwrap().oxy = 15_000;
    engine.ecs.entity_mut(who).insert(hold);
    give(&mut engine, CHUTE, HolderAct::Run);
    for _ in 0..11 {
        engine.tick();
    }
    assert!(engine.ecs.get::<Drifting>(foe).is_some());
    // One of the player's own never is.
    let (mut engine, who) = room(TileKind::MorgueSlab, BEFORE_CHUTE);
    spawn_crew_at(&mut engine, 1, 7);
    let friend = crew_entity_at(&mut engine, 1, 7).unwrap();
    let hold = Pulling(id(&engine, friend));
    engine.ecs.entity_mut(who).insert(hold);
    give(&mut engine, CHUTE, HolderAct::Run);
    assert!(!is_on(&mut engine, CHUTE));
}
