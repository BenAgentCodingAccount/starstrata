//! Drifting from end to end, through the engine's public side alone: letting
//! go of a turned, flying ship, what catches whom, the edge of the sector,
//! suit thrusters, vacuum, a raid that boards in suits, and saves of it all.

use bevy_ecs::entity::Entity;
use starstrata::game::ai::raiders::spawn_raider;
use starstrata::game::demo_scene::{SHUTTLE_HELM, STATION_MIN_X};
use starstrata::game::dock::undock;
use starstrata::game::engine::GameEngine;
use starstrata::game::equipment::{EquipSlot, Equipment, ItemPlace};
use starstrata::game::grid::{GridId, GridOwner, GridTransform, TRANSFORM_UNITS_PER_TILE as TILE};
use starstrata::game::level::{Level, Levels};
use starstrata::game::medical::exposure::{dressed, exposure};
use starstrata::game::medical::Body;
use starstrata::game::raid::{launch_by, raids, Aim, EntryMode, Stage};
use starstrata::game::schedule::with_grids;
use starstrata::game::spacewalk::drift::Drifting;
use starstrata::game::spacewalk::{can_stay, holds, is_outside, is_suited};
use starstrata::game::trig::rotate;
use starstrata::game::world::{Heading, PersistId, PlayerCommand, Position, TileKind, TileMap};

const SHUTTLE: GridId = GridId(1);
/// An eighth of a turn.
const DEG_45: u16 = 8192;
/// Holding on to the station's west side.
const HOLD: (u16, u16) = (STATION_MIN_X - 1, 80);

fn adrift(engine: &GameEngine, who: Entity) -> Drifting {
    *engine.ecs.get::<Drifting>(who).expect("adrift")
}

fn give(engine: &mut GameEngine, who: Entity, command: PlayerCommand) {
    engine.enqueue_for(who, command);
    engine.tick();
}

/// Put an EVA suit, helmet and full tank on `who`.
fn suit_up(engine: &mut GameEngine, who: Entity) {
    let suit = [
        (EquipSlot::OuterSuit, 27),
        (EquipSlot::Head, 28),
        (EquipSlot::Back, 22),
    ];
    let id = |e: &GameEngine, item| e.ecs.get::<PersistId>(item).unwrap().0;
    for (slot, kind) in suit {
        let item = engine.defs().new_item(kind, 1);
        let here = *engine.ecs.get::<Position>(who).unwrap();
        let item = engine.spawn_with_id((item, here));
        let old = engine.ecs.get::<Equipment>(who).unwrap().get(slot);
        let (item, count) = (id(engine, item), 1);
        if let Some(old) = old {
            let item = id(engine, old);
            give(engine, who, PlayerCommand::Drop { item, count });
        }
        give(engine, who, PlayerCommand::PickUp { item, count });
        let to = ItemPlace::Slot(slot);
        give(engine, who, PlayerCommand::MoveItem { item, count, to });
    }
    assert!(is_suited(&engine.ecs, who));
}

/// The demo with the player just off the station's west side, going west.
fn pushed_off(suited: bool) -> (GameEngine, Entity) {
    let mut engine = GameEngine::new_demo_scene();
    let who = engine.player().unwrap();
    if suited {
        suit_up(&mut engine, who);
    }
    let at = Position::primary(HOLD.0, HOLD.1);
    engine.ecs.entity_mut(who).insert(at);
    give(&mut engine, who, PlayerCommand::PushOff { dx: -1, dy: 0 });
    (engine, who)
}

/// Tick until `there`, `most` ticks at most; how many it took.
fn until(engine: &mut GameEngine, most: u32, mut there: impl FnMut(&GameEngine) -> bool) -> u32 {
    for t in 0..most {
        if there(engine) {
            return t;
        }
        engine.tick();
    }
    panic!("not within {most} ticks: {:?}", raids(&engine.ecs));
}

