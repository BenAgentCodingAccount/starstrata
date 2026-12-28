//! Sockets: what pairs of parts come to, either side taking the same part,
//! parts by how they were made, and losing a limb.

use super::super::armor::hit_body;
use super::super::sever::Sever;
use super::*;
use crate::game::attack::Attack;
use crate::game::crafting::{self, Ware};
use crate::game::medical::surgery::parts::{lay_out, ware_part};
use crate::game::medical::{OrganDamage, OrganPart, OrganStats};
use crate::game::world::{Item, Position};

const ARM: u16 = 155;
const BIONIC_EYE: u16 = 161;
const BIONIC_ARM: u16 = 162;
const RIFLE: u16 = 106;
const SHOTGUN: u16 = 108;

fn made(works: u16) -> OrganPart {
    OrganPart {
        ware: Some(BIONIC_EYE.into()),
        grown: false,
        stats: OrganStats { works, night: 2000 },
    }
}

#[test]
fn a_second_eye_adds_a_fifth_and_a_better_one_leads() {
    let def = def();
    let mut body = Body::default();
    assert_eq!((body.abilities.sight, body.abilities.night), (1000, 1000));
    body.take_out(&def, Organ::LeftEye);
    assert_eq!((body.abilities.sight, body.abilities.night), (800, 800));
    // 80% of 1500 and 20% of 1000.
    body.install(&def, Organ::LeftEye, made(1500), 0);
    assert_eq!((body.abilities.sight, body.abilities.night), (1400, 1800));
    // Half broken it is the worse of the two.
    let half = def.organ(Organ::LeftEye).max_damage / 2;
    body.install(&def, Organ::LeftEye, made(1500), half);
    assert_eq!(body.abilities.sight, 800 + 750 / 5);
    body.take_out(&def, Organ::LeftEye);
    body.take_out(&def, Organ::RightEye);
    assert_eq!(body.abilities.sight, 0, "blind");
}

#[test]
fn wounds_wear_a_limb_down_and_healing_brings_it_back() {
    let def = def();
    let mut body = Body::default();
    let most = def.part(BodyPart::LeftLeg).max_damage;
    body.hurt(&def, DamageKind::Brute, Some(BodyPart::LeftLeg), most / 2);
    // Two fifths of the good leg, three of the one at half.
    assert_eq!(body.abilities.walk, 700);
    assert_eq!(body.abilities.work, 1000);
    body.heal(&def, DamageKind::Brute, BodyPart::LeftLeg, most);
    assert_eq!(body.abilities.walk, 1000);
}

#[test]
fn a_part_fits_left_or_right_alike() {
    let def = def();
    let (_, part) = ware_part(&GameEngine::new_demo_scene().ecs, BIONIC_ARM.into()).unwrap();
    let with = |arm| {
        let mut body = Body::default();
        body.install(&def, arm, part, 0);
        body
    };
    let (left, right) = (with(Organ::LeftArm), with(Organ::RightArm));
    assert_eq!(left.abilities, right.abilities);
    assert!(left.abilities.work > 1000);
    assert!(left.is_metal(BodyPart::LeftArm) && !left.is_metal(BodyPart::RightArm));
}

#[test]
fn metal_is_dented_but_never_bleeds_or_heals() {
    let def = def();
    let mut body = Body::default();
    body.install(&def, Organ::RightArm, made(1000), 0);
    body.hurt(&def, DamageKind::Brute, Some(BodyPart::RightArm), 6000);
    assert!(!body.is_bleeding());
    assert!(body.abilities.work < 1000);
    let dented = body.abilities;
    body.heal(&def, DamageKind::Brute, BodyPart::RightArm, 6000);
    assert_eq!(body.abilities, dented, "no bandage helps");
    body.mend(&def, Organ::RightArm);
    assert_eq!(body.abilities.work, 1000);
}

/// A `kind` made at `level` all the way down, of the `pick`th of the
/// materials that fit each slot.
fn build(engine: &mut GameEngine, kind: u16, pick: usize, level: u8) -> Ware {
    let defs = engine.defs();
    let recipe = defs.fabricator.recipes.iter().find(|r| r.output.0 == kind);
    let slots = recipe.expect("a recipe").slots.iter();
    let takes: Vec<(bool, u16)> = slots
        .map(|slot| match slot.exact() {
            Some(part) => (defs.crafting.products.iter().any(|p| p.item == part), part),
            None => {
                let fits = defs.slot_kinds(slot);
                (false, fits[pick % fits.len()])
            }
        })
        .collect();
    let mut fill: Vec<Ware> = Vec::new();
    for (made, item) in takes {
        fill.push(match made {
            true => build(engine, item, pick, level),
            false => item.into(),
        });
    }
    Ware {
        item: kind,
        variant: crafting::make(&mut engine.ecs, kind, &fill, level),
    }
}

