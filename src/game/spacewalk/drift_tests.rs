use super::drift::Drifting;
use super::drive::{active_drive, DriveKind};
use super::test_kit::{adrift_at, give, pushed_off, HOLD};
use super::tests::{act, suit_up, undocked, SHIP};
use super::*;
use crate::game::demo_scene::SHUTTLE_HELM;
use crate::game::medical::Body;
use crate::game::sector::SectorId;
use crate::game::state::ComponentRecord;
use crate::game::test_support::*;
use crate::game::world::{Heading, Path, PlayerCommand};

const fn steer(thrust: i8, strafe: i8, turn: i8) -> PlayerCommand {
    PlayerCommand::SteerDrift {
        thrust,
        strafe,
        turn,
    }
}

fn body(engine: &GameEngine) -> Drifting {
    *engine.player_adrift().expect("adrift")
}

/// Tick until the player holds on to a hull again, `most` ticks at most.
fn caught(engine: &mut GameEngine, most: usize) -> Position {
    for _ in 0..most {
        engine.tick();
        if let Some(at) = engine.player_position() {
            assert!(engine.player_adrift().is_none(), "one or the other");
            assert!(can_stay(engine.grids(), engine.defs(), at), "{at:?}");
            return at;
        }
    }
    panic!("never caught: {:?}", body(engine));
}

#[test]
fn a_push_sends_them_off_the_hull_for_good() {
    let (mut engine, who) = pushed_off(false);
    let start = body(&engine);
    let speed = engine.defs().spacewalk.push_off_speed;
    assert_eq!(engine.ecs.get::<Position>(who), None, "on no grid");
    assert_eq!((start.vx, start.vy), (-speed, 0));
    assert_eq!(start.x, i64::from(HOLD.0) * TILE + TILE / 2);
    for _ in 0..60 {
        engine.tick();
    }
    let now = body(&engine);
    assert_eq!((now.x, now.y), (start.x - 60 * speed, start.y));
    assert!(now.left_cleared);
}

#[test]
fn only_a_hold_beside_open_space_can_be_pushed_off() {
    let engine = GameEngine::new_demo_scene();
    let can = |x, y, way| {
        let at = Position::primary(x, y);
        push_off::can_push_off(engine.grids(), engine.defs(), at, way)
    };
    let (x, y) = HOLD;
    assert!(can(x, y, (-1, 0)) && can(x, y, (-1, 1)));
    assert!(!can(x, y, (1, 0)), "the hull is there");
    assert!(!can(x, y, (0, 0)), "nowhere");
    assert!(!can(x - 3, y, (-1, 0)), "nothing to push against");
    assert!(!can(70, 90, (-1, 0)), "indoors");
}

#[test]
fn without_a_suit_or_switched_off_steering_does_nothing() {
    for (suited, arm) in [(false, true), (true, false)] {
        let (mut engine, who) = pushed_off(suited);
        give(&mut engine, PlayerCommand::ToggleSuitRcs { on: arm });
        assert_eq!(
            active_drive(&engine.ecs, who, engine.defs()),
            DriveKind::None
        );
        let before = body(&engine);
        give(&mut engine, steer(1, 1, 1));
        let now = body(&engine);
        let motion = |b: Drifting| (b.vx, b.vy, b.ang_vel, b.heading_angle);
        assert_eq!(motion(now), motion(before), "suited {suited}, arm {arm}");
    }
}

#[test]
fn the_thrusters_bring_them_back_for_a_lot_of_gas() {
    let (mut engine, who) = pushed_off(true);
    let gas = |e: &GameEngine| dressed(&e.ecs, who).tank.expect("a tank").1.total();
    give(&mut engine, PlayerCommand::ToggleSuitRcs { on: true });
    let before = gas(&engine);
    // Heading up the screen, the hull is to their right.
    for _ in 0..12 {
        give(&mut engine, steer(0, 1, 0));
    }
    let def = engine.defs().spacewalk;
    let used = before - gas(&engine);
    assert!(used >= 12 * u64::from(def.rcs_gas_cost), "{used}");
    assert_eq!(body(&engine).vx, 12 * def.rcs_impulse - def.push_off_speed);
    let at = caught(&mut engine, 100);
    assert_eq!(at, Position::primary(HOLD.0, HOLD.1));
}

