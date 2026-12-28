//! Reagents at work in a body (`docs/design/medical.md`, decision 11):
//! swallowed reagents soak from the stomach into the blood, and each one
//! in the blood does what `reagents.ron` says, overdoses past its limit,
//! and is used up.

use super::{Body, Organ, Reagent, Reagents};
use crate::game::defs::{MedicalDef, ReagentDef};

/// What the reagents in the blood do this tick beyond healing, for the
/// rest of the tick of life.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Effects {
    /// A critical body doesn't get worse.
    pub stabilised: bool,
    /// A failed heart doesn't starve the body of air.
    pub heart_supported: bool,
}

/// One tick of the reagents in `body`, by `chems` (one per reagent, in
/// [`Reagent::ALL`] order).
pub fn metabolise(def: &MedicalDef, chems: &[ReagentDef], body: &mut Body) -> Effects {
    absorb(def, body);
    let mut effects = Effects::default();
    if body.reagents.is_empty() {
        return effects;
    }
    let present: Reagents = body.reagents;
    for (reagent, amount) in present.present() {
        let chem = &chems[reagent.index()];
        act(def, chem, body);
        effects.stabilised |= chem.stabilise;
        effects.heart_supported |= chem.heart_support;
        if chem.overdose > 0 && amount > chem.overdose {
            for &(kind, harm) in &chem.overdose_harm {
                body.hurt(def, kind, None, harm);
            }
        }
        purge(chem, reagent, body);
    }
    for reagent in Reagent::ALL {
        body.reagents
            .remove(reagent, chems[reagent.index()].metabolism);
    }
    effects
}

/// Swallowed reagents soak into the blood, each at the absorb rate.
fn absorb(def: &MedicalDef, body: &mut Body) {
    if body.stomach.is_empty() {
        return;
    }
    for reagent in Reagent::ALL {
        let moved = body.stomach.remove(reagent, def.absorb_per_tick);
        body.reagents.add(reagent, moved);
    }
}

/// One reagent's healing, mending, blood-making and clotting.
fn act(def: &MedicalDef, chem: &ReagentDef, body: &mut Body) {
    for &(kind, amount) in &chem.heal {
        body.heal_worst(def, kind, amount);
    }
    for &(kind, amount) in &chem.organs {
        for organ in Organ::ALL.into_iter().filter(|o| o.kind() == kind) {
            body.heal_organ(def, organ, amount);
        }
    }
    body.blood_lost = body.blood_lost.saturating_sub(chem.blood);
    if chem.clot > 0 {
        for rate in body.bleeding.iter_mut() {
            *rate = rate.saturating_sub(chem.clot);
        }
    }
}

/// A purging reagent clears every other one.
fn purge(chem: &ReagentDef, reagent: Reagent, body: &mut Body) {
    if chem.purge == 0 {
        return;
    }
    for other in Reagent::ALL.into_iter().filter(|&r| r != reagent) {
        body.reagents.remove(other, chem.purge);
    }
}

/// Whether `body` is past the overdose limit of anything in its blood.
pub fn overdosed(chems: &[ReagentDef], body: &Body) -> bool {
    body.reagents.present().any(|(reagent, amount)| {
        let limit = chems[reagent.index()].overdose;
        limit > 0 && amount > limit
    })
}