#[test]
fn bionics_are_as_good_as_what_they_are_made_of_and_by_whom() {
    let mut engine = GameEngine::new_demo_scene();
    for kind in 157..=166 {
        let mut all: Vec<u16> = Vec::new();
        for level in [0, 5, 10] {
            for pick in 0..12 {
                let ware = build(&mut engine, kind, pick, level);
                all.push(ware_part(&engine.ecs, ware).unwrap().1.stats.works);
            }
        }
        all.sort_unstable();
        // Salvage is worse than their own, a good bionic half as good again.
        let (least, most) = match kind {
            ..=160 => (700, 860),
            _ => (980, 1520),
        };
        assert!(all[0] >= least && all[35] <= most, "{kind}: {all:?}");
        let middling = if kind <= 160 { 730..=820 } else { 1130..=1290 };
        assert!(middling.contains(&all[18]), "{kind}: {all:?}");
        // The same again is the same variant; by other hands it is not.
        let (one, same) = (
            build(&mut engine, kind, 1, 5),
            build(&mut engine, kind, 1, 5),
        );
        assert_eq!(one, same);
        assert_ne!(one.variant, build(&mut engine, kind, 1, 10).variant);
    }
}

fn hurt_arm(engine: &mut GameEngine, damage: u32) -> Entity {
    let player = engine.player().unwrap();
    let mut body = Body::default();
    body.hurt(&def(), DamageKind::Brute, Some(BodyPart::LeftArm), damage);
    engine.ecs.entity_mut(player).insert(body);
    player
}

#[test]
fn only_a_heavy_hit_on_a_ruined_limb_takes_it_off() {
    let sure = Sever {
        from: 2000,
        permille: 1000,
    };
    let hit = |damage| Attack {
        sever: Some(sure),
        ..Attack::new(damage, DamageKind::Brute)
    };
    let most = def().part(BodyPart::LeftArm).max_damage;
    let lost = |before: u32, attack: Attack| {
        let mut engine = engine_with_test_room();
        let who = hurt_arm(&mut engine, before);
        hit_body(&mut engine.ecs, who, BodyPart::LeftArm, &attack);
        body_of(&engine, who).is_missing(Organ::LeftArm)
    };
    assert!(!lost(most / 2, hit(30)), "not hurt enough yet");
    assert!(!lost(most * 7 / 10, hit(10)), "too weak a hit");
    assert!(!lost(most * 7 / 10, Attack::new(90, DamageKind::Brute)));
    assert!(lost(most * 7 / 10, hit(30)));
}

#[test]
fn a_lost_arm_falls_with_what_it_held_and_the_stump_bleeds() {
    let mut engine = engine_with_test_room();
    let most = def().part(BodyPart::LeftArm).max_damage;
    let who = hurt_arm(&mut engine, most);
    let wrench = wear(&mut engine, EquipSlot::LeftHand, 1);
    let attack = Attack {
        sever: Some(Sever {
            from: 0,
            permille: 1000,
        }),
        ..Attack::new(40, DamageKind::Brute)
    };
    hit_body(&mut engine.ecs, who, BodyPart::LeftArm, &attack);
    let here = player_pos(&engine);
    assert_eq!(engine.ecs.get::<Position>(wrench), Some(&here), "dropped");
    let arm = crate::game::read::with::<Item>(&engine.ecs)
        .find(|(_, i)| i.item_type_id == ARM)
        .map(|(e, _)| {
            (
                e.get::<Position>().copied(),
                e.get::<OrganDamage>().copied(),
            )
        });
    assert_eq!(arm, Some((Some(here), Some(OrganDamage(most)))));
    let body = body_of(&engine, who);
    assert!(body.bleeding[BodyPart::LeftArm.index()] > 0);
    // Nothing goes back into that hand.
    let mut hands = crate::game::equipment::rules::swap_hands(&mut engine.ecs, who);
    assert_eq!(hands, Err(crate::game::equipment::Refusal::NoHand));
    hands = crate::game::equipment::rules::pick_up(&mut engine.ecs, who, wrench, 1)
        .map(|_| crate::game::equipment::Hand::Right);
    let held = engine.ecs.get::<Equipment>(who).unwrap();
    assert!(hands.is_ok() && held.get(EquipSlot::LeftHand).is_none());
    assert_eq!(held.get(EquipSlot::RightHand), Some(wrench));
}

#[test]
fn no_pistol_or_machine_pistol_ever_takes_a_limb() {
    let defs = Defs::builtin();
    let severs = defs
        .items
        .iter()
        .filter(|d| d.gun.as_ref().is_some_and(|g| g.shot.severs.is_some()));
    let kinds: Vec<u16> = severs.map(|d| d.id).collect();
    assert_eq!(kinds, [RIFLE, SHOTGUN]);
}

#[test]
fn a_part_out_of_a_body_goes_back_in_as_it_was() {
    let mut engine = GameEngine::new_demo_scene();
    let eye = build(&mut engine, BIONIC_EYE, 4, 7);
    let (_, part) = ware_part(&engine.ecs, eye).unwrap();
    let at = Position::primary(2, 2);
    lay_out(&mut engine.ecs, at, Organ::RightEye, part, 70);
    let out = crate::game::read::with::<Item>(&engine.ecs)
        .find(|(_, i)| i.item_type_id == BIONIC_EYE)
        .map(|(e, i)| (Ware::of(i), e.get::<OrganDamage>().copied()));
    assert_eq!(out, Some((eye, Some(OrganDamage(70)))));
}
