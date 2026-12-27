//! Read-only view of a body, for the health doll and its status icons
//! (`docs/design/medical.md`, decision 22). Viewports choose the colours,
//! words and pictures.

use bevy_ecs::entity::Entity;

use crate::game::defs::Boost;
use crate::game::engine::GameEngine;
use crate::game::grid::Grids;
use crate::game::medical::exposure::exposure;
use crate::game::medical::gear::{tank_gas, worn};
use crate::game::medical::hunger::Appetite;
use crate::game::medical::{Body, BodyPart, Organ, Stage};

/// One body part on the doll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartHealth {
    pub part: BodyPart,
    /// Brute plus burn, in hundredths of a point.
    pub damage: u32,
    /// The most it takes.
    pub max_damage: u32,
}

impl PartHealth {
    /// How hurt it is, in thousandths of its most.
    pub fn permille(&self) -> u32 {
        (self.damage as u64 * 1000 / self.max_damage.max(1) as u64) as u32
    }
}

/// Something wrong (or worth showing) beside the doll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HealthStatus {
    Dead,
    Critical,
    KnockedDown,
    /// A part bleeds.
    Bleeding,
    /// Low on blood.
    Pale,
    /// Past a reagent's overdose limit.
    Overdose,
    /// No good breath this tick.
    NoBreath,
    /// Unsealed in low pressure.
    Vacuum,
    Cold,
    Hot,
    /// Breathing from a tank.
    Internals,
    /// Drifting free in space.
    Adrift,
    /// Adrift with the suit's thrusters switched on.
    Thrusters,
    /// Eyes failed.
    Blind,
    /// Eyes hurt past half.
    Blurred,
    /// Would eat.
    Hungry,
    /// Weak with hunger.
    Weak,
    /// Being hurt by hunger.
    Starving,
    /// What a good meal does for a while: works faster, heals, aims better.
    Energetic,
    Mending,
    Steady,
}

/// A body, as the HUD shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthView {
    /// Health, in hundredths of a point: full at `max`, critical at 0 or
    /// below.
    pub health: i32,
    pub max: u32,
    pub stage: Stage,
    /// Every part, in [`BodyPart::ALL`] order.
    pub parts: Vec<PartHealth>,
    /// What is wrong, in [`HealthStatus`] order.
    pub statuses: Vec<HealthStatus>,
    /// Gas left in the worn tank, in thousandths of full, when one is worn.
    pub tank_permille: Option<u32>,
}

impl GameEngine {
    /// How `who`'s body is, if they have one.
    pub fn health_of(&self, who: Entity) -> Option<HealthView> {
        let body = self.ecs.get::<Body>(who)?;
        let def = &self.defs().medical;
        let parts = BodyPart::ALL
            .iter()
            .map(|&part| PartHealth {
                part,
                damage: body.part(part).total(),
                max_damage: def.part(part).max_damage,
            })
            .collect();
        let gear = worn(&self.ecs, who);
        let tank_permille = gear.tank.map(|tank| {
            let capacity = self
                .ecs
                .get::<crate::game::world::Item>(tank)
                .and_then(|i| self.defs().item(i.item_type_id))
                .map_or(0, |d| d.gas_capacity);
            (tank_gas(&self.ecs, tank).total() * 1000 / capacity.max(1) as u64) as u32
        });
        Some(HealthView {
            health: body.health(def),
            max: def.health,
            stage: body.stage(def),
            parts,
            statuses: statuses(self, who, body),
            tank_permille,
        })
    }
}

/// What is wrong with `body`, in order.
fn statuses(engine: &GameEngine, who: Entity, body: &Body) -> Vec<HealthStatus> {
    let def = &engine.defs().medical;
    let mut out = Vec::new();
    match body.stage(def) {
        Stage::Dead => return vec![HealthStatus::Dead],
        Stage::Critical => out.push(HealthStatus::Critical),
        Stage::Fine | Stage::Hurt => {}
    }
    if body.knocked_ticks > 0 {
        out.push(HealthStatus::KnockedDown);
    }
    if body.is_bleeding() {
        out.push(HealthStatus::Bleeding);
    }
    if body.blood(def) < def.blood.pale_below {
        out.push(HealthStatus::Pale);
    }
    if crate::game::medical::chemistry::overdosed(&engine.defs().reagents, body) {
        out.push(HealthStatus::Overdose);
    }
    let grids = engine.ecs.resource::<Grids>();
    let now = exposure(&engine.ecs, grids, who, body);
    let adrift = engine
        .ecs
        .get::<crate::game::spacewalk::drift::Drifting>(who);
    let flags = [
        (!now.breath_ok, HealthStatus::NoBreath),
        (now.vacuum, HealthStatus::Vacuum),
        (now.cold && now.burn_per_tick > 0, HealthStatus::Cold),
        (now.hot && now.burn_per_tick > 0, HealthStatus::Hot),
        (body.internals, HealthStatus::Internals),
        (adrift.is_some_and(|d| !d.rcs_armed), HealthStatus::Adrift),
        (adrift.is_some_and(|d| d.rcs_armed), HealthStatus::Thrusters),
        (body.failed(def, Organ::Eyes), HealthStatus::Blind),
    ];
    out.extend(flags.into_iter().filter(|(on, _)| *on).map(|(_, s)| s));
    let eyes = body.organ_permille(def, Organ::Eyes);
    if eyes > 0 && eyes < 500 {
        out.push(HealthStatus::Blurred);
    }
    match body.appetite(def) {
        Appetite::Fed => {}
        Appetite::Hungry => out.push(HealthStatus::Hungry),
        Appetite::Weak => out.push(HealthStatus::Weak),
        Appetite::Starving => out.push(HealthStatus::Starving),
    }
    out.extend(body.boost.map(|(boost, _)| match boost {
        Boost::Energy => HealthStatus::Energetic,
        Boost::Mending => HealthStatus::Mending,
        Boost::Steady => HealthStatus::Steady,
    }));
    out
}