#[test]
fn off_a_turned_flying_ship_they_go_dead_straight_and_the_view_stays() {
    let mut engine = GameEngine::new_demo_scene();
    undock(engine.grids_mut(), SHUTTLE, |_| false).unwrap();
    let ship = engine.grids_mut().get_mut(SHUTTLE).unwrap();
    ship.transform = GridTransform {
        x: -200 * TILE + 777,
        y: 300 * TILE + 13,
        angle: DEG_45,
        ..ship.transform
    };
    // At the helm: the player's own crew member. Outside: the player.
    let who = engine.player().unwrap();
    let pilot = engine
        .ecs
        .query_filtered::<Entity, bevy_ecs::query::With<starstrata::game::test_room::Crew>>()
        .iter(&engine.ecs)
        .find(|&e| e != who)
        .unwrap();
    let (hx, hy) = SHUTTLE_HELM;
    let helm = Position::new(SHUTTLE, hx, hy + 1, 0);
    engine.ecs.entity_mut(pilot).insert((helm, Heading::N));
    let map = &engine
        .grids()
        .get(SHUTTLE)
        .unwrap()
        .level(0)
        .unwrap()
        .tile_map;
    let y = map.height() / 2;
    let x = (0..map.width())
        .rev()
        .find(|&x| map.tile(x, y) == Some(TileKind::Space) && holds(engine.defs(), map, x, y));
    let hold = Position::new(SHUTTLE, x.expect("a side to hold"), y, 0);
    engine.ecs.entity_mut(who).insert(hold);
    engine.set_player(pilot);
    give(&mut engine, pilot, PlayerCommand::Interact);
    let fly = |strafe, turn| PlayerCommand::Helm {
        forward: 0,
        strafe,
        turn,
    };
    give(&mut engine, pilot, fly(1, 0));
    give(&mut engine, who, PlayerCommand::PushOff { dx: 1, dy: 0 });

    let start = adrift(&engine, who);
    let hull = engine.grids().get(SHUTTLE).unwrap().velocity;
    assert!(hull.x != 0 && hull.y != 0, "it flies, aslant: {hull:?}");
    let speed = engine.defs().spacewalk.push_off_speed;
    let (px, py) = rotate(speed, 0, DEG_45);
    assert_eq!((start.vx, start.vy), (hull.x + px, hull.y + py));
    assert_eq!(start.camera_angle, DEG_45);

    // The ship stops and turns, its side away from them.
    engine.enqueue_for(pilot, fly(0, 1));
    for t in 1..=60 {
        engine.tick();
        let now = adrift(&engine, who);
        let straight = (start.x + t * start.vx, start.y + t * start.vy);
        assert_eq!((now.x, now.y), straight, "tick {t}");
        assert_eq!((now.vx, now.vy), (start.vx, start.vy));
        assert_eq!(now.camera_angle, DEG_45);
    }
    let turned = engine.grids().get(SHUTTLE).unwrap().transform.angle;
    assert_ne!(turned, DEG_45, "the ship did turn");
}

/// A map of space with a wall at `x`, 9 tiles long.
fn slab(x: u16) -> TileMap {
    let mut map = TileMap::filled(6, 15, TileKind::Space);
    for y in 3..12 {
        map.set_tile(x, y, TileKind::Wall).unwrap();
    }
    map
}

