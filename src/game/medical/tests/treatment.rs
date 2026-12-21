//! Tests of wound care, medkits and treating as a timed action.

use super::*;
use crate::game::defs::WoundCareDef;
use crate::game::medical::treatment::Treating;
use crate::game::medical::wound_care;

/// Item kinds (`items.ron`).
const BICARIDINE_PILL: u16 = 29;
const BRUISE_PACK: u16 = 49;
const GAUZE: u16 = 53;
const FIRST_AID_KIT: u16 = 54;
const TOXIN_KIT: u16 = 57;

fn care(kind: u16) -> WoundCareDef {
    Defs::builtin()
        .item(kind)
        .unwrap()
        .wound_care
        .clone()
        .unwrap()
}

fn hold(engine: &mut GameEngine, kind: u16, count: u16) -> u64 {
    let item = wear(engine, EquipSlot::LeftHand, kind);
    engine
        .ecs
        .get_mut::<crate::game::world::Item>(item)
        .unwrap()
        .stack_count = count;
    engine.ecs.get::<PersistId>(item).unwrap().0
}

fn hurt(engine: &mut GameEngine, part: BodyPart, amount: u16) {
    engine.enqueue(PlayerCommand::DebugHurt {
        kind: DamageKind::Brute,
        part: Some(part),
        amount,
    });
    engine.tick();
}

fn treat(engine: &mut GameEngine, item: u64, part: BodyPart) {
    engine.enqueue(PlayerCommand::Treat {
        item,
        part,
        patient: None,
    });
    engine.tick();
}

#[test]
fn wound_care_goes_where_aimed_if_needed_else_to_the_worst_part() {
    let def = def();
    let pack = care(BRUISE_PACK);
    let mut body = Body::default();
    assert_eq!(wound_care::part_for(&pack, &body, BodyPart::Head), None);
    body.hurt(&def, DamageKind::Brute, Some(BodyPart::LeftArm), 1000);
    body.hurt(&def, DamageKind::Brute, Some(BodyPart::RightLeg), 3000);
    assert_eq!(
        wound_care::part_for(&pack, &body, BodyPart::LeftArm),
        Some(BodyPart::LeftArm)
    );
    assert_eq!(
        wound_care::part_for(&pack, &body, BodyPart::Head),
        Some(BodyPart::RightLeg)
    );
    wound_care::apply(&pack, &mut body, BodyPart::RightLeg);
    assert_eq!(body.part(BodyPart::RightLeg).brute, 1000);
    let gauze = care(GAUZE);
    assert!(
        body.bleeding[BodyPart::RightLeg.index()] > 0,
        "heavy brute bled"
    );
    body.bleeding = [0; BodyPart::COUNT];
    assert_eq!(
        wound_care::part_for(&gauze, &body, BodyPart::Head),
        None,
        "nothing bleeds"
    );
    body.bleeding[BodyPart::Chest.index()] = 5;
    assert_eq!(
        wound_care::part_for(&gauze, &body, BodyPart::Head),
        Some(BodyPart::Chest)
    );
    wound_care::apply(&gauze, &mut body, BodyPart::Chest);
    assert!(!body.is_bleeding());
}

#[test]
fn treating_yourself_takes_longer_and_then_works() {
    let mut engine = GameEngine::new_demo_scene();
    hurt(&mut engine, BodyPart::LeftArm, 3000);
    let pack = hold(&mut engine, BRUISE_PACK, 2);
    treat(&mut engine, pack, BodyPart::LeftArm);
    let player = engine.player().unwrap();
    let t = *engine.ecs.get::<Treating>(player).expect("under way");
    let def = Defs::builtin();
    let expect = u32::from(care(BRUISE_PACK).ticks) * def.medical.self_treat_permille / 1000;
    assert_eq!(u32::from(t.total), expect);
    let action = engine.player_action().expect("on the HUD");
    assert_eq!(
        action.kind,
        crate::game::PlayerActionKind::Treat(BRUISE_PACK)
    );
    let before = player_body(&engine).part(BodyPart::LeftArm).brute;
    ticks(&mut engine, u32::from(t.total) - 2);
    assert_eq!(
        player_body(&engine).part(BodyPart::LeftArm).brute,
        before,
        "not yet"
    );
    ticks(&mut engine, 3);
    assert!(engine.ecs.get::<Treating>(player).is_none());
    assert!(
        player_body(&engine).part(BodyPart::LeftArm).brute < 1500,
        "healed"
    );
    let left = engine
        .carried_list(player)
        .iter()
        .find(|r| r.id == pack)
        .map(|r| r.count);
    assert_eq!(left, Some(1), "one of the stack used");
}

