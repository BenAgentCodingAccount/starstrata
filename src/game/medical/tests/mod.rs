//! Tests of the body: its damage rules, one tick of life, and the medical
//! system in the demo (breathing, vacuum, EVA gear, falls, the debug
//! commands, downed people, saves).

use super::*;
use crate::game::defs::{Defs, MedicalDef};
use crate::game::equipment::{EquipSlot, Equipment};
use crate::game::test_support::*;
use crate::game::world::PlayerCommand;

fn def() -> MedicalDef {
    Defs::builtin().medical.clone()
}

/// The rules of a tick of life: `def` and the built-in reagents.
fn rules(def: &MedicalDef) -> life::Rules<'_> {
    life::Rules {
        body: def,
        reagents: &Defs::builtin().reagents,
    }
}

/// Item kinds (`items.ron`).
const GAS_MASK: u16 = 12;
const OXYGEN_TANK: u16 = 22;
const EVA_SUIT: u16 = 27;
const EVA_HELMET: u16 = 28;

/// A tile of open space beside the station.
const SPACE: (u16, u16) = (61, 90);

fn body_of(engine: &GameEngine, who: Entity) -> Body {
    engine.ecs.get::<Body>(who).cloned().expect("a body")
}

fn player_body(engine: &GameEngine) -> Body {
    body_of(engine, engine.player().unwrap())
}

/// Put a new item of `kind` in the player's `slot`; what was there drops
/// at their feet.
fn wear(engine: &mut GameEngine, slot: EquipSlot, kind: u16) -> Entity {
    let item = engine.ecs.resource::<Defs>().new_item(kind, 1);
    let item = crate::game::spawn_with_id(&mut engine.ecs, item);
    let player = engine.player().unwrap();
    let mut equipment = engine
        .ecs
        .get::<Equipment>(player)
        .cloned()
        .unwrap_or_default();
    if let Some(old) = equipment.get(slot) {
        let at = player_pos(engine);
        engine.ecs.entity_mut(old).insert(at);
    }
    equipment.set(slot, Some(item));
    engine.ecs.entity_mut(player).insert(equipment);
    item
}

fn move_player(engine: &mut GameEngine, (x, y): (u16, u16)) {
    let player = engine.player().unwrap();
    engine
        .ecs
        .entity_mut(player)
        .insert(Position::primary(x, y));
}

fn ticks(engine: &mut GameEngine, n: u32) {
    for _ in 0..n {
        engine.tick();
    }
}

// ---- The body's rules ----

#[test]
fn brute_on_a_part_stops_at_its_most() {
    let def = def();
    let mut body = Body::default();
    body.hurt(&def, DamageKind::Brute, Some(BodyPart::LeftArm), 999_999);
    assert_eq!(
        body.part(BodyPart::LeftArm).brute,
        def.part(BodyPart::LeftArm).max_damage
    );
    assert_eq!(body.part(BodyPart::Chest).total(), 0);
}

#[test]
fn whole_body_brute_spreads_evenly_over_every_part() {
    let def = def();
    let mut body = Body::default();
    body.hurt(&def, DamageKind::Burn, None, 602);
    let burns: Vec<u32> = BodyPart::ALL.iter().map(|&p| body.part(p).burn).collect();
    assert_eq!(burns, vec![101, 101, 100, 100, 100, 100]);
    assert_eq!(body.damage(), 602);
}

#[test]
fn heavy_brute_spills_onto_the_parts_organs() {
    let def = def();
    let mut body = Body::default();
    body.hurt(
        &def,
        DamageKind::Brute,
        Some(BodyPart::Chest),
        def.spill.from,
    );
    assert_eq!(body.organ(Organ::Heart), 0, "up to the spill point, none");
    body.hurt(&def, DamageKind::Brute, Some(BodyPart::Chest), 1000);
    let spilled = 1000 * def.spill.permille / 1000;
    for organ in [Organ::Heart, Organ::Lungs, Organ::Liver, Organ::Stomach] {
        assert_eq!(body.organ(organ), spilled, "{organ:?}");
    }
    assert_eq!(body.organ(Organ::Brain), 0, "the head's organs are spared");
}

#[test]
fn stages_go_from_fine_to_hurt_to_critical_to_dead() {
    let def = def();
    let mut body = Body::default();
    assert_eq!(body.stage(&def), Stage::Fine);
    body.hurt(&def, DamageKind::Toxin, None, def.slow[0].0);
    assert_eq!(body.stage(&def), Stage::Hurt);
    assert!(body.slow_ticks(&def) > 0);
    body.hurt(&def, DamageKind::Oxy, None, def.health);
    assert_eq!(body.stage(&def), Stage::Critical);
    assert!(body.downed(&def));
    body.hurt(&def, DamageKind::Brute, Some(BodyPart::Chest), 20_000);
    body.check_death(&def);
    assert_eq!(body.stage(&def), Stage::Dead);
    let before = body.clone();
    body.hurt(&def, DamageKind::Burn, None, 5000);
    assert_eq!(body, before, "nothing hurts the dead");
}

