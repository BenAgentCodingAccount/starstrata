//! An attack landing on a body (`docs/design/projectiles.md`, decision
//! 12): the armour worn over the part it hits takes its share, and the
//! rest hurts the body. Surgery, falls and the air hurt a body directly
//! ([`Body::hurt`]); armour does nothing against them.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{Body, BodyPart};
use crate::game::attack::Attack;
use crate::game::defs::Defs;
use crate::game::equipment::{EquipSlot, Equipment};
use crate::game::world::Item;

/// A body counts damage in hundredths of an attack's points.
const PER_POINT: u32 = 100;

/// What of `attack` on `part` gets through what `who` wears, in hundredths
/// of a point. Each worn item covering the part, in slot order, stops
/// what reaches it if that is within its threshold, else takes its percent
/// off. What is held protects nothing, and demolition counts only against
/// structures.
pub fn past_armor(world: &World, who: Entity, part: BodyPart, attack: &Attack) -> u32 {
    let mut left = attack.damage.saturating_mul(PER_POINT);
    let Some(equipment) = world.get::<Equipment>(who) else {
        return left;
    };
    let defs = world.resource::<Defs>();
    for (slot, item) in equipment.filled() {
        if matches!(slot, EquipSlot::LeftHand | EquipSlot::RightHand) {
            continue;
        }
        let rating = world
            .get::<Item>(item)
            .and_then(|i| defs.item(i.item_type_id)?.armor.as_ref())
            .and_then(|a| a.rating(part, attack.kind));
        let Some(rating) = rating else { continue };
        if left <= rating.threshold.saturating_mul(PER_POINT) {
            return 0;
        }
        let kept = u64::from(left) * u64::from(100 - rating.pct.min(100)) / 100;
        left = u32::try_from(kept).unwrap_or(u32::MAX);
    }
    left
}

/// Land `attack` on `who`'s `part`. Returns what got through their armour,
/// in hundredths of a point (0 for something without a body).
pub fn hit_body(world: &mut World, who: Entity, part: BodyPart, attack: &Attack) -> u32 {
    let through = past_armor(world, who, part, attack);
    let medical = world.resource::<Defs>().medical.clone();
    let Some(mut body) = world.get_mut::<Body>(who) else {
        return 0;
    };
    body.hurt(&medical, attack.kind, Some(part), through);
    through
}
