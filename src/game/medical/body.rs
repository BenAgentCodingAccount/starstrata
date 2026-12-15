//! [`Body`]: a person's injuries (`docs/design/medical.md`, decisions 1–6).
//! Every number comes from [`MedicalDef`]; the body keeps only how hurt
//! each part and organ is.

use bevy_ecs::component::Component;
use serde::{Deserialize, Serialize};

use super::{BodyPart, DamageKind, Organ};
use crate::game::defs::MedicalDef;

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
/// whole and unhurt. Damage is in hundredths of a point.
#[derive(Component, Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Body {
    /// Each part's brute and burn, in [`BodyPart::ALL`] order.
    pub parts: [PartDamage; BodyPart::COUNT],
    /// Each organ's damage, in [`Organ::ALL`] order.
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

    /// One organ's damage.
    pub fn organ(&self, organ: Organ) -> u32 {
        self.organs[organ.index()]
    }

    /// Whether `organ` has failed (its damage reached its most).
    pub fn failed(&self, def: &MedicalDef, organ: Organ) -> bool {
        self.organ(organ) >= def.organ(organ).max_damage
    }

    /// How much of `organ` still works, in thousandths.
    pub fn organ_permille(&self, def: &MedicalDef, organ: Organ) -> u32 {
        let max = def.organ(organ).max_damage;
        (max.saturating_sub(self.organ(organ)) as u64 * 1000 / max as u64) as u32
    }

    /// The damage that counts against health: every part's brute and burn,
    /// toxin and suffocation.
    pub fn damage(&self) -> u32 {
        let parts = self.parts.iter().map(|p| p.total() as u64).sum::<u64>();
        (parts + self.toxin as u64 + self.oxy as u64).min(i32::MAX as u64) as u32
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

    /// Extra ticks per step for its injuries.
    pub fn slow_ticks(&self, def: &MedicalDef) -> u16 {
        def.slow_ticks(self.damage())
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
    /// spill point also hurts the part's organs.
    fn hurt_part(&mut self, def: &MedicalDef, part: BodyPart, kind: DamageKind, amount: u32) {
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
        for organ in def.organs.iter().filter(|o| o.part == part) {
            self.hurt_organ(def, organ.organ, spilled);
        }
    }

    /// Damage to one organ, up to its most.
    pub fn hurt_organ(&mut self, def: &MedicalDef, organ: Organ, amount: u32) {
        let max = def.organ(organ).max_damage;
        let o = &mut self.organs[organ.index()];
        *o = o.saturating_add(amount).min(max);
    }

    /// Heal up to `amount` of `kind` on `part` (brute and burn) or the
    /// whole body.
    pub fn heal(&mut self, kind: DamageKind, part: BodyPart, amount: u32) {
        let p = &mut self.parts[part.index()];
        let value = match kind {
            DamageKind::Brute => &mut p.brute,
            DamageKind::Burn => &mut p.burn,
            DamageKind::Toxin => &mut self.toxin,
            DamageKind::Oxy => &mut self.oxy,
            DamageKind::Stamina => &mut self.stamina,
        };
        *value = value.saturating_sub(amount);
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
        let whole = [self.toxin, self.oxy]
            .into_iter()
            .any(|d| d > def.max_whole_body);
        (whole || self.stamina > def.stamina.max).then(|| "whole-body damage past its most".into())
    }

    /// Die if health is at the death line or the brain has failed. Death
    /// ends breathing from a tank.
    pub fn check_death(&mut self, def: &MedicalDef) {
        if !self.dead && (self.health(def) <= def.dead_at || self.failed(def, Organ::Brain)) {
            self.dead = true;
            self.internals = false;
            self.knocked_ticks = 0;
        }
    }
}
