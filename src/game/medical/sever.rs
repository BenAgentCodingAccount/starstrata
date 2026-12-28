//! Losing a limb (`docs/design/organs.md`). It takes one hit that can
//! ([`Sever`]: a rifle's, a shotgun's up close, an explosion's), through
//! the armour, on a limb already badly hurt, and then a roll. No other hit
//! ever draws one.
//!
//! What a shot takes off falls beside them, hurt as it was, and can be put
//! back on; an explosion leaves nothing of it. The stump of a grown one
//! bleeds hard.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::surgery::parts::lay_out;
use super::{Body, BodyPart, Organ};
use crate::game::defs::Defs;
use crate::game::equipment::{rules, Equipment, Hand};
use crate::game::rng::SimRng;
use crate::game::world::Position;

/// `medical.ron`'s `sever`: see its header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeverDef {
    pub hurt_from: u32,
    pub blast_from: u32,
    pub blast_permille: u32,
}

/// That a hit can take a limb off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sever {
    /// What has to get through the armour, in hundredths of a point.
    pub from: u32,
    /// The chance of it, in 1/1000.
    pub permille: u32,
}

/// Whether `limb` hangs by little enough to come off.
fn is_loose(def: &super::super::defs::MedicalDef, body: &Body, limb: Organ) -> bool {
    !body.dead
        && !body.is_missing(limb)
        && 1000 - body.organ_permille(def, limb) >= def.sever.hurt_from
}

fn roll(world: &mut World, permille: u32) -> bool {
    world.resource_mut::<SimRng>().range(1, 1000) <= permille
}

/// A hit of `through` landed on `part` of `who`, who had been `before` it:
/// it may take the limb off.
pub(super) fn by_hit(
    world: &mut World,
    who: Entity,
    part: BodyPart,
    (hit, through): (Sever, u32),
    before: &Body,
) {
    let def = &world.resource::<Defs>().medical;
    let loose = part.socket().filter(|&limb| is_loose(def, before, limb));
    let Some(limb) = loose.filter(|_| through >= hit.from) else {
        return;
    };
    if roll(world, hit.permille) {
        take_off(world, who, limb, true);
    }
}

/// An explosion did `who` `through` in all: it may destroy a limb that was
/// already badly hurt.
pub fn by_blast(world: &mut World, who: Entity, through: u32) {
    let def = &world.resource::<Defs>().medical;
    let sever = def.sever;
    let Some(body) = world
        .get::<Body>(who)
        .filter(|_| through >= sever.blast_from)
    else {
        return;
    };
    let limbs = BodyPart::ALL.into_iter().filter_map(BodyPart::socket);
    let loose: Vec<Organ> = limbs.filter(|&l| is_loose(def, body, l)).collect();
    if loose.is_empty() || !roll(world, sever.blast_permille) {
        return;
    }
    let most = loose.len() as u32 - 1;
    let which = world.resource_mut::<SimRng>().range(0, most);
    take_off(world, who, loose[which as usize], false);
}

/// `limb` comes off `who`, and falls beside them if it is `whole`.
fn take_off(world: &mut World, who: Entity, limb: Organ, whole: bool) {
    let def = world.resource::<Defs>().medical.clone();
    let Some(mut body) = world.get_mut::<Body>(who) else {
        return;
    };
    let Some((part, damage)) = body.take_out(&def, limb) else {
        return;
    };
    if let Some(stump) = limb.limb().filter(|_| part.grown) {
        body.open_bleed(stump, def.bleed.max_per_part, def.bleed.max_per_part);
    }
    let at = world.get::<Position>(who).copied();
    if let Some(at) = at.filter(|_| whole) {
        lay_out(world, at, limb, part, damage);
    }
    let_go(world, who);
    crate::game::activity::combat::lost_limb(world, who, &def.organ(limb).name);
}

/// `who` drops what they held in a hand they no longer have.
pub(super) fn let_go(world: &mut World, who: Entity) {
    let Some(body) = world.get::<Body>(who) else {
        return;
    };
    let gone = [(Hand::Left, true), (Hand::Right, false)].map(|(h, left)| (h, body.has_hand(left)));
    for (hand, _) in gone.into_iter().filter(|(_, has)| !has) {
        let held = world.get::<Equipment>(who).and_then(|e| e.get(hand.slot()));
        if let Some(held) = held {
            let _ = rules::drop_item(world, who, held, u16::MAX);
        }
        // The other hand is all they use.
        if let Some(mut e) = world.get_mut::<Equipment>(who) {
            if e.active == hand {
                e.active = hand.other();
            }
        }
    }
}
