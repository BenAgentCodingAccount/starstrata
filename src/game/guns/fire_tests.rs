//! Firing: what a shot hits and passes, on a wide floor.

use bevy_ecs::entity::Entity;

use super::ammo::gun_load;
use super::stance::spread;
use super::tests::{hold, run};
use super::{Projectile, Stance};
use crate::game::defs::{Defs, HandlingChange, HoldChange};
use crate::game::engine::GameEngine;
use crate::game::equipment::{EquipSlot, Equipment};
use crate::game::grid::{Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::medical::{Body, BodyPart, Lying};
use crate::game::read;
use crate::game::spawn_with_id;
use crate::game::test_room::{Crew, Player};
use crate::game::world::{
    Heading, Item, PlayerCommand, Position, StepCooldown, TileKind, TileMap, TileState,
};

const PISTOL: u16 = 85;
const TASER: u16 = 86;
const DART_GUN: u16 = 87;
const DART: u16 = 91;
const CASING: u16 = 93;
/// Where the shooter stands, on a 40 by 20 floor.
const FROM: (u16, u16) = (5, 10);

/// A shooter with `gun` ready in hand that shoots dead straight.
fn range(gun: u16) -> GameEngine {
    let mut engine = GameEngine::new(TileMap::filled(40, 20, TileKind::Floor));
    let at = Position::primary(FROM.0, FROM.1);
    let player = spawn_with_id(
        &mut engine.ecs,
        (
            Player,
            at,
            Heading::S,
            Equipment::default(),
            Body::default(),
        ),
    );
    engine.set_player(player);
    let steady = HoldChange {
        spread: Some(0),
        ..HoldChange::default()
    };
    let mut defs = engine.ecs.resource_mut::<Defs>();
    for item in &mut defs.items {
        if let Some(gun) = &mut item.gun {
            let was = gun.handling;
            gun.handling = HandlingChange {
                one: HoldChange {
                    spread: steady.spread,
                    ..was.one
                },
                ready_ticks: Some(0),
                ..was
            };
        }
    }
    hold(&mut engine, EquipSlot::LeftHand, gun, 1);
    engine.tick();
    engine
}

/// Someone standing on `(x, y)`, facing south.
fn person(engine: &mut GameEngine, x: u16, y: u16) -> Entity {
    let at = Position::primary(x, y);
    spawn_with_id(&mut engine.ecs, (Crew, at, Heading::S, Body::default()))
}

/// Fire at `(x, y)` hundredths of a tile.
fn fire_at(engine: &mut GameEngine, x: i64, y: i64) {
    let (x, y) = (x * TILE / 100, y * TILE / 100);
    run(engine, PlayerCommand::Fire { x, y });
}

fn set_tile(engine: &mut GameEngine, x: u16, y: u16, kind: TileKind) {
    let mut grids = engine.ecs.resource_mut::<Grids>();
    let level = grids.primary_mut().level_mut(0).unwrap();
    level.tile_map.set_tile(x, y, kind).unwrap();
}

fn flying(engine: &GameEngine) -> usize {
    read::with::<Projectile>(&engine.ecs).count()
}

fn fly_out(engine: &mut GameEngine) {
    for _ in 0..60 {
        if flying(engine) == 0 {
            return;
        }
        engine.tick();
    }
    panic!("the shot never ended");
}

/// The brute on each part that was hit.
fn hurt(engine: &GameEngine, who: Entity) -> Vec<(BodyPart, u32)> {
    let body = engine.ecs.get::<Body>(who).unwrap();
    BodyPart::ALL
        .into_iter()
        .map(|p| (p, body.part(p).brute))
        .filter(|(_, n)| *n >= 1000)
        .collect()
}

/// Where the loose items of `kind` lie.
fn lying_items(engine: &GameEngine, kind: u16) -> Vec<(u16, u16)> {
    read::with::<Item>(&engine.ecs)
        .filter(|(_, i)| i.item_type_id == kind)
        .filter_map(|(e, _)| e.get::<Position>().map(|p| (p.x, p.y)))
        .collect()
}

#[test]
fn a_shot_flies_to_whom_it_was_aimed_at_and_hits_the_part_under_the_aim() {
    for (aim_y, part) in [
        (985, BodyPart::Head),
        (1025, BodyPart::Chest),
        (1080, BodyPart::LeftLeg),
    ] {
        let mut engine = range(PISTOL);
        let target = person(&mut engine, 15, 10);
        fire_at(&mut engine, 1555, aim_y);
        assert_eq!(flying(&engine), 1, "3 tiles a tick: on its way");
        fly_out(&mut engine);
        let hit: Vec<BodyPart> = hurt(&engine, target).iter().map(|h| h.0).collect();
        assert_eq!(hit, [part]);
    }
}

#[test]
fn a_shot_spends_a_round_drops_a_casing_kicks_and_turns_the_shooter() {
    let mut engine = range(PISTOL);
    let player = engine.player().unwrap();
    let gun = engine.ecs.get::<Equipment>(player).unwrap();
    let gun = gun.get(EquipSlot::LeftHand).unwrap();
    fire_at(&mut engine, 3000, 1050);
    let load = gun_load(&engine.ecs, gun).unwrap();
    assert_eq!((load.fed, load.chambered), (Some(11), true));
    assert_eq!(lying_items(&engine, CASING), [FROM]);
    assert_eq!(engine.ecs.get::<Heading>(player), Some(&Heading::E));
    let recoil = engine.defs().handling(PISTOL).unwrap().one.recoil;
    assert_eq!(spread(&engine.ecs, player), Some(recoil));

    // Not ready yet: nothing is spent.
    fire_at(&mut engine, 3000, 1050);
    assert_eq!(gun_load(&engine.ecs, gun).unwrap().fed, Some(11));
    let waits = engine.ecs.get::<Stance>(player).unwrap().wait;
    assert_eq!(waits, 2);
}

#[test]
fn an_empty_gun_and_the_shooters_own_tile_fire_nothing() {
    let mut engine = range(TASER);
    let player = engine.player().unwrap();
    fire_at(&mut engine, 570, 1070);
    assert_eq!(flying(&engine), 0);
    let equipment = engine.ecs.get::<Equipment>(player).unwrap();
    let gun = equipment.get(EquipSlot::LeftHand).unwrap();
    let empty = super::GunLoad {
        fed: Some(0),
        chambered: false,
    };
    engine.ecs.entity_mut(gun).insert(empty);
    fire_at(&mut engine, 1000, 1050);
    assert_eq!(flying(&engine), 0);
    assert_eq!(engine.ecs.get::<Stance>(player).unwrap().wait, 0);
}

#[test]
fn a_miss_flies_on_past_the_aim_to_whoever_is_behind() {
    let mut engine = range(PISTOL);
    let target = person(&mut engine, 20, 10);
    fire_at(&mut engine, 850, 1050);
    fly_out(&mut engine);
    assert_eq!(hurt(&engine, target).len(), 1);
}

#[test]
fn walls_windows_and_closed_doors_stop_shots_and_open_doors_and_tables_do_not() {
    for (kind, open, passes) in [
        (TileKind::Wall, false, false),
        (TileKind::Window, false, false),
        (TileKind::Door, false, false),
        (TileKind::Door, true, true),
        (TileKind::Table, false, true),
    ] {
        let mut engine = range(PISTOL);
        let target = person(&mut engine, 15, 10);
        set_tile(&mut engine, 10, 10, kind);
        if open {
            let mut grids = engine.ecs.resource_mut::<Grids>();
            let map = &mut grids.primary_mut().level_mut(0).unwrap().tile_map;
            map.set_state(10, 10, TileState::Door { open }).unwrap();
        }
        fire_at(&mut engine, 1550, 1050);
        fly_out(&mut engine);
        assert_eq!(!hurt(&engine, target).is_empty(), passes, "{kind:?} {open}");
    }
}

#[test]
fn the_fifth_pistol_shot_breaks_a_window_and_none_a_wall() {
    for (kind, shots, breaks) in [
        (TileKind::Window, 4, false),
        (TileKind::Window, 5, true),
        (TileKind::Wall, 5, false),
    ] {
        let mut engine = range(PISTOL);
        set_tile(&mut engine, 8, 10, kind);
        for _ in 0..shots {
            fire_at(&mut engine, 850, 1050);
            engine.tick();
            engine.tick();
        }
        fly_out(&mut engine);
        let grids = engine.ecs.resource::<Grids>();
        let map = &grids.primary().level(0).unwrap().tile_map;
        assert_eq!(map.tile(8, 10) != Some(kind), breaks, "{kind:?} {shots}");
    }
}

#[test]
fn someone_lying_down_is_hit_only_when_their_tile_is_the_one_aimed_at() {
    for (aim, hit) in [(2550, false), (1550, true)] {
        let mut engine = range(PISTOL);
        let target = person(&mut engine, 15, 10);
        engine.ecs.entity_mut(target).insert(Lying);
        fire_at(&mut engine, aim, 1050);
        fly_out(&mut engine);
        assert_eq!(!hurt(&engine, target).is_empty(), hit, "aimed at {aim}");
    }
}

#[test]
fn point_blank_never_misses_whatever_the_spread() {
    let mut engine = range(PISTOL);
    let player = engine.player().unwrap();
    let target = person(&mut engine, 6, 10);
    engine.ecs.get_mut::<Stance>(player).unwrap().kick = 9000;
    fire_at(&mut engine, 650, 985);
    assert_eq!(hurt(&engine, target)[0].0, BodyPart::Head);
    assert_eq!(flying(&engine), 0);
}

#[test]
fn two_taser_hits_drop_someone_and_each_holds_their_step() {
    let mut engine = range(TASER);
    let target = person(&mut engine, 8, 10);
    fire_at(&mut engine, 850, 1025);
    fly_out(&mut engine);
    let body = |e: &GameEngine| e.ecs.get::<Body>(target).unwrap().clone();
    assert!(body(&engine).stamina > 0);
    assert_eq!(body(&engine).knocked_ticks, 0);
    assert!(engine.ecs.get::<StepCooldown>(target).is_some());
    for _ in 0..10 {
        engine.tick();
    }
    fire_at(&mut engine, 850, 1025);
    fly_out(&mut engine);
    assert!(body(&engine).knocked_ticks > 0);
    assert!(hurt(&engine, target).is_empty(), "a taser leaves no wound");
}

#[test]
fn a_dart_lands_where_its_range_ends_or_at_what_it_hits() {
    let mut engine = range(DART_GUN);
    fire_at(&mut engine, 3000, 1050);
    fly_out(&mut engine);
    assert_eq!(lying_items(&engine, DART), [(15, 10)]);

    let mut engine = range(DART_GUN);
    set_tile(&mut engine, 9, 10, TileKind::Wall);
    fire_at(&mut engine, 3000, 1050);
    fly_out(&mut engine);
    assert_eq!(lying_items(&engine, DART), [(8, 10)], "before the wall");

    let mut engine = range(DART_GUN);
    let target = person(&mut engine, 9, 10);
    fire_at(&mut engine, 950, 1050);
    fly_out(&mut engine);
    assert_eq!(lying_items(&engine, DART), [(9, 10)]);
    assert!(hurt(&engine, target).is_empty());
}

#[test]
fn spread_scatters_within_its_cone_the_same_way_every_run() {
    let shoot = || {
        let mut engine = range(PISTOL);
        let player = engine.player().unwrap();
        let mut steps = Vec::new();
        for _ in 0..8 {
            let mut stance = engine.ecs.get_mut::<Stance>(player).unwrap();
            (stance.wait, stance.kick) = (0, 2000);
            fire_at(&mut engine, 3000, 1050);
            let (_, shot) = read::with::<Projectile>(&engine.ecs).last().unwrap();
            steps.push(shot.step);
        }
        steps
    };
    let steps = shoot();
    assert_eq!(steps, shoot());
    // 20 degrees either side: tan is 0.364.
    assert!(steps.iter().all(|(x, y)| y.abs() * 1000 <= x * 365));
    assert!(steps.iter().any(|(_, y)| *y != 0));
}

#[test]
fn a_shot_in_flight_survives_a_save() {
    let mut engine = range(TASER);
    let target = person(&mut engine, 11, 10);
    fire_at(&mut engine, 1150, 1025);
    assert_eq!(flying(&engine), 1);
    let mut back = GameEngine::from_sim_state(&engine.sim_state()).expect("loads");
    for _ in 0..10 {
        engine.tick();
        back.tick();
    }
    assert_eq!(back.canonical_hash(), engine.canonical_hash());
    assert!(engine.ecs.get::<Body>(target).unwrap().stamina > 0);
}

#[test]
fn aboard_a_flying_ship_a_shot_goes_as_it_does_in_a_still_one() {
    use super::fire::fire;
    use super::flight::fly;
    use crate::game::grid::GridVelocity;
    use crate::game::schedule::with_grids;
    let mut hits = Vec::new();
    for speed in [0, 2 * TILE] {
        let mut engine = range(PISTOL);
        let player = engine.player().unwrap();
        let target = person(&mut engine, 15, 10);
        let drive = |grids: &mut Grids| {
            let ship = grids.primary_mut();
            ship.velocity = GridVelocity {
                x: 0,
                y: speed,
                angle: 0,
            };
            ship.transform.y += speed;
        };
        with_grids(&mut engine.ecs, |world, grids| {
            drive(grids);
            fire(world, grids, player, (15 * TILE + TILE / 2, 10 * TILE)).unwrap();
            loop {
                let shot = read::with::<Projectile>(world).next().map(|s| s.0.id());
                let Some(shot) = shot else { break };
                drive(grids);
                fly(world, grids, shot, false);
            }
        });
        hits.push(hurt(&engine, target));
    }
    assert_eq!(hits[0].len(), 1);
    assert_eq!(hits[0], hits[1]);
}

#[test]
fn traces_tell_what_shots_did_last_tick_even_one_that_landed_at_once() {
    use super::{ShotEnd, ShotTrace};
    let mut engine = range(PISTOL);
    set_tile(&mut engine, 7, 10, TileKind::Wall);
    fire_at(&mut engine, 750, 1050);
    assert_eq!(flying(&engine), 0);
    let [trace]: [ShotTrace; 1] = engine.shot_traces().try_into().unwrap();
    assert_eq!(trace.fired, Some(Position::primary(FROM.0, FROM.1)));
    assert_eq!(trace.end, Some(ShotEnd::Tile(Position::primary(7, 10))));
    assert_eq!(trace.to.0, 7 * TILE);
    // 1.5 of the 3 tiles it flies a tick.
    assert_eq!(trace.until, 32768);
    engine.tick();
    assert!(engine.shot_traces().is_empty());
}
