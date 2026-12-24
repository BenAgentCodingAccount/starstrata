use super::*;
use crate::game::attack::Attack;
use crate::game::construction::SiteAction;
use crate::game::construction::Structure;
use crate::game::equipment::{EquipSlot, Equipment};
use crate::game::fire::burn::set_alight;
use crate::game::medical::{give_bodies, Body, BodyPart, DamageKind};
use crate::game::spawn_with_id;
use crate::game::test_support::*;
use crate::game::world::{PlayerCommand, WorkingOn};
use crate::game::GameEngine;

const VEST: u16 = 8;

fn texts(engine: &GameEngine) -> Vec<(Topic, String)> {
    let entries = engine.activity().entries.iter();
    entries.map(|e| (e.topic, e.text.clone())).collect()
}

/// The lines of `topic` that hold `part`.
fn holding(engine: &GameEngine, topic: Topic, part: &str) -> Vec<String> {
    let all = texts(engine).into_iter();
    all.filter(|(t, text)| *t == topic && text.contains(part))
        .map(|(_, text)| text)
        .collect()
}

#[test]
fn building_is_told_with_who_what_and_where() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let who = engine.player().unwrap();
    let name = engine.full_name(who);
    for text in ["Wall", "Window"] {
        build::destroyed(&mut engine.ecs, Position::primary(90, 90), text);
    }
    build::finished(
        &mut engine.ecs,
        who,
        SiteAction::Build(Structure::Wall),
        "Floor",
    );
    build::finished(&mut engine.ecs, who, SiteAction::Deconstruct, "Airlock");
    engine.tick();
    let told = holding(&engine, Topic::Construction, "");
    assert_eq!(told[0], "A Wall on Station was destroyed");
    assert_eq!(told[2], format!("{name} built a Wall on Station"));
    assert_eq!(
        told[3],
        format!("{name} deconstructed an Airlock on Station")
    );
}

#[test]
fn a_site_worked_to_its_end_is_told_once() {
    let mut engine = engine_with_test_room();
    let who = engine.player().unwrap();
    let action = SiteAction::Build(Structure::Table);
    let steel = engine.defs().new_item(4, 20);
    let steel = spawn_with_id(&mut engine.ecs, (steel,));
    let mut equipment = Equipment::default();
    equipment.set(EquipSlot::LeftHand, Some(steel));
    engine.ecs.entity_mut(who).insert(equipment);
    engine.enqueue(PlayerCommand::PlaceSite { action });
    for _ in 0..2000 {
        engine.tick();
        if engine.ecs.get::<WorkingOn>(who).is_none() {
            break;
        }
    }
    assert_eq!(
        holding(&engine, Topic::Construction, "built a Table").len(),
        1
    );
}

#[test]
fn a_hit_names_the_part_the_damage_and_the_armour() {
    let mut engine = engine_with_test_room();
    let who = engine.player().unwrap();
    give_bodies(&mut engine.ecs);
    let vest = engine.defs().new_item(VEST, 1);
    let vest = spawn_with_id(&mut engine.ecs, (vest,));
    let mut equipment = Equipment::default();
    equipment.set(EquipSlot::OuterSuit, Some(vest));
    engine.ecs.entity_mut(who).insert(equipment);
    let raider = raider(&mut engine, 7, 5);
    let id = engine
        .ecs
        .get::<crate::game::world::PersistId>(raider)
        .unwrap()
        .0;
    let gun = engine
        .defs()
        .items
        .iter()
        .find(|i| i.gun.is_some())
        .unwrap();
    let (gun, gun_name) = (gun.id, gun.name.clone());
    let shot = combat::Shot {
        weapon: crate::game::guns::Weapon::Gun(gun),
        shooter: id,
        meant: None,
        from: Position::primary(7, 5),
    };
    let attack = Attack::new(20, DamageKind::Brute);
    let part = BodyPart::Chest;
    let landed = crate::game::medical::armor::hit_body(&mut engine.ecs, who, part, &attack);
    combat::hit(&mut engine.ecs, &shot, who, part, &landed);
    activity_system(&mut engine.ecs);
    let me = engine.person_name(who);
    let them = engine.person_name(raider);
    let worn = engine.defs().item_name(VEST).to_string();
    let told = holding(&engine, Topic::Combat, "hit");
    let start = format!(
        "{them} (Raider) hit {me} (Crew) in the chest with a {gun_name}: 10 brute damage, now "
    );
    assert!(told[0].starts_with(&start), "{told:?}");
    assert!(
        told[0].ends_with(&format!("({worn} stopped 10)")),
        "{told:?}"
    );
}