#[test]
fn the_hull_they_left_lets_them_go_and_the_one_next_to_it_catches_them_meanwhile() {
    // Walls at x 3 and, on the other grid, 6: two tiles of space between.
    let scene = |both: bool| {
        let mut engine = GameEngine::new(slab(3));
        let other = both.then(|| {
            let at = GridTransform {
                x: 5 * TILE,
                ..engine.grids().primary().transform
            };
            let levels = Levels::single(Level::new(slab(1)));
            engine.grids_mut().spawn_grid(levels, at, false)
        });
        let at = Position::primary(4, 7);
        let side = GridOwner::Player;
        let who = spawn_raider(&mut engine.ecs, at, side);
        give(&mut engine, who, PlayerCommand::PushOff { dx: 1, dy: 0 });
        (engine, who, other)
    };
    let wait = u32::from(
        starstrata::game::Defs::builtin()
            .spacewalk
            .regrab_cooldown_ticks,
    );

    let (mut engine, who, other) = scene(true);
    let (left, still) = adrift(&engine, who).left_grid.unwrap();
    assert_eq!((left, u32::from(still)), (GridId::PRIMARY, wait));
    let took = until(&mut engine, wait, |e| e.ecs.get::<Position>(who).is_some());
    assert!(took < wait, "caught within the wait, after {took}");
    let at = engine.ecs.get::<Position>(who).unwrap();
    assert_eq!(Some(at.grid), other);
    assert!(can_stay(engine.grids(), engine.defs(), *at));

    // Alone, nothing takes hold of them again.
    let (mut engine, who, _) = scene(false);
    for _ in 0..4 * wait {
        engine.tick();
        assert!(engine.ecs.get::<Position>(who).is_none());
    }
}

#[test]
fn the_edge_of_the_sector_stops_them_and_tells_them_once() {
    let (mut engine, who) = pushed_off(true);
    let edge = engine.defs().spacewalk.sector_edge_tiles * TILE;
    let mut body = adrift(&engine, who);
    body.x = -edge + 3 * body.vx.abs() - 1;
    engine.ecs.entity_mut(who).insert(body);
    engine.take_notice();
    let mut told = 0;
    for _ in 0..10 {
        engine.tick();
        let notice = engine.take_notice();
        told += u32::from(notice.is_some_and(|n| n.contains("edge of the sector")));
    }
    let now = adrift(&engine, who);
    assert_eq!((now.x, now.y), (-edge, body.y));
    assert_eq!((now.vx, now.vy), (0, 0));
    assert_eq!(told, 1);
}

#[test]
fn thrusters_need_a_suit_arming_and_gas_and_then_push_and_turn() {
    let steer = PlayerCommand::SteerDrift {
        thrust: 1,
        strafe: 0,
        turn: 1,
    };
    let motion = |b: Drifting| (b.vx, b.vy, b.ang_vel, b.heading_angle);
    let gas = |e: &GameEngine, who| dressed(&e.ecs, who).tank.map_or(0, |t| t.1.total());

    // No suit, though someone says it is armed; a suit, not armed.
    for (suited, armed) in [(false, true), (true, false)] {
        let (mut engine, who) = pushed_off(suited);
        let mut body = adrift(&engine, who);
        body.rcs_armed = armed;
        engine.ecs.entity_mut(who).insert(body);
        give(&mut engine, who, steer);
        assert_eq!(motion(adrift(&engine, who)), motion(body));
    }

    let (mut engine, who) = pushed_off(true);
    give(&mut engine, who, PlayerCommand::ToggleSuitRcs { on: true });
    let (before, full) = (adrift(&engine, who), gas(&engine, who));
    give(&mut engine, who, steer);
    let now = adrift(&engine, who);
    let def = engine.defs().spacewalk;
    assert_eq!((now.vx, now.vy), (before.vx, before.vy - def.rcs_impulse));
    assert_eq!(now.ang_vel, def.rcs_turn_rate);
    let turned = now.heading_angle.wrapping_sub(before.heading_angle);
    assert_eq!(turned, def.rcs_turn_rate as u16);
    let breath = u64::from(engine.defs().medical.breathing.breath_amount);
    let cost = u64::from(def.rcs_gas_cost);
    assert_eq!(full - gas(&engine, who), cost + breath);

    // Too little left for a burn: only breathed.
    let (tank, left) = dressed(&engine.ecs, who).tank.unwrap();
    let spare = left.total() as u32 - def.rcs_gas_cost / 2;
    starstrata::game::medical::gear::take_breath(&mut engine.ecs, tank, spare);
    let (before, some) = (adrift(&engine, who), gas(&engine, who));
    give(&mut engine, who, steer);
    let now = adrift(&engine, who);
    assert_eq!((now.vx, now.vy), (before.vx, before.vy));
    assert_eq!(some - gas(&engine, who), breath);
}

