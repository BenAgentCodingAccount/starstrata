//! An attack landing on a body (`docs/design/projectiles.md`, decision
//! 12): the armour worn over the part it hits takes its share, and the
//! rest hurts the body. Surgery, falls and the air hurt a body directly
//! ([`Body::hurt`]); armour does nothing against them.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{Body, BodyPart, DamageKind};
use crate::game::attack::Attack;
use crate::game::crafting::gear;
use crate::game::defs::{Defs, Stat};
use crate::game::equipment::{EquipSlot, Equipment};
use crate::game::world::Item;

/// A body counts damage in hundredths of an attack's points.
const PER_POINT: u32 = 100;

/// How an attack landed. Amounts are in hundredths of a point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Landed {
    pub kind: DamageKind,
    /// What got through and hurt.
    pub through: u32,
    /// What armour stopped.
    pub stopped: u32,
    /// The kinds of the worn items that stopped some, in slot order.
    pub worn: Vec<u16>,
}

/// What of `attack` on `part` gets through what `who` wears. Each worn item
/// covering the part, in slot order, stops what reaches it if that is
/// within its threshold, else takes its percent off. What is held protects
/// nothing, and demolition counts only against structures.
pub fn past_armor(world: &World, who: Entity, part: BodyPart, attack: &Attack) -> Landed {
    let whole = attack.damage.saturating_mul(PER_POINT);
    let mut landed = Landed {
        kind: attack.kind,
        through: whole,
        stopped: 0,
        worn: Vec::new(),
    };
    let Some(equipment) = world.get::<Equipment>(who) else {
        return landed;
    };
    let defs = world.resource::<Defs>();
    for (slot, item) in equipment.filled() {
        if matches!(slot, EquipSlot::LeftHand | EquipSlot::RightHand) {
            continue;
        }
        let Some(kind) = world.get::<Item>(item).map(|i| i.item_type_id) else {
            continue;
        };
        let armor = defs.item(kind).and_then(|d| d.armor.as_ref());
        let Some(rating) = armor.and_then(|a| a.rating(part, attack.kind)) else {
            continue;
        };
        let rating = gear::armour(rating, gear::mult(world, item, Stat::Integrity));
        let before = landed.through;
        let within = before <= rating.threshold.saturating_mul(PER_POINT);
        let kept = u64::from(before) * u64::from(100 - rating.pct.min(100)) / 100;
        landed.through = if within { 0 } else { kept as u32 };
        if landed.through < before {
            landed.worn.push(kind);
        }
        if within {
            break;
        }
    }
    landed.stopped = whole - landed.through;
    landed
}

/// Land `attack` on `who`'s `part`. Returns how it landed (nothing through
/// for something without a body).
pub fn hit_body(world: &mut World, who: Entity, part: BodyPart, attack: &Attack) -> Landed {
    // Where a limb is gone, it hits the body.
    let gone = world.get::<Body>(who).is_some_and(|b| b.is_gone(part));
    let part = if gone { BodyPart::Chest } else { part };
    let mut landed = past_armor(world, who, part, attack);
    let medical = world.resource::<Defs>().medical.clone();
    let Some(mut body) = world.get_mut::<Body>(who) else {
        landed.through = 0;
        return landed;
    };
    let before = attack.sever.map(|sever| (sever, body.clone()));
    body.hurt(&medical, attack.kind, Some(part), landed.through);
    if let Some((sever, before)) = before {
        super::sever::by_hit(world, who, part, (sever, landed.through), &before);
    }
    landed
}
