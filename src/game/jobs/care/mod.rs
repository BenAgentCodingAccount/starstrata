//! Looking after the hurt (`docs/design/care.md`): what would help someone
//! ([`wants`]), who sees to it, given out before all other jobs
//! ([`assign`]), and doing it ([`tend`], [`carry`], [`lie`]).
//!
//! The walking wounded lie down in a bed, and the most skilled at medicine
//! brings what they need; the collapsed are kept alive where they lie, then
//! taken to a bed. Only the player's people are looked after.

mod assign;
mod carry_out;

pub(super) use assign::assign;
pub(super) use carry_out::{carry, lie, tend};

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::defs::{Defs, MedicineKind, ReagentDef};
use crate::game::medical::hunger::{appetite, Appetite};
use crate::game::medical::{is_lying, Body, BodyPart, DamageKind, Stage};

/// Something that would help someone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Remedy {
    /// A medicine that keeps the critical from getting worse.
    Stabilise,
    /// Gauze or a suture on a bleed.
    StopBleeding,
    /// A dressing on a wound of this kind.
    Dress(DamageKind),
    /// A medicine that heals this kind.
    Heal(DamageKind),
    /// Food, for who can't get up for it.
    Feed,
}

impl Remedy {
    /// Whether it can't wait for the medic to be done with someone else.
    pub fn is_urgent(self) -> bool {
        matches!(self, Self::Stabilise | Self::StopBleeding)
    }
}

/// What would help `who`, the most pressing first. Small things that get
/// better by themselves are left to it, and no medicine is given twice
/// while the first still works.
pub(crate) fn wants(world: &World, who: Entity) -> Vec<Remedy> {
    let Some(body) = world.get::<Body>(who).filter(|b| !b.dead) else {
        return Vec::new();
    };
    let defs = world.resource::<Defs>();
    let def = &defs.medical;
    let critical = body.stage(def) == Stage::Critical;
    let at_work = |does: &dyn Fn(&ReagentDef) -> bool| {
        let in_them = |r: &ReagentDef| body.reagents.get(r.reagent) + body.stomach.get(r.reagent);
        defs.reagents.iter().any(|r| does(r) && in_them(r) > 0)
    };
    let mut out = Vec::new();
    if critical && !at_work(&|r| r.stabilise) {
        out.push(Remedy::Stabilise);
    }
    if body.bleeding.iter().any(|&b| b >= def.bleed.clot_below) {
        out.push(Remedy::StopBleeding);
    }
    let heal = |out: &mut Vec<Remedy>, kind| {
        if !at_work(&|r| heals(r, kind)) {
            out.push(Remedy::Heal(kind));
        }
    };
    for kind in [DamageKind::Brute, DamageKind::Burn] {
        let worst = BodyPart::ALL.map(|p| match kind {
            DamageKind::Brute => body.part(p).brute,
            _ => body.part(p).burn,
        });
        let worst = worst.into_iter().max().unwrap_or(0);
        // Lighter wounds close by themselves, but for the critical.
        if worst >= def.heal.light_below || (critical && worst > 0) {
            out.push(Remedy::Dress(kind));
            heal(&mut out, kind);
        }
    }
    // Less wears off before it harms the organs.
    if body.toxin >= def.liver_toxin.from {
        heal(&mut out, DamageKind::Toxin);
    }
    if body.oxy >= def.brain_oxy.from {
        heal(&mut out, DamageKind::Oxy);
    }
    if is_lying(world, who) && appetite(world, who) >= Appetite::Hungry {
        out.push(Remedy::Feed);
    }
    out
}

fn heals(reagent: &ReagentDef, kind: DamageKind) -> bool {
    reagent.heal.iter().any(|&(k, _)| k == kind)
}

/// Whether an item of `kind` is what `remedy` calls for.
fn fits(defs: &Defs, remedy: Remedy, kind: u16) -> bool {
    let Some(item) = defs.item(kind) else {
        return false;
    };
    let medicine = |does: &dyn Fn(&ReagentDef) -> bool| {
        item.medicine.as_ref().is_some_and(|m| {
            matches!(m.kind, MedicineKind::Pill | MedicineKind::Medipen)
                && m.contents.iter().any(|&(r, _)| does(defs.reagent(r)))
        })
    };
    match remedy {
        Remedy::Stabilise => medicine(&|r| r.stabilise),
        Remedy::Heal(kind) => medicine(&|r| heals(r, kind)),
        Remedy::StopBleeding => item.wound_care.as_ref().is_some_and(|w| w.stops_bleeding),
        Remedy::Dress(kind) => {
            let care = item.wound_care.as_ref();
            care.is_some_and(|w| w.heal.iter().any(|&(k, _)| k == kind))
        }
        Remedy::Feed => item.food.is_some(),
    }
}
