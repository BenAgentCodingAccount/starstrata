//! [`Body`]: a person's injuries (`docs/design/medical.md`, decisions 1–6).
//! Every number comes from [`MedicalDef`]; the body keeps only how hurt
//! each part and organ is.

use bevy_ecs::component::Component;
use serde::{Deserialize, Serialize};

use super::{Abilities, BloodType, BodyPart, DamageKind, Organ, Reagents, Sockets};
use crate::game::defs::{Boost, MedicalDef};

/// One body part's damage, in hundredths of a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PartDamage {
    pub brute: u32,
    pub burn: u32,
}

impl PartDamage {
    /// Brute plus burn.
    pub fn total(self) -> u32 {
        self.brute.saturating_add(self.burn)
    }
}

/// A person's body: the player's and every crew member's. The default is
/// whole and unhurt, with all its blood, of type O+. Damage is in
/// hundredths of a point; blood in hundredths of a unit.
#[derive(Component, Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Body {
    /// Each part's brute and burn, in [`BodyPart::ALL`] order.
    pub parts: [PartDamage; BodyPart::COUNT],
    /// Each organ's damage, in [`Organ::ALL`] order; a limb's is its
    /// part's, and nothing here.
    pub organs: [u32; Organ::COUNT],
    /// Poisoning, on the whole body.
    pub toxin: u32,
    /// Suffocation, on the whole body.
    pub oxy: u32,
    /// Exhaustion: at its most it knocks you down.
    pub stamina: u32,
    /// Ticks left of a knockdown (0: standing).
    pub knocked_ticks: u16,
    /// Breathing from a tank rather than the air around.
    pub internals: bool,
    /// Dead: nothing changes any more (revival comes later).
    pub dead: bool,
    /// Its blood type, set when it is made.
    pub blood_type: BloodType,
    /// Blood lost, below `medical.ron`'s normal volume.
    pub blood_lost: u32,
    /// Each part's bleed, in blood lost per tick, in [`BodyPart::ALL`] order.
    pub bleeding: [u32; BodyPart::COUNT],
    /// Blood of the wrong type in the bloodstream (the reaction lasts
    /// while there is some).
    pub foreign_blood: u32,
    /// Reagents in the bloodstream, at work.
    pub reagents: Reagents,
    /// Swallowed reagents, soaking into the blood.
    pub stomach: Reagents,
    /// The organs and limbs it has ([`super::sockets`]): a missing one is
    /// failed until one is put in.
    #[serde(default)]
    pub sockets: Sockets,
    /// What they come to, kept by [`Body::refresh`].
    #[serde(default)]
    pub abilities: Abilities,
    /// Seconds since it was full, eating taking some off ([`super::hunger`]).
    pub hunger: u32,
    /// Starvation, on the whole body: only eating takes it away.
    pub starved: u32,
    /// What the last good meal still does, and for how many seconds.
    pub boost: Option<(Boost, u32)>,
}

/// How far gone a body is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Unhurt, or hurt too little to slow down.
    Fine,
    /// Hurt enough to walk slower.
    Hurt,
    /// Health at 0 or below: collapsed, getting worse.
    Critical,
    Dead,
}

impl Body {
    /// One part's damage.
    pub fn part(&self, part: BodyPart) -> PartDamage {
        self.parts[part.index()]
    }

    /// Whether it is as whole as a new body (its blood type aside): no
    /// damage, no lost blood, no bleed, nothing going on (hunger and
    /// a good meal are no hurt, nor is a limb long gone).
    pub fn is_unhurt(&self) -> bool {
        self.sockets.0[Organ::Heart.index()].is_some()
            && *self
                == Body {
                    blood_type: self.blood_type,
                    hunger: self.hunger,
                    boost: self.boost,
                    sockets: self.sockets,
                    abilities: self.abilities,
                    ..Body::default()
                }
    }

    /// A whole body of `blood_type`.
    pub fn whole(blood_type: BloodType) -> Self {
        Body {
            blood_type,
            ..Body::default()
        }
    }

    /// Its blood now.
    pub fn blood(&self, def: &MedicalDef) -> u32 {
        def.blood.normal.saturating_sub(self.blood_lost)
    }

    /// Whether any part bleeds.
    pub fn is_bleeding(&self) -> bool {
        self.bleeding.iter().any(|&b| b > 0)
    }

    /// Blood lost each tick, over every part.
    pub fn bleed_rate(&self) -> u32 {
        self.bleeding.iter().sum()
    }

    /// Take in `amount` of blood of `donor`'s type (a transfusion). Blood
    /// of a type this body can't take counts against its loss all the same,
    /// and starts the reaction (`medical.ron`'s `reaction`).
    pub fn transfuse(&mut self, donor: BloodType, amount: u32) {
        if self.dead {
            return;
        }
        self.blood_lost = self.blood_lost.saturating_sub(amount);
        if !donor.can_give_to(self.blood_type) {
            self.foreign_blood = self.foreign_blood.saturating_add(amount);
        }
    }