#[test]
fn a_failed_brain_is_death() {
    let def = def();
    let mut body = Body::default();
    body.hurt_organ(&def, Organ::Brain, u32::MAX);
    body.check_death(&def);
    assert!(body.dead);
}

#[test]
fn stamina_at_its_most_knocks_down_but_never_kills() {
    let def = def();
    let mut body = Body::default();
    body.hurt(&def, DamageKind::Stamina, None, u32::MAX);
    assert_eq!(body.knocked_ticks, def.stamina.knockdown_ticks);
    assert!(body.downed(&def));
    assert_eq!(body.health(&def), def.health as i32);
    let air = exposure::Exposure {
        breath_ok: true,
        ..Default::default()
    };
    for _ in 0..def.stamina.knockdown_ticks {
        life::live(rules(&def), &mut body, &air, life::Bed::No, 0);
    }
    assert!(!body.downed(&def), "up again");
}

// ---- One tick of life ----

#[test]
fn without_a_breath_suffocation_climbs_and_with_one_it_heals() {
    let def = def();
    let mut body = Body::default();
    let no_air = exposure::Exposure::default();
    life::live(rules(&def), &mut body, &no_air, life::Bed::No, 0);
    assert_eq!(body.oxy, def.breathing.suffocate_per_tick);
    let air = exposure::Exposure {
        breath_ok: true,
        ..Default::default()
    };
    life::live(rules(&def), &mut body, &air, life::Bed::No, 0);
    assert_eq!(body.oxy, 0);
}

#[test]
fn light_wounds_heal_on_their_own_faster_in_bed_and_heavy_ones_never() {
    let def = def();
    let air = exposure::Exposure {
        breath_ok: true,
        ..Default::default()
    };
    let mut light = Body::default();
    light.hurt(&def, DamageKind::Brute, Some(BodyPart::LeftLeg), 1000);
    let mut in_bed = light.clone();
    life::live(rules(&def), &mut light, &air, life::Bed::No, 0);
    life::live(rules(&def), &mut in_bed, &air, life::Bed::Bunk, 0);
    assert_eq!(
        light.part(BodyPart::LeftLeg).brute,
        1000 - def.heal.per_tick
    );
    assert_eq!(
        in_bed.part(BodyPart::LeftLeg).brute,
        1000 - def.heal.bed_per_tick
    );
    let mut heavy = Body::default();
    heavy.hurt(
        &def,
        DamageKind::Brute,
        Some(BodyPart::Chest),
        def.heal.light_below,
    );
    life::live(rules(&def), &mut heavy, &air, life::Bed::Bunk, 0);
    assert_eq!(heavy.part(BodyPart::Chest).brute, def.heal.light_below);
}

#[test]
fn a_critical_body_gets_worse_until_it_dies() {
    let def = def();
    let mut body = Body::default();
    body.hurt(&def, DamageKind::Brute, Some(BodyPart::Chest), def.health);
    let air = exposure::Exposure {
        breath_ok: true,
        ..Default::default()
    };
    let mut ticks = 0;
    while !body.dead {
        life::live(rules(&def), &mut body, &air, life::Bed::No, 0);
        ticks += 1;
        assert!(ticks < 100_000, "never died");
    }
    let bled_out = body.blood(&def) < def.blood.dead_below;
    assert!(body.health(&def) <= def.dead_at || body.failed(&def, Organ::Brain) || bled_out);
}

#[test]
fn temperature_burns_cold_and_hot_by_tier() {
    let def = def();
    assert_eq!(def.temperature_burn(29_315), 0, "room temperature");
    assert_eq!(def.temperature_burn(0), def.cold.last().unwrap().1, "space");
    assert_eq!(def.temperature_burn(def.cold[0].0 - 1), def.cold[0].1);
    assert_eq!(def.temperature_burn(def.heat[0].0 + 1), def.heat[0].1);
    assert_eq!(def.temperature_burn(u32::MAX), def.heat.last().unwrap().1);
}

// ---- In the demo ----

#[test]
fn nobody_in_the_demo_gets_hurt_going_about_their_day() {
    let mut engine = GameEngine::new_demo_scene();
    ticks(&mut engine, 3000);
    // The derelict's raider too: it waits there, out of everyone's way.
    let mut query = engine.ecs.query::<&Body>();
    let bodies: Vec<&Body> = query.iter(&engine.ecs).collect();
    assert_eq!(
        bodies.len(),
        7,
        "the player, five crew and the derelict's raider"
    );
    for body in bodies {
        assert!(body.is_unhurt(), "{body:?}");
    }
}

