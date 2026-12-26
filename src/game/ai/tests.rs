//! Tests of the combat AI: sides, who may be ordered, shooting, hiding,
//! closing in, and the same fight saved or not.

use bevy_ecs::entity::Entity;

use super::foes::sees;
use super::raiders::{spawn_raider, RAIDER_FACTION};
use super::shoot::aim;
use crate::game::atmosphere::Atmosphere;
use crate::game::defs::Who;
use crate::game::equipment::{EquipSlot, Equipment};
use crate::game::grid::{GridOwner, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::guns::ammo::gun_load;
use crate::game::guns::stance::gun_in_hand;
use crate::game::medical::{BloodType, Body};
use crate::game::test_support::*;
use crate::game::world::{Item, PlayerCommand, Position, TileKind, TileMap};
use crate::game::GameEngine;

const PISTOL: u16 = 85;

/// A 40 by 12 hall of floor with good air, walled round, nobody
/// possessed.
fn hall() -> GameEngine {
    let mut map = TileMap::filled(40, 12, TileKind::Floor);
    for x in 0..40 {
        map.set_tile(x, 0, TileKind::Wall).unwrap();
        map.set_tile(x, 11, TileKind::Wall).unwrap();
    }
    for y in 0..12 {
        map.set_tile(0, y, TileKind::Wall).unwrap();
        map.set_tile(39, y, TileKind::Wall).unwrap();
    }
    let mut engine = GameEngine::new(map);
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    engine
}

/// One of the player's crew at `(x, y)`, with a body and empty hands.
fn crew(engine: &mut GameEngine, x: u16, y: u16) -> Entity {
    spawn_crew_at(engine, x, y);
    let who = crew_entity_at(engine, x, y).unwrap();
    engine
        .ecs
        .entity_mut(who)
        .insert((Equipment::default(), Body::whole(BloodType::default())));
    who
}

/// A raider at `(x, y)`; `armed` or with nothing in hand.
fn raider(engine: &mut GameEngine, x: u16, y: u16, armed: bool) -> Entity {
    let who = spawn_raider(&mut engine.ecs, Position::primary(x, y), RAIDER_FACTION);
    if !armed {
        engine.ecs.entity_mut(who).insert(Equipment::default());
    }
    who
}

/// A loaded pistol in `who`'s active hand.
fn arm(engine: &mut GameEngine, who: Entity) -> Entity {
    let gun = engine.defs().new_item(PISTOL, 1);
    let gun = engine.spawn_with_id(gun);
    let mut equipment = engine.ecs.get::<Equipment>(who).cloned().unwrap();
    equipment.set(EquipSlot::LeftHand, Some(gun));
    engine.ecs.entity_mut(who).insert(equipment);
    gun
}

/// The rounds left in the gun in `who`'s active hand, chambered too.
fn rounds(engine: &GameEngine, who: Entity) -> u32 {
    let gun = gun_in_hand(&engine.ecs, who).unwrap();
    let load = gun_load(&engine.ecs, gun).unwrap();
    load.fed.unwrap_or(0) + u32::from(load.chambered)
}

fn at(engine: &GameEngine, who: Entity) -> Position {
    *engine.ecs.get::<Position>(who).unwrap()
}

fn ticks(engine: &mut GameEngine, n: u32) {
    for _ in 0..n {
        engine.tick();
    }
}

/// A wall down column `x`, but for the rows `gaps`.
fn wall_down(engine: &mut GameEngine, x: u16, gaps: &[u16]) {
    let map = &mut engine.base_level_mut().tile_map;
    for y in 1..11 {
        if !gaps.contains(&y) {
            map.set_tile(x, y, TileKind::Wall).unwrap();
        }
    }
}

#[test]
fn sides_fight_when_either_is_a_faction_and_they_differ() {
    use GridOwner::*;
    assert!(Player.is_hostile_to(Faction(1)));
    assert!(Faction(1).is_hostile_to(Faction(2)));
    assert!(Neutral.is_hostile_to(Faction(1)));
    assert!(!Faction(1).is_hostile_to(Faction(1)));
    assert!(!Player.is_hostile_to(Neutral));
    assert!(!Player.is_hostile_to(Player));
}

#[test]
fn a_raider_wears_the_raiders_outfit_which_protects_from_nothing() {
    let mut engine = hall();
    let who = raider(&mut engine, 5, 5, true);
    let outfit = engine.defs().outfit(Who::Hostile, None).unwrap().clone();
    assert!(!outfit.worn.is_empty());
    let equipment = engine.ecs.get::<Equipment>(who).unwrap();
    for worn in &outfit.worn {
        let item = equipment.get(worn.slot).expect("it is worn");
        assert_eq!(
            engine.ecs.get::<Item>(item).unwrap().item_type_id,
            worn.item
        );
        assert_eq!(engine.defs().item(worn.item).unwrap().armor, None);
    }
    assert!(gun_in_hand(&engine.ecs, who).is_some(), "and is armed");
}

#[test]
fn only_the_players_living_people_take_orders_or_can_be_possessed() {
    let mut engine = hall();
    let ours = crew(&mut engine, 5, 5);
    let theirs = raider(&mut engine, 20, 5, true);
    engine.tick();
    assert!(engine.can_command(ours));
    assert!(!engine.can_command(theirs), "a raider takes no orders");
    engine.set_player(theirs);
    assert_eq!(engine.player(), None, "nor is possessed");
    engine.set_player(ours);
    assert_eq!(engine.player(), Some(ours));
    assert_eq!(engine.first_person(), Some(ours));
}

#[test]
fn a_raider_shoots_someone_it_sees_and_not_through_a_wall() {
    let mut engine = hall();
    let target = crew(&mut engine, 18, 5);
    let shooter = raider(&mut engine, 6, 5, true);
    let full = rounds(&engine, shooter);
    ticks(&mut engine, 20);
    assert!(rounds(&engine, shooter) < full, "it fired");
    assert!(engine.ecs.get::<Body>(target).is_some());

    // Behind a wall with no way round, nobody is seen and nobody shot at.
    let mut engine = hall();
    crew(&mut engine, 18, 5);
    let shooter = raider(&mut engine, 6, 5, true);
    wall_down(&mut engine, 12, &[]);
    ticks(&mut engine, 60);
    assert_eq!(rounds(&engine, shooter), full);
}

#[test]
fn unarmed_crew_get_out_of_a_raiders_sight() {
    let mut engine = hall();
    // A partition at x 20 with a doorway at the top.
    wall_down(&mut engine, 20, &[1]);
    let who = crew(&mut engine, 18, 8);
    let enemy = raider(&mut engine, 6, 8, false);
    let defs = engine.defs().clone();
    let range = defs.handling.ai.sight_tiles;
    let seen = |e: &GameEngine| sees(&defs, e.grids(), at(e, enemy), at(e, who), range);
    assert!(seen(&engine));
    let mut hid = false;
    for _ in 0..120 {
        engine.tick();
        if !seen(&engine) {
            hid = true;
            break;
        }
    }
    assert!(hid, "still in sight at {:?}", at(&engine, who));
    assert!(at(&engine, who).x > 20, "through the doorway");
}

#[test]
fn armed_crew_shoot_back_and_the_ai_aims_off_by_up_to_its_error() {
    let mut engine = hall();
    let who = crew(&mut engine, 18, 5);
    arm(&mut engine, who);
    raider(&mut engine, 6, 5, false);
    let full = rounds(&engine, who);
    ticks(&mut engine, 20);
    assert!(rounds(&engine, who) < full, "returned fire");

    // The AI's aim: off the target's middle by up to its error.
    let error = engine.defs().handling.ai.aim_error;
    let (from, to) = (Position::primary(5, 5), Position::primary(25, 5));
    let middle = (25 * TILE + TILE / 2, 5 * TILE + TILE / 2);
    let mut widest = 0.0f64;
    for _ in 0..200 {
        let (x, y) = aim(&mut engine.ecs, from, to, error);
        let (dx, dy) = ((x - (5 * TILE + TILE / 2)) as f64, (y - middle.1) as f64);
        widest = widest.max(dy.atan2(dx).abs().to_degrees());
        assert!((x - middle.0).abs() < TILE, "about as far away");
    }
    let most = f64::from(error) / 100.0;
    assert!(widest > most / 4.0, "it does miss the middle: {widest}");
    assert!(widest <= most + 0.05, "{widest} > {most}");
}

#[test]
fn the_possessed_shoot_as_the_player_aims_and_faster_than_the_ai() {
    // The AI shoots at most once in `shot_every` ticks.
    let mut engine = hall();
    let who = crew(&mut engine, 18, 5);
    arm(&mut engine, who);
    raider(&mut engine, 6, 5, false);
    let full = rounds(&engine, who);
    ticks(&mut engine, 24);
    let by_ai = full - rounds(&engine, who);
    let every = u32::from(engine.defs().handling.ai.shot_every);
    assert!(by_ai <= 24 / every + 1, "{by_ai} shots");

    // Possessed, the AI never shoots for them; the player shoots as fast
    // as the gun allows.
    let mut engine = hall();
    let who = crew(&mut engine, 18, 5);
    arm(&mut engine, who);
    let enemy = raider(&mut engine, 6, 5, false);
    engine.set_player(who);
    ticks(&mut engine, 12);
    assert_eq!(
        rounds(&engine, who),
        full,
        "the AI leaves the possessed alone"
    );
    let aim_at = at(&engine, enemy);
    let (x, y) = (
        i64::from(aim_at.x) * TILE + TILE / 2,
        i64::from(aim_at.y) * TILE + TILE / 2,
    );
    for _ in 0..24 {
        engine.enqueue(PlayerCommand::Fire { x, y });
        engine.tick();
    }
    let by_hand = full - rounds(&engine, who);
    assert!(by_hand > by_ai, "{by_hand} by hand, {by_ai} by the AI");
}

#[test]
fn a_raider_that_sees_nobody_closes_in() {
    let mut engine = hall();
    wall_down(&mut engine, 20, &[1]);
    let who = crew(&mut engine, 30, 8);
    let enemy = raider(&mut engine, 6, 8, true);
    let start = at(&engine, enemy);
    ticks(&mut engine, 60);
    assert!(
        at(&engine, enemy).x > start.x + 5,
        "{:?}",
        at(&engine, enemy)
    );
    let _ = who;
}

#[test]
fn a_fight_goes_the_same_saved_or_not() {
    let start = || {
        let mut engine = hall();
        wall_down(&mut engine, 20, &[1]);
        let a = crew(&mut engine, 18, 8);
        arm(&mut engine, a);
        crew(&mut engine, 25, 4);
        raider(&mut engine, 6, 8, true);
        raider(&mut engine, 8, 3, true);
        engine
    };
    let (mut a, mut b) = (start(), start());
    for _ in 0..40 {
        a.tick();
        b.tick();
    }
    assert_eq!(a.canonical_hash(), b.canonical_hash());
    let mut loaded = GameEngine::from_sim_state(&a.sim_state()).unwrap();
    for _ in 0..300 {
        a.tick();
        loaded.tick();
    }
    assert_eq!(a.canonical_hash(), loaded.canonical_hash());
    let mut bodies = a.ecs.query::<&Body>();
    let hurt = bodies.iter(&a.ecs).filter(|b| b.damage() > 0).count();
    assert!(hurt > 0, "they fought");
}

/// Whether `shooter` has shot in `n` ticks.
fn shoots_within(engine: &mut GameEngine, shooter: Entity, n: u32) -> bool {
    let before = rounds(engine, shooter);
    ticks(engine, n);
    rounds(engine, shooter) < before
}

#[test]
fn nobody_shoots_through_a_friend_but_steps_aside_and_shoots() {
    let mut engine = hall();
    crew(&mut engine, 18, 5);
    let front = raider(&mut engine, 9, 5, false);
    engine
        .ecs
        .entity_mut(front)
        .insert(crate::game::world::MoveSpeed {
            ticks_per_step: 1000,
        })
        .insert(crate::game::world::StepCooldown(1000));
    let behind = raider(&mut engine, 6, 5, true);
    ticks(&mut engine, 1);
    assert_ne!(at(&engine, behind).y, 99);
    let start = at(&engine, behind);
    assert!(shoots_within(&mut engine, behind, 60), "from a clear spot");
    assert_ne!(at(&engine, behind), start, "it moved first");
    let hurt = engine.ecs.get::<Body>(front).unwrap().damage();
    assert_eq!(hurt, 0, "its friend is unhurt");
}

#[test]
fn a_line_is_risky_near_a_friend_and_only_right_through_a_bystander() {
    use super::foes::everyone;
    use super::line_of_fire::{risk, Line, Risk};
    let risk_with = |side: GridOwner, x: u16, y: u16, spread: u32| {
        let mut engine = hall();
        let other = raider(&mut engine, x, y, false);
        engine
            .ecs
            .entity_mut(other)
            .insert(crate::game::allegiance::Allegiance(side));
        let line = Line {
            shooter: 0,
            side: GridOwner::Player,
            from: Position::primary(5, 5),
            to: Position::primary(15, 5),
            spread,
        };
        risk(&engine.ecs, engine.grids(), &everyone(&engine.ecs), &line)
    };
    use GridOwner::{Neutral, Player};
    assert_eq!(risk_with(Player, 10, 5, 0), Risk::Friend, "in the line");
    assert_eq!(risk_with(Player, 5, 5, 0), Risk::Friend, "on the same tile");
    assert_eq!(risk_with(Player, 17, 5, 0), Risk::Friend, "just behind it");
    assert_eq!(risk_with(Player, 10, 6, 0), Risk::Clear, "a tile beside");
    assert_eq!(risk_with(Player, 14, 6, 800), Risk::Friend, "a wild shot");
    assert_eq!(risk_with(Player, 3, 5, 0), Risk::Clear, "behind the gun");
    assert_eq!(risk_with(Player, 25, 5, 0), Risk::Clear, "far past it");
    assert_eq!(risk_with(Neutral, 10, 5, 0), Risk::Neutral);
    assert_eq!(risk_with(Neutral, 14, 6, 800), Risk::Clear);
    assert_eq!(risk_with(RAIDER_FACTION, 10, 5, 0), Risk::Clear, "an enemy");
}

/// Shots four raiders in a row fire at someone who won't fall, over six
/// fights, and how many hit one of their own.
fn a_brawl(change: impl Fn(&mut GameEngine)) -> (u32, u32) {
    let (mut fired, mut friendly) = (0, 0);
    for row in 2..8 {
        let mut engine = hall();
        change(&mut engine);
        let target = crew(&mut engine, 30, row);
        engine.set_player(target);
        let all: Vec<Entity> = (0..4)
            .map(|i| raider(&mut engine, 4 + i, 5, true))
            .collect();
        for _ in 0..150 {
            let before: Vec<u32> = all.iter().map(|&r| rounds(&engine, r)).collect();
            engine.tick();
            for (&r, before) in all.iter().zip(before) {
                fired += before.saturating_sub(rounds(&engine, r));
                friendly += u32::from(engine.ecs.get::<Body>(r).unwrap().damage() > 0);
            }
            for &who in all.iter().chain([&target]) {
                let whole = Body::whole(BloodType::default());
                engine.ecs.entity_mut(who).insert(whole);
            }
        }
    }
    (fired, friendly)
}

#[test]
fn raiders_in_a_fight_hardly_ever_hit_each_other() {
    let (fired, friendly) = a_brawl(|_| ());
    assert!(fired > 100, "they fight: {fired} shots");
    assert!(
        friendly * 25 <= fired,
        "{friendly} of {fired} hit their own"
    );
    // Always taking the risk, as they once did, is far worse.
    let (reckless_fired, reckless) = a_brawl(|engine| {
        let ai = &mut engine
            .ecs
            .resource_mut::<crate::game::defs::Defs>()
            .handling
            .ai;
        (ai.close_tiles, ai.friend_risk_pct) = (100, 100);
    });
    eprintln!("careful {friendly}/{fired}, reckless {reckless}/{reckless_fired}");
    assert!(reckless * fired > 5 * friendly * reckless_fired);
}