    /// One organ's damage.
    pub fn organ(&self, organ: Organ) -> u32 {
        match organ.limb() {
            Some(limb) => self.part(limb).total(),
            None => self.organs[organ.index()],
        }
    }

    /// Whether `organ` is missing or has failed (its damage reached its
    /// most).
    pub fn failed(&self, def: &MedicalDef, organ: Organ) -> bool {
        self.is_missing(organ) || self.organ(organ) >= def.organ(organ).max_damage
    }

    /// How much of `organ` still works, in thousandths.
    pub fn organ_permille(&self, def: &MedicalDef, organ: Organ) -> u32 {
        if self.is_missing(organ) {
            return 0;
        }
        let max = def.organ(organ).max_damage;
        (max.saturating_sub(self.organ(organ)) as u64 * 1000 / max as u64) as u32
    }

    /// The damage that counts against health: every part's brute and burn
    /// (but a limb's that was made), toxin, suffocation and starvation.
    pub fn damage(&self) -> u32 {
        let flesh = BodyPart::ALL.into_iter().filter(|&p| !self.is_metal(p));
        let parts = flesh.map(|p| self.part(p).total() as u64).sum::<u64>();
        (parts + self.toxin as u64 + self.oxy as u64 + self.starved as u64).min(i32::MAX as u64)
            as u32
    }

    /// Health: full health less [`Body::damage`]; can go below 0.
    pub fn health(&self, def: &MedicalDef) -> i32 {
        def.health as i32 - self.damage() as i32
    }

    /// Its stage.
    pub fn stage(&self, def: &MedicalDef) -> Stage {
        if self.dead {
            Stage::Dead
        } else if self.health(def) <= 0 {
            Stage::Critical
        } else if def.slow_ticks(self.damage()) > 0 {
            Stage::Hurt
        } else {
            Stage::Fine
        }
    }

    /// Whether it can't act: dead, critical or knocked down.
    pub fn downed(&self, def: &MedicalDef) -> bool {
        self.knocked_ticks > 0 || self.stage(def) >= Stage::Critical
    }

    /// Extra ticks per step for its injuries and for being weak with hunger.
    pub fn slow_ticks(&self, def: &MedicalDef) -> u16 {
        let weak = self.appetite(def) >= super::hunger::Appetite::Weak;
        def.slow_ticks(self.damage()) + if weak { def.hunger.weak_step_ticks } else { 0 }
    }

    /// Take `amount` of `kind`. Brute and burn land on `part`, or spread
    /// evenly over every part when it is `None`; the other kinds are
    /// whole-body and ignore `part`. Nothing hurts the dead.
    pub fn hurt(
        &mut self,
        def: &MedicalDef,
        kind: DamageKind,
        part: Option<BodyPart>,
        amount: u32,
    ) {
        if self.dead || amount == 0 {
            return;
        }
        let whole = def.max_whole_body;
        match (kind, part) {
            (DamageKind::Brute | DamageKind::Burn, Some(part)) => {
                self.hurt_part(def, part, kind, amount)
            }
            (DamageKind::Brute | DamageKind::Burn, None) => {
                let n = BodyPart::COUNT as u32;
                for (i, part) in BodyPart::ALL.into_iter().enumerate() {
                    // The remainder goes to the first parts, one each.
                    let share = amount / n + u32::from((i as u32) < amount % n);
                    self.hurt_part(def, part, kind, share);
                }
            }
            (DamageKind::Toxin, _) => self.toxin = self.toxin.saturating_add(amount).min(whole),
            (DamageKind::Oxy, _) => self.oxy = self.oxy.saturating_add(amount).min(whole),
            (DamageKind::Stamina, _) => {
                self.stamina = self.stamina.saturating_add(amount).min(def.stamina.max);
                if self.stamina >= def.stamina.max && self.knocked_ticks == 0 {
                    self.knocked_ticks = def.stamina.knockdown_ticks;
                }
            }
        }
    }

    /// Brute or burn on one part, up to its most. Brute landing past the
    /// spill point also hurts the part's organs. A limb that is gone takes
    /// none, and one that was made does not bleed.
    fn hurt_part(&mut self, def: &MedicalDef, part: BodyPart, kind: DamageKind, amount: u32) {
        if self.is_gone(part) || amount == 0 {
            return;
        }
        self.wound(def, part, kind, amount);
        if part.socket().is_some() {
            self.refresh(def);
        }
    }

