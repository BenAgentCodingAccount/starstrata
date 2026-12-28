//! Read-only views of a body for people looking at it
//! (`docs/design/medical.md`, decisions 22 and 23): the health analyzer's
//! full readout ([`ScanView`], numbers), and what anyone can see
//! ([`InjuryView`], levels a viewport puts into words).

use bevy_ecs::entity::Entity;

use crate::game::engine::GameEngine;
use crate::game::medical::chemistry::overdosed;
use crate::game::medical::{BloodType, Body, BodyPart, Organ, Reagent, Stage};
use crate::game::read;
use crate::game::world::{Item, PersistId};

/// One body part on a scan: brute and burn, in hundredths of a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartScan {
    pub part: BodyPart,
    pub brute: u32,
    pub burn: u32,
    /// Blood it loses each tick, in hundredths of a unit.
    pub bleeding: u32,
}

/// The health analyzer's readout of a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanView {
    pub health: i32,
    pub max: u32,
    pub stage: Stage,
    pub parts: Vec<PartScan>,
    pub toxin: u32,
    pub oxy: u32,
    pub starved: u32,
    /// Each organ's damage, in thousandths of its most.
    pub organs: Vec<(Organ, u32)>,
    /// Blood now, and a whole body's, in hundredths of a unit.
    pub blood: u32,
    pub blood_normal: u32,
    pub blood_type: BloodType,
    /// Reagents in the blood, in hundredths of a unit.
    pub reagents: Vec<(Reagent, u32)>,
    pub overdosed: bool,
}

/// How bad a kind of damage looks: 0 none, then 1 to 3.
pub type Level = u8;

/// What anyone looking at a body can see, without an analyzer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InjuryView {
    pub brute: Level,
    pub burn: Level,
    pub bleeding: bool,
    pub pale: bool,
    /// Down: critical or knocked down (not dead).
    pub unconscious: bool,
    /// Not breathing: critical or suffocating badly (not dead).
    pub not_breathing: bool,
    pub dead: bool,
}

/// Damage as a level: below a tenth, a third and two thirds of `max`.
fn level(damage: u32, max: u32) -> Level {
    match damage as u64 * 3 / u64::from(max.max(1)) {
        _ if damage == 0 => 0,
        0 => 1,
        1 => 2,
        _ => 3,
    }
}

impl GameEngine {
    /// The entity with `PersistId` `id` that has a body.
    pub fn body_by_id(&self, id: u64) -> Option<Entity> {
        read::with::<Body>(&self.ecs)
            .find(|(e, _)| e.get::<PersistId>().is_some_and(|p| p.0 == id))
            .map(|(e, _)| e.id())
    }

    /// Whether `who` has a health analyzer on them.
    pub fn has_analyzer(&self, who: Entity) -> bool {
        let all = crate::game::equipment::carried(&self.ecs, who);
        let items = all.iter().filter_map(|c| self.ecs.get::<Item>(c.item));
        items
            .filter_map(|i| self.defs().item(i.item_type_id))
            .any(|d| d.scans)
    }

    /// The health analyzer's readout of `who`'s body.
    pub fn scan_of(&self, who: Entity) -> Option<ScanView> {
        let body = self.ecs.get::<Body>(who)?;
        let def = &self.defs().medical;
        Some(ScanView {
            health: body.health(def),
            max: def.health,
            stage: body.stage(def),
            parts: BodyPart::ALL
                .into_iter()
                .map(|part| PartScan {
                    part,
                    brute: body.part(part).brute,
                    burn: body.part(part).burn,
                    bleeding: body.bleeding[part.index()],
                })
                .collect(),
            toxin: body.toxin,
            oxy: body.oxy,
            starved: body.starved,
            organs: Organ::ALL
                .into_iter()
                .map(|o| (o, 1000 - body.organ_permille(def, o)))
                .collect(),
            blood: body.blood(def),
            blood_normal: def.blood.normal,
            blood_type: body.blood_type,
            reagents: body.reagents.present().collect(),
            overdosed: overdosed(&self.defs().reagents, body),
        })
    }

    /// What anyone can see of `who`'s injuries.
    pub fn injuries_of(&self, who: Entity) -> Option<InjuryView> {
        let body = self.ecs.get::<Body>(who)?;
        let def = &self.defs().medical;
        let sum =
            |f: fn(&Body, BodyPart) -> u32| BodyPart::ALL.into_iter().map(|p| f(body, p)).sum();
        let most: u32 = BodyPart::ALL
            .into_iter()
            .map(|p| def.part(p).max_damage)
            .sum();
        let stage = body.stage(def);
        let alive = !body.dead;
        Some(InjuryView {
            brute: level(sum(|b, p| b.part(p).brute), most / 2),
            burn: level(sum(|b, p| b.part(p).burn), most / 2),
            bleeding: alive && body.is_bleeding(),
            pale: alive && body.blood(def) < def.blood.pale_below,
            unconscious: alive && body.downed(def),
            not_breathing: alive && (stage == Stage::Critical || body.oxy >= def.brain_oxy.from),
            dead: body.dead,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damage_levels_rise_by_thirds() {
        assert_eq!(level(0, 300), 0);
        assert_eq!(level(1, 300), 1);
        assert_eq!(level(99, 300), 1);
        assert_eq!(level(100, 300), 2);
        assert_eq!(level(200, 300), 3);
        assert_eq!(level(900, 300), 3);
    }
}