#[test]
fn an_empty_tank_burns_nothing() {
    use crate::game::medical::gear::take_breath;
    let (mut engine, who) = pushed_off(true);
    give(&mut engine, PlayerCommand::ToggleSuitRcs { on: true });
    let (tank, gas) = dressed(&engine.ecs, who).tank.unwrap();
    take_breath(&mut engine.ecs, tank, gas.total() as u32 - 100);
    let before = body(&engine);
    give(&mut engine, steer(1, 0, 0));
    assert_eq!(body(&engine).vy, before.vy);
    assert!(dressed(&engine.ecs, who).tank.is_some(), "they breathe on");
}

#[test]
fn turning_costs_to_start_and_stop_and_thrust_goes_where_they_head() {
    let (mut engine, who) = pushed_off(true);
    give(&mut engine, PlayerCommand::ToggleSuitRcs { on: true });
    let gas = |e: &GameEngine| dressed(&e.ecs, who).tank.unwrap().1.total();
    let def = engine.defs().spacewalk;
    let before = gas(&engine);
    for turn in [1, 1, 1, 0] {
        give(&mut engine, steer(0, 0, turn));
    }
    let burnt = (before - gas(&engine)) / u64::from(def.rcs_gas_cost);
    assert_eq!(burnt, 2);
    let now = body(&engine);
    let turned = now.heading_angle.wrapping_sub(now.camera_angle);
    assert_eq!((turned, now.ang_vel), (3 * def.rcs_turn_rate as u16, 0));
    let mut east = now;
    east.heading_angle = 0x4000;
    engine.ecs.entity_mut(who).insert(east);
    give(&mut engine, steer(1, 0, 0));
    assert_eq!(
        (body(&engine).vx, body(&engine).vy),
        (now.vx + def.rcs_impulse, now.vy)
    );
}

#[test]
fn no_speed_takes_them_through_a_hull() {
    for (from, v) in [
        ((-20, 80), (12, 0)),
        ((70, 200), (3, -31)),
        ((-9, 60), (50, 7)),
    ] {
        let mut engine = GameEngine::new_demo_scene();
        let who = engine.player().unwrap();
        adrift_at(&mut engine, who, from, (v.0 * TILE, v.1 * TILE));
        caught(&mut engine, 40);
    }
}

#[test]
fn a_ship_that_flies_over_them_in_one_tick_catches_them() {
    let mut engine = undocked();
    let who = engine.player().unwrap();
    let was = engine.grids().get(SHIP).unwrap().transform;
    let (x, y) = was.to_parent(5 * TILE, -6 * TILE);
    adrift_at(&mut engine, who, (x / TILE, y / TILE), (0, 0));
    engine.tick();
    let mut them = body(&engine);
    let at = (them.x, them.y);
    let ship = engine.grids_mut().get_mut(SHIP).unwrap();
    // From below them to wholly above.
    ship.transform.y -= 60 * TILE;
    let met = catching::along(engine.defs(), engine.grids(), &mut them, at, at);
    assert!(matches!(met, Some(catching::Met::Hold(p)) if p.grid == SHIP));
}

#[test]
fn off_a_flying_ship_they_keep_its_speed_and_it_does_not_catch_them_again() {
    let mut engine = undocked();
    let (hx, hy) = SHUTTLE_HELM;
    let pilot = station_crew(&engine)[0];
    let who = engine.player().unwrap();
    engine
        .ecs
        .entity_mut(pilot)
        .insert((Position::new(SHIP, hx, hy + 1, 0), Heading::N));
    engine.set_player(pilot);
    act(&mut engine, PlayerCommand::Interact);
    let helm = PlayerCommand::Helm {
        forward: 1,
        strafe: 0,
        turn: 0,
    };
    act(&mut engine, helm);
    let map = &engine.grids().get(SHIP).unwrap().level(0).unwrap().tile_map;
    let y = map.height() / 2;
    let x = (0..map.width())
        .rev()
        .find(|&x| holds(engine.defs(), map, x, y) && map.tile(x, y) == Some(TileKind::Space));
    let hold = Position::new(SHIP, x.expect("a side to hold"), y, 0);
    engine.ecs.entity_mut(who).insert(hold);
    engine.enqueue_for(who, PlayerCommand::PushOff { dx: 1, dy: 0 });
    engine.tick();
    let ship = engine.grids().get(SHIP).unwrap().velocity;
    assert_ne!((ship.x, ship.y), (0, 0), "it flies");
    let left = *engine.ecs.get::<Drifting>(who).expect("adrift");
    let speed = engine.defs().spacewalk.push_off_speed;
    assert_eq!((left.vx, left.vy), (ship.x + speed, ship.y));
    for _ in 0..40 {
        engine.tick();
    }
    assert!(engine.ecs.get::<Drifting>(who).is_some());
}

