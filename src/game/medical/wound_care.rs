//! Wound care on a body part (`docs/design/medical.md`, decisions 13
//! and 15): bruise packs and sutures heal brute, ointment and burn mesh
//! heal burn, gauze and sutures close a bleed. It goes on the part aimed
//! at if that part needs it, else on the worst part it helps.

use super::{Body, BodyPart, DamageKind};
use crate::game::defs::{MedicalDef, WoundCareDef};

/// How much `part` of `body` needs `care` (0: not at all): the damage it
/// heals there, and a bleed it closes counted high.
fn need(care: &WoundCareDef, body: &Body, part: BodyPart) -> u32 {
    if body.is_metal(part) {
        return 0;
    }
    let p = body.part(part);
    let damage: u32 = care
        .heal
        .iter()
        .map(|(kind, _)| match kind {
            DamageKind::Brute => p.brute,
            DamageKind::Burn => p.burn,
            _ => 0,
        })
        .sum();
    let bleed = if care.stops_bleeding {
        body.bleeding[part.index()].saturating_mul(1000)
    } else {
        0
    };
    damage.saturating_add(bleed)
}

/// The part `care` goes on when aimed at `aimed`: that part if it needs
/// it, else the one that needs it most (the first in [`BodyPart::ALL`] on
/// a tie). `None` when no part needs it.
pub fn part_for(care: &WoundCareDef, body: &Body, aimed: BodyPart) -> Option<BodyPart> {
    if need(care, body, aimed) > 0 {
        return Some(aimed);
    }
    BodyPart::ALL
        .into_iter()
        .rev()
        .max_by_key(|&p| need(care, body, p))
        .filter(|&p| need(care, body, p) > 0)
}

/// Put `care` on `part`: heal what it heals there, close the bleed if it
/// does.
pub fn apply(def: &MedicalDef, care: &WoundCareDef, body: &mut Body, part: BodyPart) {
    for &(kind, amount) in &care.heal {
        body.heal(def, kind, part, amount);
    }
    if care.stops_bleeding {
        body.bleeding[part.index()] = 0;
    }
}
