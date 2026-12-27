//! Guns, cells and armour that are better or worse than their kind.

use bevy_ecs::entity::Entity;

use super::ammo::{gun_holds, gun_load, rounds};
use super::stance::spread;
use super::tests::{hold, id, room, run};
use super::{Projectile, Rounds};
use crate::game::attack::Attack;
use crate::game::crafting::{ItemVariants, VariantId, VariantRecord};
use crate::game::defs::{Stat, StatOverrides};
use crate::game::engine::GameEngine;
use crate::game::equipment::carried::item_mass_g;
use crate::game::equipment::EquipSlot;
use crate::game::medical::armor::past_armor;
use crate::game::medical::{BodyPart, DamageKind};
use crate::game::read;
use crate::game::world::{Item, PlayerCommand};

const PISTOL: u16 = 85;
const TASER: u16 = 86;
const CELL: u16 = 89;
const VEST: u16 = 8;

/// Make `item` one with `sets`.
fn with(engine: &mut GameEngine, item: Entity, sets: &[(Stat, i64)]) -> VariantId {
    let kind = engine.ecs.get::<Item>(item).unwrap().item_type_id;
    let record = VariantRecord {
        sets: StatOverrides(sets.iter().copied().collect()),
        ..VariantRecord::made(kind, None, Vec::new())
    };
    let id = engine.ecs.resource_mut::<ItemVariants>().intern(record);
    engine.ecs.get_mut::<Item>(item).unwrap().variant = Some(id);
    id
}

#[test]
fn a_better_gun_hits_harder_further_and_straighter_and_weighs_its_own() {
    let shoot = |sets: &[(Stat, i64)]| {
        let (mut engine, player) = room();
        let gun = hold(&mut engine, EquipSlot::LeftHand, PISTOL, 1);
        with(&mut engine, gun, sets);
        for _ in 0..60 {
            engine.tick();
        }
        let off = spread(&engine.ecs, player).unwrap();
        let mass = item_mass_g(&engine.ecs, gun);
        run(
            &mut engine,
            PlayerCommand::Fire {
                x: 1 << 30,
                y: 1 << 18,
            },
        );
        let shots = read::with::<Projectile>(&engine.ecs);
        let shot = shots.map(|(_, s)| (s.damage, s.range)).next();
        (off, mass, shot)
    };
    let plain = shoot(&[]);
    let better = shoot(&[
        (Stat::Damage, 1300),
        (Stat::Range, 1200),
        (Stat::SpreadMult, 500),
        (Stat::Mass, 500),
    ]);
    assert_eq!(better.0, plain.0 / 2);
    assert_eq!(better.1, plain.1 - 350, "half of its own 700 g");
    // The room is small: a shot may be gone already, but alike for both.
    assert_eq!(plain.2.is_some(), better.2.is_some());
    if let (Some(plain), Some(better)) = (plain.2, better.2) {
        assert_eq!((plain, better), ((1000, 1000), (1300, 1200)));
    }
}

#[test]
fn a_better_cell_holds_more_and_comes_out_of_a_gun_as_it_was() {
    let (mut engine, _) = room();
    let taser = hold(&mut engine, EquipSlot::RightHand, TASER, 1);
    let cell = hold(&mut engine, EquipSlot::LeftHand, CELL, 1);
    let made = with(&mut engine, cell, &[(Stat::AmmoCap, 1800)]);
    assert_eq!(rounds(&engine.ecs, cell), Some(18), "made full");
    engine.ecs.entity_mut(cell).insert(Rounds(17));
    let (ammo, into) = (id(&engine, cell), id(&engine, taser));
    run(&mut engine, PlayerCommand::LoadAmmo { ammo, into });
    let load = gun_load(&engine.ecs, taser).unwrap();
    assert_eq!((load.fed, load.clip), (Some(17), Some(made)));
    assert_eq!(gun_holds(&engine.ecs, taser), Some(18));
    for left in [18, 18] {
        super::ammo::recharge(&mut engine.ecs, taser);
        assert_eq!(gun_load(&engine.ecs, taser).unwrap().fed, Some(left));
    }
    let mut engine = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    run(&mut engine, PlayerCommand::Unload { item: into });
    let taser = crate::game::persist_index::by_id(&engine.ecs, into).unwrap();
    assert_eq!(gun_load(&engine.ecs, taser).unwrap().clip, None);
    let has = |kind, variant| {
        let items = read::with::<Item>(&engine.ecs).map(|(_, i)| i);
        items
            .filter(|i| (i.item_type_id, i.variant) == (kind, variant))
            .count()
    };
    // The plain one it was made with came out first.
    assert_eq!((has(CELL, Some(made)), has(CELL, None)), (1, 1));
}

#[test]
fn a_better_vest_stops_more() {
    let through = |sets: &[(Stat, i64)], damage| {
        let (mut engine, player) = room();
        let vest = hold(&mut engine, EquipSlot::OuterSuit, VEST, 1);
        with(&mut engine, vest, sets);
        let hit = Attack::new(damage, DamageKind::Brute);
        past_armor(&engine.ecs, player, BodyPart::Chest, &hit).through
    };
    // Plain: 8 stopped outright, half of more.
    assert_eq!((through(&[], 9), through(&[], 40)), (450, 2000));
    let good = [(Stat::Integrity, 1200)];
    assert_eq!((through(&good, 9), through(&good, 40)), (0, 1600));
    let best = [(Stat::Integrity, 5000)];
    assert_eq!(through(&best, 100), 1000, "never all of it");
}
