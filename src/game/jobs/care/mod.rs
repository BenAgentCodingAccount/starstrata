//! Looking after the hurt (`docs/design/care.md`): what would help someone
//! ([`wants`]), who sees to it, given out before all other jobs
//! ([`assign`]), and doing it ([`tend`], [`carry`], [`lie`]).
//!
//! The walking wounded lie down in a bed, and the most skilled at medicine
//! brings what they need, operates, and hangs blood; the collapsed are kept
//! alive where they lie, then taken to a bed. Only the player's people are
//! looked after.

mod apply;
mod assign;
mod carry_out;
mod ordered;
pub(crate) use carry_out::{walk, walk_as, Walk};
pub use ordered::{waiting, Waiting};
mod places;
mod supplies;

pub(super) use assign::{assign, can_be_sent, give, is_caring};
pub(super) use carry_out::{carry, lie, tend};

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::allegiance::allegiance_of;
use crate::game::defs::{Defs, ReagentDef};
use crate::game::medical::hunger::{appetite, Appetite};
use crate::game::medical::orders::orders_of;
use crate::game::medical::surgery::{open_on, OperationKind};
use crate::game::medical::{
    is_lying, Body, BodyPart, DamageKind, IvLine, MedicalOrder, Organ, Stage,
};
use crate::game::read;
use crate::game::sleep::is_asleep;
use crate::game::test_room::Crew;
use crate::game::world::PersistId;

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
    /// Blood from a bag, or a drip the body makes it from.
    Transfuse,
    /// An operation, or what is left of the one begun.
    Operate(OperationKind, Organ),
    /// An operation the player ordered, not begun yet.
    Ordered(OperationKind, Organ),
    /// A medicine that mends this organ.
    HealOrgan(Organ),
    /// Food, for who can't get up for it.
    Feed,
}

impl Remedy {
    /// Whether it can't wait for the medic to be done with someone else.
    pub fn is_urgent(self) -> bool {
        matches!(self, Self::Stabilise | Self::StopBleeding)
    }

    /// The operation it is, if one.
    pub fn operation(self) -> Option<(OperationKind, Organ)> {
        match self {
            Self::Operate(kind, organ) | Self::Ordered(kind, organ) => Some((kind, organ)),
            _ => None,
        }
    }
}

/// What would help `who`, the most pressing first. Small things that get
/// better by themselves are left to it, and no medicine is given twice
/// while the first still works. The dead and those who are not the player's
/// get only the operations ordered on them.
pub(crate) fn wants(world: &World, who: Entity) -> Vec<Remedy> {
    let Some(body) = world.get::<Body>(who) else {
        return Vec::new();
    };
    let has_orders = !orders_of(world, who).is_empty();
    if body.dead || !allegiance_of(world, who).is_player() {
        let open = open_on(world, who).filter(|_| has_orders || !body.dead);
        let open = open.map(|op| Remedy::Operate(op.kind, op.organ));
        let due = || ordered::due(world, who).filter(|_| has_orders);
        let next = open.or_else(|| due().map(|(kind, organ)| Remedy::Ordered(kind, organ)));
        return next.into_iter().collect();
    }
    // Ordered tended, they are treated for every scratch.
    let tend = has_orders && orders_of(world, who).contains(&MedicalOrder::Tend);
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
    if body
        .bleeding
        .iter()
        .any(|&b| b >= def.bleed.clot_below || (tend && b > 0))
    {
        out.push(Remedy::StopBleeding);
    }
    if let Some(op) = open_on(world, who) {
        out.push(Remedy::Operate(op.kind, op.organ));
    }
    if body.blood(def) < def.blood.pale_below
        && world.get::<IvLine>(who).is_none()
        && !at_work(&|r| r.blood > 0)
    {
        out.push(Remedy::Transfuse);
    }
    // Without a working heart or lungs nothing else helps for long.
    let failed = |o: &Organ| match body.is_missing(*o) {
        true => o.limb().is_none(),
        false => body.is_mended_by_surgery(*o) && body.failed(def, *o),
    };
    for organ in Organ::ALL.into_iter().filter(failed) {
        let kind = match body.is_missing(organ) {
            true => OperationKind::Insert,
            false => OperationKind::Repair,
        };
        out.push(Remedy::Operate(kind, organ));
    }
    let heal = |out: &mut Vec<Remedy>, kind| {
        if !at_work(&|r| heals(r, kind)) {
            out.push(Remedy::Heal(kind));
        }
    };
    for kind in [DamageKind::Brute, DamageKind::Burn] {
        let flesh = BodyPart::ALL.into_iter().filter(|&p| !body.is_metal(p));
        let worst = flesh.map(|p| match kind {
            DamageKind::Brute => body.part(p).brute,
            _ => body.part(p).burn,
        });
        let worst = worst.max().unwrap_or(0);
        // Lighter wounds close by themselves, but for the critical.
        if worst >= def.heal.light_below || ((critical || tend) && worst > 0) {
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
    let hurt = |o: &Organ| body.is_mended_by_surgery(*o) && !body.failed(def, *o);
    for organ in Organ::ALL.into_iter().filter(hurt) {
        let harm = 1000 - body.organ_permille(def, organ);
        let from = |least| if tend { 1 } else { least };
        if harm >= from(defs.surgery.operate_from) && !critical {
            out.push(Remedy::Operate(OperationKind::Repair, organ));
        }
        if harm >= from(defs.surgery.medicine_from)
            && !body.is_made(organ)
            && !at_work(&|r| mends(r, organ))
        {
            out.push(Remedy::HealOrgan(organ));
        }
    }
    if has_orders && open_on(world, who).is_none() {
        let due = ordered::due(world, who);
        out.extend(due.map(|(kind, organ)| Remedy::Ordered(kind, organ)));
    }
    // Nobody is fed in their sleep.
    let abed = is_lying(world, who) && !is_asleep(world, who);
    if abed && appetite(world, who) >= Appetite::Hungry {
        out.push(Remedy::Feed);
    }
    out
}

fn heals(reagent: &ReagentDef, kind: DamageKind) -> bool {
    reagent.heal.iter().any(|&(k, _)| k == kind)
}

fn mends(reagent: &ReagentDef, organ: Organ) -> bool {
    reagent.organs.iter().any(|&(o, _)| o == organ.kind())
}

/// The player's crew, by `PersistId`.
fn our_crew(world: &World) -> Vec<Entity> {
    let crew = read::with::<Crew>(world).map(|(e, _)| e);
    let ours = crew.filter(|e| allegiance_of(world, e.id()).is_player());
    let mut ours: Vec<(u64, Entity)> = ours
        .filter_map(|e| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    ours.sort_unstable();
    ours.into_iter().map(|(_, e)| e).collect()
}
