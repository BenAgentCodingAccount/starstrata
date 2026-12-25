//! Tests of blood: types and who can give to whom, bleeding and clotting,
//! running low, transfusions and the wrong-type reaction.

use super::*;

fn air() -> exposure::Exposure {
    exposure::Exposure {
        breath_ok: true,
        ..Default::default()
    }
}

#[test]
fn o_negative_gives_to_anyone_and_ab_positive_takes_from_anyone() {
    for t in BloodType::ALL {
        assert!(BloodType::ONeg.can_give_to(t), "O- to {t:?}");
        assert!(t.can_give_to(BloodType::ABPos), "{t:?} to AB+");
        assert!(t.can_give_to(t), "{t:?} to itself");
    }
    assert!(!BloodType::APos.can_give_to(BloodType::BPos));
    assert!(
        !BloodType::OPos.can_give_to(BloodType::ONeg),
        "Rh+ into Rh-"
    );
    assert!(BloodType::ANeg.can_give_to(BloodType::APos));
    assert!(!BloodType::ABNeg.can_give_to(BloodType::ANeg));
}

#[test]
fn blood_types_are_drawn_at_their_frequencies() {
    let def = def();
    for &(kind, share) in &def.blood.types {
        let drawn = (0..1000).filter(|&r| def.blood_type_at(r) == kind).count();
        assert_eq!(drawn as u32, share, "{kind:?}");
    }
}

#[test]
fn every_body_in_the_demo_gets_its_blood_type_the_same_way_each_time() {
    let types = |engine: &mut GameEngine| {
        let mut query = engine.ecs.query::<(&PersistId, &Body)>();
        let mut v: Vec<(u64, BloodType)> = query
            .iter(&engine.ecs)
            .map(|(id, b)| (id.0, b.blood_type))
            .collect();
        v.sort_unstable();
        v
    };
    let a = types(&mut GameEngine::new_demo_scene());
    assert_eq!(
        a.len(),
        7,
        "the player, five crew and the derelict's raider"
    );
    assert_eq!(a, types(&mut GameEngine::new_demo_scene()));
}

#[test]
fn heavy_brute_opens_a_bleed_and_light_brute_does_not() {
    let def = def();
    let mut body = Body::default();
    body.hurt(
        &def,
        DamageKind::Brute,
        Some(BodyPart::LeftArm),
        def.bleed.from,
    );
    assert!(!body.is_bleeding());
    body.hurt(&def, DamageKind::Brute, Some(BodyPart::LeftArm), 1000);
    let rate = 1000 * def.bleed.permille / 1000;
    assert_eq!(body.bleeding[BodyPart::LeftArm.index()], rate);
    assert_eq!(body.bleed_rate(), rate);
    body.hurt(&def, DamageKind::Burn, Some(BodyPart::Chest), 9000);
    assert_eq!(body.bleed_rate(), rate, "burns don't bleed");
}

#[test]
fn a_small_bleed_drains_blood_then_clots_and_the_blood_comes_back() {
    let def = def();
    let mut body = Body::default();
    body.bleeding[BodyPart::LeftLeg.index()] = 5;
    let mut tick = 0;
    while body.is_bleeding() {
        life::live(rules(&def), &mut body, &air(), life::Bed::No, tick);
        tick += 1;
        assert!(tick < 10_000, "never clotted");
    }
    let lost = body.blood_lost;
    assert!(lost > 0);
    life::live(rules(&def), &mut body, &air(), life::Bed::No, tick);
    assert_eq!(body.blood_lost, lost - def.blood.regen_per_tick);
}

#[test]
fn a_heavy_bleed_never_clots_and_bleeds_the_body_out() {
    let def = def();
    let mut body = Body::default();
    body.bleeding[BodyPart::Chest.index()] = def.bleed.max_per_part;
    let mut tick = 0;
    let mut suffocated = false;
    while !body.dead {
        life::live(rules(&def), &mut body, &air(), life::Bed::No, tick);
        suffocated |= body.oxy > 0;
        tick += 1;
        assert!(tick < 100_000, "never died");
    }
    assert!(suffocated, "low blood suffocates before death");
    assert_eq!(body.bleed_rate(), 0, "the dead don't bleed");
}

#[test]
fn bleeding_out_is_death() {
    let def = def();
    let mut body = Body {
        blood_lost: def.blood.normal - def.blood.dead_below + 1,
        ..Body::default()
    };
    body.check_death(&def);
    assert!(body.dead);
}

#[test]
fn the_right_blood_makes_good_the_loss_and_the_wrong_blood_poisons() {
    let def = def();
    let lost = Body {
        blood_type: BloodType::ANeg,
        blood_lost: 20_000,
        ..Body::default()
    };
    let mut good = lost.clone();
    good.transfuse(BloodType::ONeg, 5000);
    assert_eq!((good.blood_lost, good.foreign_blood), (15_000, 0));
    let mut bad = lost.clone();
    bad.transfuse(BloodType::BPos, 5000);
    assert_eq!((bad.blood_lost, bad.foreign_blood), (15_000, 5000));
    life::live(rules(&def), &mut bad, &air(), life::Bed::No, 0);
    assert!(bad.toxin > 0);
    assert!(bad.organ(Organ::Liver) > 0 && bad.organ(Organ::Heart) > 0);
    assert_eq!(bad.foreign_blood, 5000 - def.reaction.clear_per_tick);
    let mut tick = 1;
    while bad.foreign_blood > 0 {
        life::live(rules(&def), &mut bad, &air(), life::Bed::No, tick);
        tick += 1;
    }
    let toxin = bad.toxin;
    life::live(rules(&def), &mut bad, &air(), life::Bed::No, tick);
    assert!(
        bad.toxin < toxin,
        "the reaction is over and the liver clears it"
    );
}

#[test]
fn a_debug_hit_hard_enough_makes_the_player_bleed() {
    let mut engine = GameEngine::new_demo_scene();
    engine.enqueue(PlayerCommand::DebugHurt {
        kind: DamageKind::Brute,
        part: Some(BodyPart::LeftArm),
        amount: 4000,
    });
    engine.tick();
    let body = player_body(&engine);
    assert!(body.is_bleeding());
    assert!(body.blood_lost > 0);
    engine.enqueue(PlayerCommand::DebugHeal);
    engine.tick();
    assert!(!player_body(&engine).is_bleeding());
}
