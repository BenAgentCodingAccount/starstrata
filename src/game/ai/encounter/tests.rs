//! Tests of what the player's people do about an enemy.

use super::*;
use crate::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
use crate::game::atmosphere::Atmosphere;
use crate::game::defs::Trait;
use crate::game::equipment::Equipment;
use crate::game::medical::BloodType;
use crate::game::test_support::*;
use crate::game::traits::Traits;
use crate::game::world::{Item, MoveSpeed, TileKind, TileMap};
use crate::game::GameEngine;

const PISTOL: u16 = 85;

/// Two rooms of 20 by 10 side by side, a doorway between them at `(20, 5)`,
/// nobody possessed.
fn rooms() -> GameEngine {
    let mut map = TileMap::filled(41, 12, TileKind::Floor);
    for x in 0..41 {
        map.set_tile(x, 0, TileKind::Wall).unwrap();
        map.set_tile(x, 11, TileKind::Wall).unwrap();
    }
    for y in 0..12 {
        for x in [0, 20, 40] {
            if (x, y) != (20, 5) {
                map.set_tile(x, y, TileKind::Wall).unwrap();
            }
        }
    }
    let mut engine = GameEngine::new(map);
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    engine
}

fn crew(engine: &mut GameEngine, x: u16, y: u16, combat: u8) -> Entity {
    spawn_crew_at(engine, x, y);
    let who = crew_entity_at(engine, x, y).unwrap();
    let mut skills = Skills([0; crate::game::defs::SKILL_COUNT]);
    skills.0[Skill::Combat as usize] = combat;
    engine.ecs.entity_mut(who).insert((
        Equipment::default(),
        Body::whole(BloodType::default()),
        skills,
        MoveSpeed { ticks_per_step: 2 },
    ));
    who
}

/// A raider who stands still, unarmed.
fn raider(engine: &mut GameEngine, x: u16, y: u16) -> Entity {
    let who = spawn_raider(&mut engine.ecs, Position::primary(x, y), RAIDER_FACTION);
    engine.ecs.entity_mut(who).insert((
        Equipment::default(),
        MoveSpeed {
            ticks_per_step: 60_000,
        },
    ));
    who
}

fn lay(engine: &mut GameEngine, kind: u16, count: u16, x: u16, y: u16) -> Entity {
    let item: Item = engine.defs().new_item(kind, count);
    engine.spawn_with_id((item, Position::primary(x, y)))
}

fn at(engine: &GameEngine, who: Entity) -> Position {
    *engine.ecs.get::<Position>(who).unwrap()
}

fn encounter(engine: &GameEngine, who: Entity) -> &Encounter {
    engine.ecs.get::<Encounter>(who).expect("an encounter")
}

fn set_reaction(engine: &mut GameEngine, who: Entity, to: Reaction) {
    engine.ecs.get_mut::<Encounter>(who).unwrap().reaction = to;
}

fn in_view(engine: &GameEngine, foe: Entity, who: Entity) -> bool {
    let range = engine.defs().handling.ai.sight_tiles;
    let (foe, who) = (at(engine, foe), at(engine, who));
    sees(engine.defs(), engine.grids(), foe, who, range)
}

#[test]
fn work_in_an_enemys_view_does_not_have_crew_run_in_and_out_of_it() {
    let mut engine = rooms();
    // Loose metal to tidy up by the raider, and someone to do it.
    for y in 2..9 {
        lay(&mut engine, 1, 5, 30, y);
    }
    let foe = raider(&mut engine, 36, 5);
    let who = crew(&mut engine, 24, 5, 0);
    engine.tick();
    engine.tick();
    set_reaction(&mut engine, who, Reaction::BackOff);
    let mut crossings = 0;
    let mut before = in_view(&engine, foe, who);
    assert!(before);
    for _ in 0..500 {
        engine.tick();
        let after = in_view(&engine, foe, who);
        crossings += u32::from(after != before);
        before = after;
    }
    assert_eq!((crossings, before), (1, false), "out of sight, and stays");
}

#[test]
fn a_shout_reaches_those_near_and_no_further() {
    let mut engine = rooms();
    raider(&mut engine, 36, 5);
    let sees_it = crew(&mut engine, 24, 5, 0);
    let near = crew(&mut engine, 17, 9, 0);
    let far = crew(&mut engine, 5, 2, 0);
    engine.tick();
    assert!(engine.ecs.get::<Encounter>(sees_it).is_some());
    assert!(engine.ecs.get::<Encounter>(near).is_some());
    assert!(engine.ecs.get::<Encounter>(far).is_none());
}

