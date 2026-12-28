//! How someone holds the gun in their active hand
//! (`docs/design/projectiles.md`, decisions 3 and 5): in one hand or
//! wielded in both, how long until it can shoot, and how far off the aim a
//! shot may go now.
//!
//! [`Stance`] is on a character only while their active hand holds a gun.
//! [`keep`] holds it to that once a tick, after the items have moved, so
//! nothing that moves items needs to know about guns: something put in the
//! other hand drops a wielded gun to one hand, and a swap of hands or of
//! guns starts over with the ready time.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::ammo::gun_def;
use crate::game::crafting::gear;
use crate::game::defs::{Defs, HandlingDef, HoldDef, Stat, MAX_SPREAD};
use crate::game::equipment::{Equipment, Hand, Refusal};
use crate::game::medical::Body;
use crate::game::world::{Item, PersistId, Position};

/// How the gun in the active hand is held. Spreads are in hundredths of a
/// degree.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stance {
    /// The gun's `PersistId`.
    pub gun: u64,
    /// Held in both hands.
    pub wielded: bool,
    /// Ticks until it can shoot.
    pub wait: u16,
    /// Spread left from recoil.
    pub kick: u32,
    /// Spread left from the last step.
    pub sway: u32,
    /// Where the holder stood last tick, to notice a step.
    pub at: Position,
}

/// The gun in `who`'s active hand, if it shoots: a cutter does not.
pub fn shooter_in_hand(world: &World, who: Entity) -> Option<Entity> {
    gun_in_hand(world, who).filter(|&gun| gun_def(world, gun).is_some_and(|g| !g.cutter))
}

/// The gun in `who`'s active hand.
pub fn gun_in_hand(world: &World, who: Entity) -> Option<Entity> {
    let equipment = world.get::<Equipment>(who)?;
    let held = equipment.get(equipment.active.slot())?;
    gun_def(world, held).map(|_| held)
}

/// Whether `who`'s other hand is empty, so it can take hold of the gun.
fn other_hand_free(world: &World, who: Entity) -> bool {
    let Some(e) = world.get::<Equipment>(who) else {
        return false;
    };
    let other = e.active.other();
    let body = world.get::<Body>(who);
    e.get(other.slot()).is_none() && body.is_none_or(|b| b.has_hand(other == Hand::Left))
}

fn handling(world: &World, gun: Entity) -> Option<HandlingDef> {
    let kind = world.get::<Item>(gun)?.item_type_id;
    let plain = world.resource::<Defs>().handling(kind)?;
    let spread = gear::mult(world, gun, Stat::SpreadMult);
    Some(gear::handled(plain, spread))
}

fn hold(handling: &HandlingDef, stance: &Stance) -> HoldDef {
    if stance.wielded {
        handling.two
    } else {
        handling.one
    }
}

/// One tick of holding a gun, after the items have moved: start, end or
/// correct `who`'s [`Stance`], add the sway of a step, and let the wait
/// and the added spread run down.
pub(super) fn keep(world: &mut World, who: Entity) {
    let gun = gun_in_hand(world, who);
    let found = gun.and_then(|g| Some((world.get::<PersistId>(g)?.0, handling(world, g)?)));
    let (Some((id, handling)), Some(at)) = (found, world.get::<Position>(who).copied()) else {
        if world.get::<Stance>(who).is_some() {
            world.entity_mut(who).remove::<Stance>();
        }
        return;
    };
    let Some(mut stance) = world.get::<Stance>(who).copied().filter(|s| s.gun == id) else {
        world.entity_mut(who).insert(Stance {
            gun: id,
            wielded: false,
            wait: handling.ready_ticks,
            kick: 0,
            sway: 0,
            at,
        });
        return;
    };
    let before = stance;
    if stance.wielded && !other_hand_free(world, who) {
        stance.wielded = false;
    }
    let hold = hold(&handling, &stance);
    stance.wait = stance.wait.saturating_sub(1);
    stance.kick = stance.kick.saturating_sub(hold.recovery);
    stance.sway = stance.sway.saturating_sub(hold.recovery);
    if stance.at != at {
        stance.at = at;
        stance.sway = stance.sway.max(hold.moving);
    }
    if stance != before {
        world.entity_mut(who).insert(stance);
    }
}

/// `who` raises the gun in their active hand into both hands, which takes
/// its wield time, or lowers it to one. [`Refusal::SlotTaken`] with
/// something in the other hand; [`Refusal::NoSuchItem`] with no gun.
pub fn toggle_wield(world: &mut World, who: Entity) -> Result<(), Refusal> {
    let gun = gun_in_hand(world, who).ok_or(Refusal::NoSuchItem)?;
    let handling = handling(world, gun).ok_or(Refusal::NoSuchItem)?;
    let free = other_hand_free(world, who);
    let mut stance = world.get_mut::<Stance>(who).ok_or(Refusal::NoSuchItem)?;
    if stance.wielded {
        stance.wielded = false;
    } else if free {
        stance.wielded = true;
        stance.wait = stance.wait.max(handling.wield_ticks);
    } else {
        return Err(Refusal::SlotTaken);
    }
    Ok(())
}

/// `who` fired: their gun waits `ticks` for the next shot, and kicks.
pub(in crate::game) fn shot(world: &mut World, who: Entity, ticks: u16) {
    let Some(handling) = gun_in_hand(world, who).and_then(|gun| handling(world, gun)) else {
        return;
    };
    if let Some(mut stance) = world.get_mut::<Stance>(who) {
        let recoil = hold(&handling, &stance).recoil;
        stance.wait = ticks;
        stance.kick = stance.kick.saturating_add(recoil).min(MAX_SPREAD);
    }
}

/// How far off the aim `who`'s next shot may go to either side now, in
/// hundredths of a degree: the hold's spread, recoil and sway, up to
/// [`MAX_SPREAD`]. `None` without a gun in the active hand.
pub fn spread(world: &World, who: Entity) -> Option<u32> {
    let stance = world.get::<Stance>(who)?;
    let handling = handling(world, gun_in_hand(world, who)?)?;
    let still = hold(&handling, stance).spread;
    let added = stance.kick.saturating_add(stance.sway);
    Some(still.saturating_add(added).min(MAX_SPREAD))
}

/// Extra ticks each step of `who` takes for the gun they wield.
pub fn wield_step_ticks(world: &World, who: Entity) -> u16 {
    if !world.get::<Stance>(who).is_some_and(|s| s.wielded) {
        return 0;
    }
    gun_in_hand(world, who)
        .and_then(|gun| handling(world, gun))
        .map_or(0, |h| h.wield_step_ticks)
}