#[test]
fn the_hull_they_left_waits_and_then_catches_them() {
    let (mut engine, who) = pushed_off(false);
    // Hardly moving, they never get clear of it.
    let mut slow = body(&engine);
    slow.vx = -10;
    engine.ecs.entity_mut(who).insert(slow);
    let wait = usize::from(engine.defs().spacewalk.regrab_cooldown_ticks);
    for _ in 1..wait {
        engine.tick();
        assert!(engine.player_position().is_none());
    }
    engine.tick();
    let here = Position::primary(HOLD.0, HOLD.1);
    assert_eq!(engine.player_position(), Some(here));
}

#[test]
fn from_one_hull_they_reach_another() {
    let mut engine = undocked();
    let who = engine.player().unwrap();
    let ship = engine.grids().get(SHIP).unwrap().transform;
    // Off to the ship's right, drifting back at it.
    let (x, y) = ship.to_parent(40 * TILE, 8 * TILE);
    adrift_at(&mut engine, who, (x / TILE, y / TILE), (-9830, 0));
    assert_eq!(caught(&mut engine, 400).grid, SHIP);
}

#[test]
fn space_hurts_the_unsuited_adrift() {
    let health = |suited: bool| {
        let (mut engine, who) = pushed_off(suited);
        for _ in 0..100 {
            engine.tick();
        }
        let body = engine.ecs.get::<Body>(who).unwrap();
        body.health(&engine.defs().medical)
    };
    let (bare, suited) = (health(false), health(true));
    assert!(suited > bare, "suited {suited}, bare {bare}");
}

#[test]
fn the_edge_of_the_sector_stops_them_but_pulls_nobody_back() {
    let mut engine = GameEngine::new_demo_scene();
    let who = engine.player().unwrap();
    let edge = engine.defs().spacewalk.sector_edge_tiles;
    adrift_at(&mut engine, who, (-edge + 2, 80), (-TILE, 100));
    for _ in 0..5 {
        engine.tick();
    }
    let at = body(&engine);
    assert_eq!((at.x, at.vx, at.vy), (-edge * TILE, 0, 0));
    adrift_at(&mut engine, who, (-edge - 50, 80), (100, 0));
    engine.tick();
    let start = (-edge - 50) * TILE + TILE / 2;
    assert_eq!(body(&engine).x, start + 100);
}

