//! Cuts from sharp items (`sharp` in `items.ron`: glass shards): taking one
//! into a bare hand, or stepping on one in bare feet. Anyone with a body is
//! cut by the same rule, crew too
//! (`docs/design/damage-and-materials.md`, decision 6).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::armor::hit_body;
use super::{Body, BodyPart, DamageKind};
use crate::game::attack::Attack;
use crate::game::defs::{Defs, SharpDef};
use crate::game::equipment::{EquipSlot, Equipment, Hand};
use crate::game::grid::Grids;
use crate::game::vertical::has_gravity;
use crate::game::world::{Item, Position};

/// Whether `who` wears something in `slot`.
fn wears(world: &World, who: Entity, slot: EquipSlot) -> bool {
    world
        .get::<Equipment>(who)
        .is_some_and(|e| e.get(slot).is_some())
}

/// Cut `who`'s `part`: a hit, past armour as any other, and the bleed it
/// opens if any of it gets through.
fn cut(world: &mut World, who: Entity, part: BodyPart, sharp: SharpDef) {
    let attack = Attack::new(sharp.damage, DamageKind::Brute);
    let landed = hit_body(world, who, part, &attack);
    crate::game::activity::combat::hurt_by(world, who, part, "Something sharp", &landed);
    if landed.through == 0 {
        return;
    }
    let most = world.resource::<Defs>().medical.bleed.max_per_part;
    if let Some(mut body) = world.get_mut::<Body>(who) {
        body.open_bleed(part, sharp.bleed, most);
    }
}

/// `who` took an item of `kind` into `hand`: a sharp one cuts it unless
/// they wear gloves.
pub fn handled(world: &mut World, who: Entity, kind: u16, hand: Hand) {
    let sharp = world.resource::<Defs>().item(kind).and_then(|d| d.sharp);
    let Some(sharp) = sharp.filter(|_| !wears(world, who, EquipSlot::Gloves)) else {
        return;
    };
    let arm = match hand {
        Hand::Left => BodyPart::LeftArm,
        Hand::Right => BodyPart::RightArm,
    };
    cut(world, who, arm, sharp);
}