#[test]
fn in_space_unprotected_you_suffocate_freeze_and_go_down() {
    let mut engine = GameEngine::new_demo_scene();
    move_player(&mut engine, SPACE);
    engine.tick();
    let def = def();
    let body = player_body(&engine);
    assert_eq!(body.oxy, def.breathing.suffocate_per_tick);
    assert!(body.part(BodyPart::Chest).brute > 0, "vacuum");
    assert!(body.part(BodyPart::Chest).burn > 0, "cold");
    ticks(&mut engine, 2000);
    assert!(player_body(&engine).downed(&def));
}

#[test]
fn a_sealed_eva_suit_on_internals_keeps_you_whole_in_space() {
    let mut engine = GameEngine::new_demo_scene();
    wear(&mut engine, EquipSlot::OuterSuit, EVA_SUIT);
    wear(&mut engine, EquipSlot::Head, EVA_HELMET);
    let tank = wear(&mut engine, EquipSlot::Back, OXYGEN_TANK);
    engine.enqueue(PlayerCommand::ToggleInternals);
    engine.tick();
    assert!(player_body(&engine).internals);
    move_player(&mut engine, SPACE);
    ticks(&mut engine, 600);
    let body = player_body(&engine);
    assert_eq!(body.damage(), 0, "{body:?}");
    let left = gear::tank_gas(&engine.ecs, tank).total();
    let full = Defs::builtin().item(OXYGEN_TANK).unwrap().gas_capacity as u64;
    assert_eq!(left, full - 601 * def().breathing.breath_amount as u64);
}

#[test]
fn internals_need_a_mask_and_a_tank_and_stop_when_either_goes() {
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    engine.enqueue(PlayerCommand::ToggleInternals);
    engine.tick();
    assert!(!player_body(&engine).internals, "no mask, no tank");
    wear(&mut engine, EquipSlot::Mask, GAS_MASK);
    wear(&mut engine, EquipSlot::Back, OXYGEN_TANK);
    engine.enqueue(PlayerCommand::ToggleInternals);
    engine.tick();
    assert!(player_body(&engine).internals);
    let mut equipment = engine.ecs.get::<Equipment>(player).cloned().unwrap();
    equipment.set(EquipSlot::Mask, None);
    engine.ecs.entity_mut(player).insert(equipment);
    engine.tick();
    assert!(!player_body(&engine).internals, "the mask came off");
}

#[test]
fn an_empty_tank_gives_no_breath() {
    let mut engine = GameEngine::new_demo_scene();
    wear(&mut engine, EquipSlot::Mask, GAS_MASK);
    let tank = wear(&mut engine, EquipSlot::Back, OXYGEN_TANK);
    engine
        .ecs
        .entity_mut(tank)
        .insert(GasTank(crate::game::atmosphere::GasMix::empty()));
    engine.enqueue(PlayerCommand::ToggleInternals);
    engine.tick();
    assert!(!player_body(&engine).internals);
}

#[test]
fn a_fall_hurts_both_legs() {
    let mut engine = GameEngine::new_demo_scene();
    let (x, y) = crate::game::demo_levels::UPPER_DECK_HOLE.min;
    let player = engine.player().unwrap();
    engine
        .ecs
        .entity_mut(player)
        .insert(Position::new(GridId::PRIMARY, x, y, 1));
    engine.tick();
    let body = player_body(&engine);
    let each = def().fall_brute_per_leg;
    assert_eq!(body.part(BodyPart::LeftLeg).brute, each);
    assert_eq!(body.part(BodyPart::RightLeg).brute, each);
    assert_eq!(body.damage(), 2 * each);
}

#[test]
fn the_debug_commands_hurt_and_heal_the_player() {
    let mut engine = GameEngine::new_demo_scene();
    engine.enqueue(PlayerCommand::DebugHurt {
        kind: DamageKind::Burn,
        part: Some(BodyPart::RightArm),
        amount: 2000,
    });
    engine.tick();
    assert_eq!(player_body(&engine).part(BodyPart::RightArm).burn, 2000);
    engine.enqueue(PlayerCommand::DebugHurt {
        kind: DamageKind::Brute,
        part: None,
        amount: 3000,
    });
    engine.tick();
    let body = player_body(&engine);
    // Heavy enough not to heal on its own.
    let on_one = BodyPart::ALL
        .iter()
        .filter(|&&p| body.part(p).brute == 3000);
    assert_eq!(on_one.count(), 1, "one random part");
    engine.enqueue(PlayerCommand::DebugHeal);
    engine.tick();
    let healed = player_body(&engine);
    assert_eq!(healed, Body::whole(healed.blood_type));
}