/// A raider standing at `(x, y)` with a body and no gun.
fn raider(engine: &mut GameEngine, x: u16, y: u16) -> Entity {
    spawn_with_id(
        &mut engine.ecs,
        (
            Position::primary(x, y),
            Body::default(),
            crate::game::allegiance::Allegiance(GridOwner::Faction(1)),
        ),
    )
}

#[test]
fn going_down_and_dying_are_told_with_the_cause() {
    let mut engine = engine_with_test_room();
    give_bodies(&mut engine.ecs);
    let who = engine.player().unwrap();
    let def = engine.defs().medical.clone();
    engine.tick();
    let hurt = |engine: &mut GameEngine, kind, amount| {
        let mut body = engine.ecs.get_mut::<Body>(who).unwrap();
        body.hurt(&def, kind, Some(BodyPart::Chest), amount);
        body.check_death(&def);
        activity_system(&mut engine.ecs);
    };
    hurt(&mut engine, DamageKind::Stamina, 100_000);
    hurt(&mut engine, DamageKind::Oxy, 10_500);
    hurt(&mut engine, DamageKind::Oxy, 100_000);
    let told: Vec<String> = holding(&engine, Topic::Combat, "");
    assert!(told[0].ends_with("was knocked down, exhausted"), "{told:?}");
    assert!(
        told[1].contains("critical condition from suffocation"),
        "{told:?}"
    );
    assert!(told[2].ends_with("died of suffocation"), "{told:?}");
    assert_eq!(told.len(), 3);
}

#[test]
fn what_others_do_is_told_only_when_seen() {
    let mut engine = engine_with_test_room();
    give_bodies(&mut engine.ecs);
    let near = raider(&mut engine, 7, 5);
    let told = |engine: &mut GameEngine, text: &str| {
        did(&mut engine.ecs, near, Topic::Combat, text.to_string());
        activity_system(&mut engine.ecs);
        !holding(engine, Topic::Combat, text).is_empty()
    };
    assert!(told(&mut engine, "in the open"));
    // A wall between them.
    let map = &mut engine.base_level_mut().tile_map;
    for y in 1..9 {
        map.set_tile(6, y, crate::game::world::TileKind::Wall)
            .unwrap();
    }
    assert!(!told(&mut engine, "behind the wall"));
}

#[test]
fn a_fire_is_told_and_only_the_newest_entries_are_kept() {
    let mut engine = engine_with_test_room();
    let item = engine.defs().new_item(19, 1);
    let item = spawn_with_id(&mut engine.ecs, (item, Position::primary(3, 3)));
    set_alight(&mut engine.ecs, item);
    activity_system(&mut engine.ecs);
    assert_eq!(holding(&engine, Topic::Other, "caught fire").len(), 1);
    for i in 0..KEPT {
        let at = Position::primary(3, 3);
        happened(
            &mut engine.ecs,
            at,
            Topic::Other,
            Tone::Plain,
            format!("n{i}"),
        );
    }
    activity_system(&mut engine.ecs);
    let log = engine.activity();
    assert_eq!((log.entries.len(), log.written), (KEPT, KEPT as u64 + 1));
    assert_eq!(log.entries[0].text, "n0");
}

#[test]
fn a_save_keeps_the_log_and_who_is_down() {
    let mut engine = engine_with_test_room();
    give_bodies(&mut engine.ecs);
    let who = engine.player().unwrap();
    let def = engine.defs().medical.clone();
    let mut body = engine.ecs.get_mut::<Body>(who).unwrap();
    body.hurt(&def, DamageKind::Oxy, None, 10_500);
    engine.tick();
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(loaded.activity(), engine.activity());
    let before = engine.activity().written;
    assert!(before > 0);
    loaded.tick();
    assert_eq!(loaded.activity().written, before, "nothing is told twice");
}

#[test]
fn a_raid_is_told_shot_by_shot() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    engine.debug_spawn_raiders();
    for _ in 0..200 {
        engine.tick();
    }
    let hits = holding(&engine, Topic::Combat, "(Raider) hit ");
    assert!(hits
        .iter()
        .any(|t| t.contains(" in the ") && t.contains(" brute damage")));
    // Aimed at someone, or at where they had been.
    let told = holding(&engine, Topic::Combat, "(Raider) ");
    assert!(told.iter().any(|t| t.contains(": the shot ")));
}