#[test]
fn a_trained_fighter_arms_looks_for_the_enemy_and_puts_the_arms_away_long_after() {
    let mut engine = rooms();
    let gun = lay(&mut engine, PISTOL, 1, 4, 4);
    let feed = engine
        .defs()
        .item(PISTOL)
        .unwrap()
        .gun
        .as_ref()
        .unwrap()
        .feed;
    let crate::game::defs::GunFeed::Clip { item: clip } = feed else {
        panic!("a pistol takes magazines");
    };
    let clip = lay(&mut engine, clip, 1, 5, 4);
    engine
        .ecs
        .entity_mut(clip)
        .insert(crate::game::guns::Rounds(15));
    let _ = gun;
    // Behind the door wall, out of sight of where they arm.
    let foe = raider(&mut engine, 30, 9);
    let who = crew(&mut engine, 22, 9, 3);
    engine.tick();
    assert_eq!(encounter(&engine, who).reaction, Reaction::Fight);
    let mut armed = false;
    for _ in 0..600 {
        engine.tick();
        armed |= is_armed(&engine.ecs, who);
        if engine.ecs.get::<Body>(foe).unwrap().dead || is_downed(&engine.ecs, foe) {
            break;
        }
    }
    assert!(armed, "got a gun: {:?}", engine.ecs.get::<UnderArms>(who));
    assert!(is_downed(&engine.ecs, foe), "went back and shot it");
    engine.tick();
    assert_eq!(encounter(&engine, who).search, Search::Over);
    let quiet = engine.defs().morale.times.armed as u32;
    for _ in 0..quiet - 100 {
        engine.tick();
    }
    assert!(is_armed(&engine.ecs, who), "armed a while longer");
    for _ in 0..600 {
        engine.tick();
    }
    assert!(!is_armed(&engine.ecs, who), "and then not");
    assert!(engine.ecs.get::<Encounter>(who).is_none());
}

#[test]
fn an_enemy_out_of_sight_is_waited_for_then_looked_for_in_turn() {
    let mut engine = rooms();
    let foe = raider(&mut engine, 30, 5);
    let (a, b) = (crew(&mut engine, 24, 4, 3), crew(&mut engine, 24, 6, 3));
    for who in [a, b] {
        let gun = engine.defs().new_item(PISTOL, 1);
        let gun = engine.spawn_with_id(gun);
        let mut has = Equipment::default();
        has.set(crate::game::equipment::EquipSlot::LeftHand, Some(gun));
        engine.ecs.entity_mut(who).insert(has);
    }
    engine.tick();
    // Gone into the other room's far corner, behind the wall.
    engine.ecs.entity_mut(foe).insert(Position::primary(2, 1));
    engine.tick();
    assert!(matches!(encounter(&engine, a).search, Search::Hold(_)));
    let hold = engine.defs().morale.times.hold as u32;
    for _ in 0..hold {
        engine.tick();
    }
    let mut found = false;
    for _ in 0..600 {
        engine.tick();
        let stops: Vec<Position> = [a, b]
            .iter()
            .flat_map(|&w| encounter(&engine, w).looked.clone())
            .collect();
        let mut once = stops.clone();
        once.sort_unstable_by_key(|p| (p.x, p.y));
        once.dedup();
        assert_eq!(once.len(), stops.len(), "nobody looks where another has");
        found |= in_view(&engine, foe, a) || in_view(&engine, foe, b);
        if found {
            break;
        }
    }
    assert!(found);
}

/// How many of 400 untrained people fight, back off and panic.
fn tally(change: impl Fn(&mut GameEngine, Entity)) -> [u32; 3] {
    let mut engine = rooms();
    let foe = raider(&mut engine, 30, 5);
    let who = crew(&mut engine, 24, 5, 0);
    change(&mut engine, who);
    let mut out = [0; 3];
    let fighters = crate::game::ai::foes::everyone(&engine.ecs);
    let of = |who: Entity| *fighters.iter().find(|f| f.who == who).unwrap();
    for _ in 0..400 {
        out[make_up_mind(&mut engine.ecs, &fighters, &of(who), &of(foe)) as usize] += 1;
    }
    out
}

#[test]
fn most_back_off_some_fight_some_panic_by_their_nature_and_numbers() {
    let [fight, back_off, panic] = tally(|_, _| {});
    assert!((60..=100).contains(&fight), "{fight}");
    assert!((40..=80).contains(&panic), "{panic}");
    assert!(back_off > 220, "{back_off}");
    let brave = |t: Trait| {
        move |e: &mut GameEngine, who| {
            e.ecs.entity_mut(who).insert(Traits(vec![t]));
        }
    };
    assert!(tally(brave(Trait::Brave))[0] > 160);
    let coward = tally(brave(Trait::Cowardly));
    assert!(coward[0] < 20 && coward[2] > 90, "{coward:?}");
    let many = tally(|e, _| {
        crew(e, 24, 3, 0);
        crew(e, 24, 7, 0);
    });
    assert!(many[0] > 200, "three to one: {many:?}");
}

#[test]
fn most_of_the_badly_hurt_fall_back_and_nobody_shoots_the_fallen() {
    let mut stayed = 0;
    for seed in 0..60 {
        let mut engine = rooms();
        engine
            .ecs
            .insert_resource(crate::game::rng::SimRng::new(seed));
        let foe = raider(&mut engine, 30, 5);
        let who = crew(&mut engine, 24, 5, 3);
        let gun = engine.defs().new_item(PISTOL, 1);
        let gun = engine.spawn_with_id(gun);
        let mut has = Equipment::default();
        has.set(crate::game::equipment::EquipSlot::LeftHand, Some(gun));
        engine.ecs.entity_mut(who).insert(has);
        engine.tick();
        assert_eq!(encounter(&engine, who).fights_on, None, "not hurt");
        engine.ecs.get_mut::<Body>(who).unwrap().parts[0].brute = 6000;
        engine.tick();
        stayed += u32::from(encounter(&engine, who).fights_on == Some(true));
        engine.ecs.get_mut::<Body>(foe).unwrap().knocked_ticks = 1000;
        engine.ecs.entity_mut(who).remove::<Encounter>();
        engine.tick();
        assert!(engine.ecs.get::<Encounter>(who).is_none());
    }
    assert!((1..=18).contains(&stayed), "{stayed} of 60");
}