#[test]
fn a_downed_player_can_do_nothing_but_be_healed() {
    let mut engine = GameEngine::new_demo_scene();
    engine.enqueue(PlayerCommand::DebugHurt {
        kind: DamageKind::Oxy,
        part: None,
        amount: 15_000,
    });
    engine.tick();
    let at = player_pos(&engine);
    engine.enqueue_move(MoveIntent::left());
    engine.tick();
    assert_eq!(player_pos(&engine), at, "critical: no step");
    assert_eq!(engine.queued_intents(), 0, "the move was dropped");
    engine.enqueue(PlayerCommand::DebugHeal);
    engine.tick();
    engine.enqueue_move(MoveIntent::left());
    engine.tick();
    assert_ne!(player_pos(&engine), at, "up again");
}

#[test]
fn a_downed_crew_member_stays_where_they_fell() {
    let mut engine = GameEngine::new_demo_scene();
    let crew = crew_entity_at(&mut engine, 85, 81).expect("crew");
    engine.ecs.entity_mut(crew).insert(Body {
        oxy: 15_000,
        ..Body::default()
    });
    let at = *engine.ecs.get::<Position>(crew).unwrap();
    ticks(&mut engine, 100);
    assert_eq!(*engine.ecs.get::<Position>(crew).unwrap(), at);
}

#[test]
fn a_hurt_player_walks_slower() {
    let mut engine = GameEngine::new_demo_scene();
    let def = def();
    engine.enqueue(PlayerCommand::DebugHurt {
        kind: DamageKind::Toxin,
        part: None,
        amount: def.slow[0].0 as u16 + 100,
    });
    engine.tick();
    let at = player_pos(&engine);
    engine.enqueue_move(MoveIntent::left());
    engine.enqueue_move(MoveIntent::left());
    engine.tick();
    let once = player_pos(&engine);
    assert_ne!(once, at);
    engine.tick();
    assert_eq!(player_pos(&engine), once, "waiting out the step");
}

#[test]
fn bodies_and_tanks_come_back_from_a_save() {
    let mut engine = GameEngine::new_demo_scene();
    wear(&mut engine, EquipSlot::Mask, GAS_MASK);
    let tank = wear(&mut engine, EquipSlot::Back, OXYGEN_TANK);
    engine.enqueue(PlayerCommand::ToggleInternals);
    engine.enqueue(PlayerCommand::DebugHurt {
        kind: DamageKind::Brute,
        part: Some(BodyPart::Head),
        amount: 4000,
    });
    ticks(&mut engine, 5);
    let tank_id = engine.ecs.get::<PersistId>(tank).unwrap().0;
    let dir = tempdir().unwrap();
    let path = dir.path().join("save.ron");
    save_game(&engine, &path).unwrap();
    let mut loaded = load_game(&path).unwrap();
    assert_eq!(player_body(&loaded), player_body(&engine));
    let mut query = loaded.ecs.query::<(&PersistId, &GasTank)>();
    let gas = query
        .iter(&loaded.ecs)
        .find(|(id, _)| id.0 == tank_id)
        .map(|(_, g)| *g);
    assert_eq!(gas, engine.ecs.get::<GasTank>(tank).copied());
    ticks(&mut engine, 50);
    ticks(&mut loaded, 50);
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

mod armor;
mod blood;
mod hunger;
mod iv;
mod lying;
mod organs;
mod reagents;
mod sleeper;
mod surgery;
mod treatment;

#[test]
fn an_oxygen_generator_fills_the_tank_in_it_while_it_has_power() {
    use crate::game::atmosphere::GasMix;
    use crate::game::storage;
    let mut engine = GameEngine::new_demo_scene();
    let generator = |t: &&crate::game::defs::TileDef| t.tank_fill > 0;
    let fill = Defs::builtin().tiles.iter().find(generator).unwrap();
    let powered = &engine.view_level().power.powered;
    let map = engine.tile_map();
    let &(x, y) = powered
        .iter()
        .find(|&&(x, y)| map.tile(x, y) == Some(fill.kind))
        .expect("the station runs one");
    let unit = storage::unit_at(&engine.ecs, Position::primary(x, y)).expect("it holds tanks");
    let item = crate::game::items::item_of_kind(OXYGEN_TANK, 1);
    let empty = GasTank(GasMix::empty());
    let tank = crate::game::spawn_with_id(&mut engine.ecs, (item, empty));
    let held = crate::game::equipment::Contents(vec![tank]);
    engine.ecs.entity_mut(unit).insert(held);
    let gas = |engine: &GameEngine| gear::tank_gas(&engine.ecs, tank).total();
    ticks(&mut engine, 10);
    assert_eq!(gas(&engine), u64::from(fill.tank_fill) * 10);
    let full = Defs::builtin().item(OXYGEN_TANK).unwrap().gas_capacity;
    engine.ecs.entity_mut(tank).remove::<GasTank>();
    ticks(&mut engine, 10);
    assert_eq!(gas(&engine), u64::from(full), "never past full");
}