    fn wound(&mut self, def: &MedicalDef, part: BodyPart, kind: DamageKind, amount: u32) {
        let room = def
            .part(part)
            .max_damage
            .saturating_sub(self.part(part).total());
        let amount = amount.min(room);
        let p = &mut self.parts[part.index()];
        if kind == DamageKind::Burn {
            p.burn += amount;
            return;
        }
        let before = p.brute;
        p.brute += amount;
        let past = p.brute.saturating_sub(before.max(def.spill.from));
        let spilled = (past as u64 * def.spill.permille as u64 / 1000) as u32;
        if self.is_metal(part) {
            return;
        }
        for organ in def.organs.iter().filter(|o| o.part == part) {
            self.hurt_organ(def, organ.organ, spilled);
        }
        let b = &def.bleed;
        let cut = self.parts[part.index()]
            .brute
            .saturating_sub(before.max(b.from));
        let opened = (cut as u64 * b.permille as u64 / 1000) as u32;
        let bleed = &mut self.bleeding[part.index()];
        *bleed = bleed.saturating_add(opened).min(b.max_per_part);
    }

    /// Open a bleed of `amount` on `part`, up to `most` there. Nothing
    /// opens on the dead.
    pub fn open_bleed(&mut self, part: BodyPart, amount: u32, most: u32) {
        if !self.dead && !self.is_metal(part) {
            let bleed = &mut self.bleeding[part.index()];
            *bleed = bleed.saturating_add(amount).min(most.max(*bleed));
        }
    }

    /// Damage to one organ (no limb), up to its most.
    pub fn hurt_organ(&mut self, def: &MedicalDef, organ: Organ, amount: u32) {
        if amount == 0 || self.is_missing(organ) || organ.limb().is_some() {
            return;
        }
        let max = def.organ(organ).max_damage;
        let o = &mut self.organs[organ.index()];
        *o = o.saturating_add(amount).min(max);
        self.refresh(def);
    }

    /// Heal up to `amount` of `kind` on `part` (brute and burn, of flesh)
    /// or the whole body.
    pub fn heal(&mut self, def: &MedicalDef, kind: DamageKind, part: BodyPart, amount: u32) {
        if kind.on_parts() && self.is_metal(part) {
            return;
        }
        let p = &mut self.parts[part.index()];
        let value = match kind {
            DamageKind::Brute => &mut p.brute,
            DamageKind::Burn => &mut p.burn,
            DamageKind::Toxin => &mut self.toxin,
            DamageKind::Oxy => &mut self.oxy,
            DamageKind::Stamina => &mut self.stamina,
        };
        if *value == 0 {
            return;
        }
        *value = value.saturating_sub(amount);
        if kind.on_parts() && part.socket().is_some() {
            self.refresh(def);
        }
    }

    /// Heal `amount` of `kind`: brute and burn on the part that has the
    /// most of it (the first in [`BodyPart::ALL`] on a tie), the others
    /// on the whole body.
    pub fn heal_worst(&mut self, def: &MedicalDef, kind: DamageKind, amount: u32) {
        let part = if kind.on_parts() {
            let of = |p: BodyPart| match kind {
                DamageKind::Brute => self.part(p).brute,
                _ => self.part(p).burn,
            };
            let flesh = BodyPart::ALL.into_iter().filter(|&p| !self.is_metal(p));
            flesh.rev().max_by_key(|&p| of(p)).unwrap_or_default()
        } else {
            BodyPart::Chest
        };
        self.heal(def, kind, part, amount);
    }

    /// Mend `amount` of `organ`'s damage, if it grew.
    pub fn heal_organ(&mut self, def: &MedicalDef, organ: Organ, amount: u32) {
        let harm = self.organs[organ.index()];
        if harm > 0 && !self.is_made(organ) {
            self.organs[organ.index()] = harm.saturating_sub(amount);
            self.refresh(def);
        }
    }

    /// What is past its definition's limits, if anything (a save that
    /// was edited): a part, organ or whole-body damage over its most.
    pub fn over_limits(&self, def: &MedicalDef) -> Option<String> {
        if let Some(part) = BodyPart::ALL
            .into_iter()
            .find(|&p| self.part(p).total() > def.part(p).max_damage)
        {
            return Some(format!("its {part:?} hurt past its most"));
        }
        if let Some(organ) = Organ::ALL
            .into_iter()
            .find(|&o| self.organ(o) > def.organ(o).max_damage)
        {
            return Some(format!("its {organ:?} hurt past its most"));
        }
        if self.blood_lost > def.blood.normal {
            return Some("more blood lost than a body holds".into());
        }
        if self.bleeding.iter().any(|&b| b > def.bleed.max_per_part) {
            return Some("a bleed past its fastest".into());
        }
        let whole = [self.toxin, self.oxy]
            .into_iter()
            .any(|d| d > def.max_whole_body);
        (whole || self.stamina > def.stamina.max).then(|| "whole-body damage past its most".into())
    }

    /// Die if health is at the death line, the brain has failed or too
    /// little blood is left. Death ends breathing from a tank and bleeding.
    pub fn check_death(&mut self, def: &MedicalDef) {
        let bled_out = self.blood(def) < def.blood.dead_below;
        if !self.dead
            && (self.health(def) <= def.dead_at || self.failed(def, Organ::Brain) || bled_out)
        {
            self.dead = true;
            self.internals = false;
            self.knocked_ticks = 0;
            self.bleeding = [0; BodyPart::COUNT];
        }
    }
}
