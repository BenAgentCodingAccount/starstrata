//! Organs and limbs as things: what an item is in a socket, and the item
//! that comes out of one.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::OrganDamage;
use crate::game::crafting::{gear, Ware};
use crate::game::defs::{scaled, Defs, Stat};
use crate::game::medical::{Body, Organ, OrganKind, OrganPart, OrganStats};
use crate::game::world::{Item, Position};

/// What `item` is, if it is an organ or limb: what it fits and how good it
/// is, worked out once more from its variant.
pub fn part_of(world: &World, item: &Item) -> Option<(OrganKind, OrganPart)> {
    ware_part(world, Ware::of(item))
}

/// [`part_of`] any item of kind and variant `ware`.
pub fn ware_part(world: &World, ware: Ware) -> Option<(OrganKind, OrganPart)> {
    let def = world.resource::<Defs>().item(ware.item)?.organ?;
    let by = |n: u16, stat| {
        let much = gear::variant_mult(world, ware.variant, stat);
        u16::try_from(scaled(n.into(), much)).unwrap_or(u16::MAX)
    };
    let plain = def.grown && def.stats == OrganStats::HUMAN;
    let part = OrganPart {
        ware: (!plain).then_some(ware),
        grown: def.grown,
        stats: OrganStats {
            works: by(def.stats.works, Stat::Function),
            night: by(def.stats.night, Stat::NightSight),
        },
    };
    Some((def.kind, part))
}

/// The item `part` is out of `organ`'s socket.
fn ware_of(defs: &Defs, organ: Organ, part: OrganPart) -> Option<Ware> {
    let plain = || {
        let is = |o: &crate::game::medical::sockets::OrganItemDef| {
            o.kind == organ.kind() && o.grown && o.stats == OrganStats::HUMAN
        };
        let kind = defs.items.iter().find(|d| d.organ.as_ref().is_some_and(is));
        kind.map(|d| Ware::from(d.id))
    };
    part.ware.or_else(plain)
}

/// The item kind of each arm and leg of `body` (left and right arm, left
/// and right leg), or `None` when they are all their own.
pub fn limbs_of(defs: &Defs, body: &Body) -> Option<[Option<u16>; 4]> {
    let limbs = [
        Organ::LeftArm,
        Organ::RightArm,
        Organ::LeftLeg,
        Organ::RightLeg,
    ];
    if limbs
        .iter()
        .all(|&l| body.socket(l) == Some(OrganPart::HUMAN))
    {
        return None;
    }
    let kind = |l: Organ| Some(ware_of(defs, l, body.socket(l)?)?.item);
    Some(limbs.map(kind))
}

/// `part`, out of `organ`'s socket and hurt by `damage`, lies at `at`.
pub fn lay_out(world: &mut World, at: Position, organ: Organ, part: OrganPart, damage: u32) {
    let defs = world.resource::<Defs>();
    let Some(ware) = ware_of(defs, organ, part) else {
        return;
    };
    let item = Item {
        variant: ware.variant,
        ..defs.new_item(ware.item, 1)
    };
    let out: Entity = crate::game::spawn_with_id(world, (at, item));
    if damage > 0 {
        world.entity_mut(out).insert(OrganDamage(damage));
    }
}