#[test]
fn without_a_suit_the_vacuum_has_them_while_they_drift() {
    let hurt = |suited: bool| {
        let (mut engine, who) = pushed_off(suited);
        let body = engine.ecs.get::<Body>(who).unwrap().clone();
        let out = exposure(&engine.ecs, engine.grids(), who, &body);
        assert_eq!((out.vacuum, out.breath_ok), (!suited, suited));
        for _ in 0..50 {
            engine.tick();
        }
        adrift(&engine, who);
        let body = engine.ecs.get::<Body>(who).unwrap();
        (body.oxy, body.health(&engine.defs().medical))
    };
    let ((bare_oxy, bare), (suited_oxy, suited)) = (hurt(false), hurt(true));
    assert!(bare_oxy > 0 && suited_oxy == 0, "{bare_oxy} {suited_oxy}");
    assert!(bare < suited, "bare {bare}, suited {suited}");
}

#[test]
fn raiders_in_suits_leave_their_craft_drift_over_and_come_aboard() {
    let mut engine = GameEngine::new_demo_scene();
    let ship = with_grids(&mut engine.ecs, |world, grids| {
        let who = (None, Aim::Kill, 3);
        launch_by(world, grids, GridId::PRIMARY, who, EntryMode::EvaBoard)
    });
    let ship = ship.expect("a way in");
    let ids = raids(&engine.ecs)[0].crew.clone();
    let mut all = engine.ecs.query::<(Entity, &PersistId)>();
    let all = all.iter(&engine.ecs).filter(|(_, id)| ids.contains(&id.0));
    let them: Vec<Entity> = all.map(|(who, _)| who).collect();
    assert_eq!(them.len(), 3);
    assert!(them.iter().all(|&w| is_suited(&engine.ecs, w)));

    // Standoff: it stops well off the hull.
    until(&mut engine, 500, |e| {
        matches!(raids(&e.ecs)[0].stage, Stage::Crossing { .. })
    });
    let parked = engine.grids().get(ship).unwrap().transform;

    // Eject and drift, straight and without thrusters.
    let is_adrift = |e: &GameEngine, w| e.ecs.get::<Drifting>(w).copied();
    until(&mut engine, 200, |e| {
        them.iter().filter(|&&w| is_adrift(e, w).is_some()).count() >= 2
    });
    let speed = engine.defs().spacewalk.push_off_speed;
    for body in them.iter().filter_map(|&w| is_adrift(&engine, w)) {
        let (vx, vy) = (body.vx as f64, body.vy as f64);
        assert!((vx.hypot(vy) - speed as f64).abs() < 4.0);
        assert!(!body.rcs_armed);
    }

    // Saved and loaded in mid-drift, it is the same game, now and later.
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).expect("loads");
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    for _ in 0..60 {
        engine.tick();
        loaded.tick();
    }
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());

    // Auto-grab, and then the raid AI takes them inside.
    until(&mut engine, 600, |e| {
        assert_eq!(e.grids().get(ship).unwrap().transform, parked);
        them.iter().any(|&w| {
            let at = e.ecs.get::<Position>(w);
            at.is_some_and(|&at| at.grid != ship && !is_outside(e.grids(), at))
        })
    });
    until(&mut engine, 900, |e| {
        raids(&e.ecs)
            .iter()
            .all(|r| matches!(r.stage, Stage::Aboard { .. } | Stage::Fetching { .. }))
    });
}

#[test]
fn a_save_in_mid_drift_is_the_same_game_after_loading() {
    let (mut engine, who) = pushed_off(true);
    give(&mut engine, who, PlayerCommand::ToggleSuitRcs { on: true });
    let steer = PlayerCommand::SteerDrift {
        thrust: 1,
        strafe: -1,
        turn: 1,
    };
    give(&mut engine, who, steer);
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).expect("loads");
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    for _ in 0..100 {
        engine.tick();
        loaded.tick();
    }
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}
