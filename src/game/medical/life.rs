//! One tick of a living body (`docs/design/medical.md`, decisions 6–8):
//! breathing, exposure, its organs at work, and slow healing. Pure: the
//! medical system gathers what the world does to the body ([`Exposure`])
//! and hands it here.

use super::chemistry::{metabolise, Effects};
use super::exposure::Exposure;
use super::{Body, BodyPart, DamageKind, Organ, Stage};
use crate::game::defs::{MedicalDef, ReagentDef};

/// What a tick of life goes by: the body's numbers and the reagents'.
#[derive(Clone, Copy)]
pub struct Rules<'a> {
    pub body: &'a MedicalDef,
    pub reagents: &'a [ReagentDef],
}

/// One tick of `body` under `exposure`; `bed` is the bed it lies in,
/// `tick` the tick count (bleeds clot on a rhythm of it). The dead don't
/// change.
pub fn live(rules: Rules, body: &mut Body, exposure: &Exposure, bed: Bed, tick: u64) {
    if body.dead {
        return;
    }
    let def = rules.body;
    recover_stamina(def, body);
    let effects = metabolise(def, rules.reagents, body);
    breathe(def, body, exposure, effects);
    bleed(def, body, tick);
    react(def, body);
    if exposure.vacuum {
        body.hurt(def, DamageKind::Brute, None, def.vacuum.brute_per_tick);
    }
    body.hurt(def, DamageKind::Burn, None, exposure.burn_per_tick);
    organs_at_work(def, body);
    if body.stage(def) < Stage::Critical {
        heal_light_wounds(def, body, bed);
    }
    body.check_death(def);
}

/// A knockdown wears off; stamina comes back.
fn recover_stamina(def: &MedicalDef, body: &mut Body) {
    body.knocked_ticks = body.knocked_ticks.saturating_sub(1);
    let regen = def.stamina.regen_per_tick * u32::from(body.abilities.pulse) / 1000;
    body.heal(def, DamageKind::Stamina, BodyPart::Chest, regen);
}

/// Suffocation: recovered with a good breath (one without too much carbon
/// dioxide in it), gained without one or with that carbon dioxide, and
/// gained anyway while critical or with a failed heart (unless a reagent
/// stabilises the body or supports the heart). A critical body breathes
/// too shallowly to recover.
fn breathe(def: &MedicalDef, body: &mut Body, exposure: &Exposure, effects: Effects) {
    let b = &def.breathing;
    let critical = body.stage(def) == Stage::Critical;
    if !exposure.breath_ok {
        body.hurt(def, DamageKind::Oxy, None, b.suffocate_per_tick);
    } else if !critical && !exposure.hypercapnia {
        body.heal(def, DamageKind::Oxy, BodyPart::Chest, b.recover_per_tick);
    }
    body.hurt(def, DamageKind::Oxy, None, exposure.co2_oxy_per_tick);
    if body.failed(def, Organ::Heart) && !effects.heart_supported {
        body.hurt(def, DamageKind::Oxy, None, def.heart_failure_oxy_per_tick);
    }
    let stabilised = effects.stabilised || exposure.stabilised;
    if body.stage(def) == Stage::Critical && !stabilised {
        body.hurt(def, DamageKind::Oxy, None, def.critical_oxy_per_tick);
    }
}

/// Bleeding drains blood, and small bleeds clot; blood comes back while
/// nothing bleeds. Too little blood suffocates (the blood carries the air).
fn bleed(def: &MedicalDef, body: &mut Body, tick: u64) {
    let b = &def.bleed;
    let lost = body.bleed_rate();
    body.blood_lost = body.blood_lost.saturating_add(lost).min(def.blood.normal);
    if (tick + 1).is_multiple_of(u64::from(b.clot_every)) {
        for rate in body.bleeding.iter_mut().filter(|r| **r < b.clot_below) {
            *rate = rate.saturating_sub(1);
        }
    }
    if lost == 0 {
        // A better heart makes more: what is less than one adds up.
        let made = def.blood.regen_per_tick * u32::from(body.abilities.pulse);
        let odd = u64::from(made % 1000) > tick * 617 % 1000;
        let made = made / 1000 + u32::from(odd);
        body.blood_lost = body.blood_lost.saturating_sub(made);
    }
    let oxy = def.low_blood_oxy(body.blood(def));
    body.hurt(def, DamageKind::Oxy, None, oxy);
}

/// Wrong-type blood: toxin and harm to the liver and heart while it is in
/// the bloodstream, as it clears.
fn react(def: &MedicalDef, body: &mut Body) {
    if body.foreign_blood == 0 {
        return;
    }
    let r = &def.reaction;
    let share = |permille: u32| (body.foreign_blood as u64 * permille as u64 / 1000) as u32;
    let (toxin, organ) = (share(r.toxin_permille).max(1), share(r.organ_permille));
    body.hurt(def, DamageKind::Toxin, None, toxin);
    body.hurt_organ(def, Organ::Liver, organ);
    body.hurt_organ(def, Organ::Heart, organ);
    body.foreign_blood = body.foreign_blood.saturating_sub(r.clear_per_tick);
}

/// Suffocation hurts the brain, toxin the liver; the liver clears toxin
/// as well as it still works.
fn organs_at_work(def: &MedicalDef, body: &mut Body) {
    if body.oxy >= def.brain_oxy.from {
        body.hurt_organ(def, Organ::Brain, def.brain_oxy.per_tick);
    }
    if body.toxin >= def.liver_toxin.from {
        body.hurt_organ(def, Organ::Liver, def.liver_toxin.per_tick);
    }
    let liver = u32::from(body.abilities.filter);
    let cleared = def.toxin_clear_per_tick * liver / 1000;
    body.heal(def, DamageKind::Toxin, BodyPart::Chest, cleared);
}

/// The bed a body lies in: none, a bunk, or a medical bed (faster).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bed {
    No,
    Bunk,
    Medical,
}

/// Light brute and burn heal on their own, faster in a bed.
fn heal_light_wounds(def: &MedicalDef, body: &mut Body, bed: Bed) {
    let h = &def.heal;
    let rate = match bed {
        Bed::No => h.per_tick,
        Bed::Bunk => h.bed_per_tick,
        Bed::Medical => h.medical_bed_per_tick,
    };
    for part in BodyPart::ALL {
        let p = body.part(part);
        if p.brute > 0 && p.brute < h.light_below {
            body.heal(def, DamageKind::Brute, part, rate);
        }
        if p.burn > 0 && p.burn < h.light_below {
            body.heal(def, DamageKind::Burn, part, rate);
        }
    }
}