/// `who` has just stepped onto the tile they stand on: where there is
/// gravity, a sharp item on it cuts a foot unless they wear shoes. One cut
/// a step, however many lie there: the worst. Feet take turns by tile, as
/// in walking.
pub fn stepped(world: &mut World, grids: &Grids, who: Entity) {
    if wears(world, who, EquipSlot::Shoes) || world.get::<Body>(who).is_none() {
        return;
    }
    let Some(at) = world.get::<Position>(who).copied() else {
        return;
    };
    if !grids.get(at.grid).is_some_and(|g| has_gravity(g, at.z)) {
        return;
    }
    let mut lying = world.query::<(&Position, &Item)>();
    let defs = world.resource::<Defs>();
    let worst = lying
        .iter(world)
        .filter(|(pos, _)| **pos == at)
        .filter_map(|(_, item)| defs.item(item.item_type_id)?.sharp)
        .max_by_key(|sharp| (sharp.damage, sharp.bleed));
    let Some(sharp) = worst else { return };
    let leg = match (at.x ^ at.y) & 1 {
        0 => BodyPart::LeftLeg,
        _ => BodyPart::RightLeg,
    };
    cut(world, who, leg, sharp);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::engine::GameEngine;
    use crate::game::equipment::rules;
    use crate::game::spawn_with_id;
    use crate::game::test_support::engine_with_test_room;
    use crate::game::world::{MoveIntent, PlayerCommand};

    const SHARD: u16 = 94;

    /// A test room whose player wears only `worn`, with two shards at `at`.
    fn room(worn: &[(u16, EquipSlot)], at: (u16, u16)) -> (GameEngine, Entity, Entity) {
        let mut engine = engine_with_test_room();
        let player = engine.player().unwrap();
        let mut equipment = Equipment::default();
        for &(kind, slot) in worn {
            let item = engine.defs().new_item(kind, 1);
            equipment.set(slot, Some(spawn_with_id(&mut engine.ecs, (item,))));
        }
        engine.ecs.entity_mut(player).insert(equipment);
        crate::game::medical::give_bodies(&mut engine.ecs);
        let shards = engine.defs().new_item(SHARD, 2);
        let at = Position::primary(at.0, at.1);
        let shards = spawn_with_id(&mut engine.ecs, (shards, at));
        (engine, player, shards)
    }

    fn brute(engine: &GameEngine, who: Entity, part: BodyPart) -> u32 {
        engine.ecs.get::<Body>(who).unwrap().part(part).brute
    }

    #[test]
    fn a_bare_hand_is_cut_by_a_shard_and_a_gloved_one_is_not() {
        let (mut engine, player, shards) = room(&[], (5, 5));
        rules::pick_up(&mut engine.ecs, player, shards, 2).unwrap();
        let active = engine.ecs.get::<Equipment>(player).unwrap().active;
        let (arm, other) = match active {
            Hand::Left => (BodyPart::LeftArm, BodyPart::RightArm),
            Hand::Right => (BodyPart::RightArm, BodyPart::LeftArm),
        };
        let once = brute(&engine, player, arm);
        assert!(once > 0, "cut");
        assert_eq!(brute(&engine, player, other), 0);
        assert!(engine.ecs.get::<Body>(player).unwrap().is_bleeding());
        // Into the other hand: that one is cut.
        rules::equip(&mut engine.ecs, player, shards, active.other().slot()).unwrap();
        assert_eq!(brute(&engine, player, arm), once);
        assert_eq!(brute(&engine, player, other), once);

        let (mut engine, player, shards) = room(&[(9, EquipSlot::Gloves)], (5, 5));
        rules::pick_up(&mut engine.ecs, player, shards, 2).unwrap();
        assert!(engine.ecs.get::<Body>(player).unwrap().is_unhurt());
    }

    #[test]
    fn a_bare_foot_is_cut_once_a_step_and_a_shod_one_never() {
        for (worn, cut) in [(&[][..], true), (&[(14, EquipSlot::Shoes)][..], false)] {
            let (mut engine, player, _) = room(worn, (6, 5));
            engine.enqueue(PlayerCommand::Move(MoveIntent::right()));
            engine.tick();
            let here = engine.ecs.get::<Position>(player).copied();
            assert_eq!(here, Some(Position::primary(6, 5)));
            // The airless room bruises every part alike: what the legs have
            // over the arms is the cut.
            let legs = |engine: &GameEngine| {
                let both = |a, b| i64::from(brute(engine, player, a) + brute(engine, player, b));
                both(BodyPart::LeftLeg, BodyPart::RightLeg)
                    - both(BodyPart::LeftArm, BodyPart::RightArm)
            };
            let hurt = legs(&engine);
            assert_eq!(hurt > 0, cut);
            for _ in 0..3 {
                engine.tick();
            }
            assert!(legs(&engine) <= hurt, "standing there does nothing more");
        }
    }

    #[test]
    fn crew_are_cut_as_the_player_is() {
        use crate::game::test_room::Crew;
        use crate::game::world::{Heading, MoveSpeed, Path, StepCooldown};
        let (mut engine, _, _) = room(&[], (3, 4));
        let crew = spawn_with_id(
            &mut engine.ecs,
            (
                Crew,
                Position::primary(3, 3),
                Heading::S,
                Path(vec![Position::primary(3, 4)]),
                MoveSpeed { ticks_per_step: 2 },
                StepCooldown(0),
                Equipment::default(),
            ),
        );
        crate::game::medical::give_bodies(&mut engine.ecs);
        for _ in 0..3 {
            engine.tick();
        }
        assert_eq!(
            engine.ecs.get::<Position>(crew),
            Some(&Position::primary(3, 4))
        );
        assert!(engine.ecs.get::<Body>(crew).unwrap().is_bleeding());
    }
}