#[test]
fn saved_adrift_they_drift_on_the_same() {
    let (mut engine, _) = pushed_off(true);
    give(&mut engine, PlayerCommand::ToggleSuitRcs { on: true });
    give(&mut engine, steer(1, 0, 1));
    let state = engine.sim_state();
    let mut loaded = GameEngine::from_sim_state(&state).expect("loads");
    assert_eq!(body(&loaded), body(&engine));
    for _ in 0..50 {
        engine.tick();
        loaded.tick();
    }
    assert_eq!(body(&loaded), body(&engine));
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

#[test]
fn a_save_with_an_impossible_drift_is_refused() {
    let (engine, _) = pushed_off(false);
    let state = engine.sim_state();
    let refused = |change: fn(&mut Drifting)| {
        let mut state = state.clone();
        let all = state.entities.iter_mut().flat_map(|e| &mut e.components);
        for record in all {
            if let ComponentRecord::Drifting(body) = record {
                change(body);
            }
        }
        GameEngine::from_sim_state(&state).is_err()
    };
    assert!(!refused(|_| {}));
    assert!(refused(|b| b.sector = SectorId(9999)));
    assert!(refused(|b| b.x = i64::MAX));
    assert!(refused(|b| b.vy = i64::MIN));
    let mut both = state.clone();
    let them = both.entities.iter_mut().find(|e| {
        let mut all = e.components.iter();
        all.any(|c| matches!(c, ComponentRecord::Drifting(_)))
    });
    let at = ComponentRecord::Position((0, 70, 90, 0));
    them.unwrap().components.insert(0, at);
    assert!(GameEngine::from_sim_state(&both).is_err(), "two places");
}

#[test]
fn crew_let_go_of_adrift_drift_on_and_find_their_way_once_caught() {
    let mut engine = GameEngine::new_demo_scene();
    let who = station_crew(&engine)[0];
    engine.set_player(who);
    engine
        .ecs
        .entity_mut(who)
        .insert(Position::primary(HOLD.0, HOLD.1));
    suit_up(&mut engine, who);
    give(&mut engine, PlayerCommand::PushOff { dx: -1, dy: 0 });
    let view = engine.view_grid().id;
    engine.release_player();
    assert_eq!(engine.view_grid().id, view, "the view stays");
    for _ in 0..40 {
        engine.tick();
    }
    let mut back = *engine.ecs.get::<Drifting>(who).expect("adrift");
    back.vx = 9830;
    engine.ecs.entity_mut(who).insert(back);
    for _ in 0..100 {
        engine.tick();
    }
    assert!(engine.ecs.get::<Drifting>(who).is_none());
    assert!(engine.ecs.get::<Path>(who).is_some(), "they can walk");
    assert!(engine.ecs.get::<Position>(who).is_some());
}

#[test]
fn whoever_drifts_is_seen_and_can_be_picked() {
    let (mut engine, who) = pushed_off(false);
    for _ in 0..30 {
        engine.tick();
    }
    let at = body(&engine);
    assert_eq!(engine.view_grid().id, crate::game::GridId(0));
    let there = engine.person_at_point(at.x, at.y);
    assert_eq!(there.map(|p| p.who), Some(who));
    assert_eq!(engine.adrift_in_view().len(), 1);
    // Between ticks they are drawn on their way.
    let half = at.pose(32768).to_parent(TILE / 2, TILE / 2);
    assert_eq!(half, (at.x - at.vx / 2, at.y));
}

#[test]
fn adrift_is_as_bad_as_a_space_tile_and_a_sealed_suit_opens_its_tank() {
    use crate::game::medical::exposure::{exposure, exposure_at};
    for suited in [false, true] {
        let mut engine = GameEngine::new_demo_scene();
        let who = engine.player().unwrap();
        let hold = Position::primary(HOLD.0, HOLD.1);
        engine.ecs.entity_mut(who).insert(hold);
        if suited {
            suit_up(&mut engine, who);
        }
        assert!(!engine.ecs.get::<Body>(who).unwrap().internals);
        give(&mut engine, PlayerCommand::PushOff { dx: -1, dy: 0 });
        let body = engine.ecs.get::<Body>(who).unwrap().clone();
        assert_eq!(body.internals, suited, "opened by itself");
        let (world, grids) = (&engine.ecs, engine.grids());
        let adrift = exposure(world, grids, who, &body);
        assert_eq!(adrift, exposure_at(world, grids, who, &body, hold));
        assert_eq!(adrift.vacuum, !suited);
        assert_eq!(adrift.breath_ok, suited);
        assert_eq!(adrift.from_tank.is_some(), suited);
    }
}

#[test]
fn a_bullet_hits_someone_adrift_in_its_way_and_misses_beside_them() {
    use crate::game::guns::{fire, ShotEnd, Weapon};
    let hits = |aside: i64| {
        let mut engine = GameEngine::new_demo_scene();
        let who = engine.player().unwrap();
        let (x, y) = (i64::from(HOLD.0), i64::from(HOLD.1));
        adrift_at(&mut engine, who, (x - 8, y + aside), (-2000, 0));
        let from = Position::primary(HOLD.0, HOLD.1);
        crate::game::schedule::with_grids(&mut engine.ecs, |world, grids| {
            let defs = world.resource::<Defs>();
            let pistol = (Weapon::Gun(85), 0);
            let shot = fire::leaving(defs, grids, pistol, from, (-8 * TILE, 0), 0);
            fire::let_fly(world, grids, shot.unwrap());
        });
        (0..10).any(|_| {
            let hit = |t: &crate::game::guns::ShotTrace| t.end == Some(ShotEnd::Adrift);
            let now = engine.shot_traces().iter().any(hit);
            engine.tick();
            now
        })
    };
    assert!(hits(0));
    assert!(!hits(3));
}