#[test]
fn moving_breaks_off_a_treatment() {
    let mut engine = GameEngine::new_demo_scene();
    hurt(&mut engine, BodyPart::Chest, 3000);
    let pack = hold(&mut engine, BRUISE_PACK, 1);
    treat(&mut engine, pack, BodyPart::Chest);
    let player = engine.player().unwrap();
    assert!(engine.ecs.get::<Treating>(player).is_some());
    let at = player_pos(&engine);
    move_player(&mut engine, (at.x + 1, at.y));
    ticks(&mut engine, 2);
    assert!(engine.ecs.get::<Treating>(player).is_none());
    ticks(&mut engine, 100);
    assert!(
        player_body(&engine).part(BodyPart::Chest).brute > 2000,
        "never finished"
    );
}

#[test]
fn wound_care_on_no_wound_does_not_start() {
    let mut engine = GameEngine::new_demo_scene();
    let pack = hold(&mut engine, BRUISE_PACK, 1);
    treat(&mut engine, pack, BodyPart::Head);
    assert!(engine
        .ecs
        .get::<Treating>(engine.player().unwrap())
        .is_none());
}

#[test]
fn a_pill_is_almost_at_once() {
    let mut engine = GameEngine::new_demo_scene();
    let pills = hold(&mut engine, BICARIDINE_PILL, 1);
    treat(&mut engine, pills, BodyPart::Chest);
    ticks(&mut engine, 3);
    let body = player_body(&engine);
    let taken = body.stomach.get(Reagent::Bicaridine) + body.reagents.get(Reagent::Bicaridine);
    assert!(taken > 0);
}

#[test]
fn medkits_are_made_full_and_their_syringes_filled() {
    let mut engine = GameEngine::new_demo_scene();
    let kit = engine.ecs.resource::<Defs>().new_item(TOXIN_KIT, 1);
    let kit = crate::game::spawn_with_id(&mut engine.ecs, kit);
    crate::game::equipment::kit::fill_kit(&mut engine.ecs, kit);
    let inside = crate::game::equipment::carried::contents(&engine.ecs, kit).to_vec();
    let def = Defs::builtin().item(TOXIN_KIT).unwrap();
    assert_eq!(inside.len(), def.starts_with.len());
    let syringe = inside[1];
    let mix = crate::game::medical::medicine::contents(&engine.ecs, syringe).unwrap();
    assert_eq!(mix.get(Reagent::Dylovene), 1500);
}

#[test]
fn the_demo_storage_room_holds_a_full_first_aid_kit() {
    let mut engine = GameEngine::new_demo_scene();
    let mut query = engine.ecs.query::<(Entity, &crate::game::world::Item)>();
    let kit = query
        .iter(&engine.ecs)
        .find(|(_, i)| i.item_type_id == FIRST_AID_KIT)
        .map(|(e, _)| e)
        .expect("a first-aid kit");
    let inside = crate::game::equipment::carried::contents(&engine.ecs, kit).len();
    assert_eq!(
        inside,
        Defs::builtin()
            .item(FIRST_AID_KIT)
            .unwrap()
            .starts_with
            .len()
    );
}

#[test]
fn a_treatment_under_way_comes_back_from_a_save() {
    let mut engine = GameEngine::new_demo_scene();
    hurt(&mut engine, BodyPart::LeftLeg, 3000);
    let pack = hold(&mut engine, BRUISE_PACK, 2);
    treat(&mut engine, pack, BodyPart::LeftLeg);
    ticks(&mut engine, 5);
    let dir = tempdir().unwrap();
    let path = dir.path().join("save.ron");
    save_game(&engine, &path).unwrap();
    let mut loaded = load_game(&path).unwrap();
    let player = loaded.player().unwrap();
    assert!(loaded.ecs.get::<Treating>(player).is_some());
    ticks(&mut engine, 60);
    ticks(&mut loaded, 60);
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

/// The first crew member (by `PersistId`), and their `PersistId`.
fn a_crew_member(engine: &mut GameEngine) -> (Entity, u64) {
    let mut query = engine
        .ecs
        .query_filtered::<(Entity, &PersistId), bevy_ecs::query::With<crate::game::test_room::Crew>>();
    let mut crew: Vec<(u64, Entity)> = query.iter(&engine.ecs).map(|(e, id)| (id.0, e)).collect();
    crew.sort_unstable();
    let (id, e) = crew[0];
    (e, id)
}

/// Stand the player beside `who`, and stop `who` moving (their routine
/// would walk them off).
fn stand_beside(engine: &mut GameEngine, who: Entity) {
    let at = *engine.ecs.get::<Position>(who).unwrap();
    engine
        .ecs
        .entity_mut(who)
        .remove::<crate::game::world::Routine>();
    engine
        .ecs
        .entity_mut(who)
        .insert(crate::game::world::Path(Vec::new()));
    let player = engine.player().unwrap();
    engine
        .ecs
        .entity_mut(player)
        .insert(Position { x: at.x + 1, ..at });
}

#[test]
fn a_crew_member_beside_you_can_be_treated_faster_than_yourself() {
    let mut engine = GameEngine::new_demo_scene();
    let (crew, crew_id) = a_crew_member(&mut engine);
    stand_beside(&mut engine, crew);
    let mut body = body_of(&engine, crew);
    body.hurt(&def(), DamageKind::Brute, Some(BodyPart::RightArm), 3000);
    engine.ecs.entity_mut(crew).insert(body);
    let pack = hold(&mut engine, BRUISE_PACK, 1);
    engine.enqueue(PlayerCommand::Treat {
        item: pack,
        part: BodyPart::RightArm,
        patient: Some(crew_id),
    });
    engine.tick();
    let t = *engine
        .ecs
        .get::<Treating>(engine.player().unwrap())
        .expect("under way");
    assert_eq!(t.patient, crew_id);
    assert_eq!(
        t.total,
        care(BRUISE_PACK).ticks,
        "no slower on someone else"
    );
    ticks(&mut engine, u32::from(t.total) + 1);
    assert!(body_of(&engine, crew).part(BodyPart::RightArm).brute < 1500);
}

#[test]
fn someone_out_of_reach_cannot_be_treated() {
    let mut engine = GameEngine::new_demo_scene();
    let (crew, crew_id) = a_crew_member(&mut engine);
    let mut body = body_of(&engine, crew);
    body.hurt(&def(), DamageKind::Brute, Some(BodyPart::RightArm), 3000);
    engine.ecs.entity_mut(crew).insert(body);
    let pack = hold(&mut engine, BRUISE_PACK, 1);
    engine.enqueue(PlayerCommand::Treat {
        item: pack,
        part: BodyPart::RightArm,
        patient: Some(crew_id),
    });
    engine.tick();
    assert!(engine
        .ecs
        .get::<Treating>(engine.player().unwrap())
        .is_none());
}

#[test]
fn the_patient_moving_breaks_it_off() {
    let mut engine = GameEngine::new_demo_scene();
    let (crew, crew_id) = a_crew_member(&mut engine);
    stand_beside(&mut engine, crew);
    let mut body = body_of(&engine, crew);
    body.hurt(&def(), DamageKind::Brute, Some(BodyPart::Chest), 3000);
    engine.ecs.entity_mut(crew).insert(body);
    let pack = hold(&mut engine, BRUISE_PACK, 1);
    engine.enqueue(PlayerCommand::Treat {
        item: pack,
        part: BodyPart::Chest,
        patient: Some(crew_id),
    });
    engine.tick();
    let at = *engine.ecs.get::<Position>(crew).unwrap();
    engine
        .ecs
        .entity_mut(crew)
        .insert(Position { y: at.y + 1, ..at });
    ticks(&mut engine, 2);
    assert!(engine
        .ecs
        .get::<Treating>(engine.player().unwrap())
        .is_none());
}

#[test]
fn the_analyzer_reads_numbers_and_a_look_reads_words() {
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    let scan = engine.scan_of(player).unwrap();
    assert_eq!(scan.health, 10000);
    assert_eq!(scan.blood, scan.blood_normal);
    assert!(scan.reagents.is_empty());
    let calm = engine.injuries_of(player).unwrap();
    assert_eq!((calm.brute, calm.bleeding, calm.dead), (0, false, false));
    hurt(&mut engine, BodyPart::LeftLeg, 4000);
    let scan = engine.scan_of(player).unwrap();
    let leg = scan
        .parts
        .iter()
        .find(|p| p.part == BodyPart::LeftLeg)
        .unwrap();
    assert_eq!(leg.brute, 4000);
    assert!(leg.bleeding > 0);
    let seen = engine.injuries_of(player).unwrap();
    assert!(seen.brute > 0 && seen.bleeding);
    let id = engine.ecs.get::<PersistId>(player).unwrap().0;
    assert_eq!(engine.body_by_id(id), Some(player));
}

#[test]
fn the_first_aid_and_advanced_kits_hold_an_analyzer() {
    for kit in [FIRST_AID_KIT, 59] {
        let def = Defs::builtin().item(kit).unwrap();
        let analyzer = def
            .starts_with
            .iter()
            .any(|s| Defs::builtin().item(s.item).unwrap().scans);
        assert!(analyzer, "{}", def.name);
    }
}

#[test]
fn the_analyzer_reads_whole_organs_as_undamaged_and_hurt_ones_by_their_damage() {
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    let scan = engine.scan_of(player).unwrap();
    assert!(
        scan.organs.iter().all(|&(_, p)| p == 0),
        "{:?}",
        scan.organs
    );
    let mut body = player_body(&engine);
    let max = def().organ(Organ::Liver).max_damage;
    body.organs[Organ::Liver.index()] = max / 4;
    engine.ecs.entity_mut(player).insert(body);
    let scan = engine.scan_of(player).unwrap();
    let liver = scan
        .organs
        .iter()
        .find(|(o, _)| *o == Organ::Liver)
        .unwrap();
    assert_eq!(liver.1, 250);
}
