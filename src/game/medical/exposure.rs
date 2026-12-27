//! What the surroundings do to a body each tick: the air it breathes (its
//! oxygen and carbon dioxide), vacuum and temperature (`docs/design/medical.md`, decision 8). Read-only,
//! so the medical system and the views share it.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::gear::{tank_gas, worn, Worn};
use super::{Body, Organ};
use crate::game::atmosphere::{Gas, GasMix};
use crate::game::defs::{Defs, MedicalDef};
use crate::game::grid::Grids;
use crate::game::spacewalk::drift::Drifting;
use crate::game::world::Position;

/// Standard air pressure, in pascals: what a tank's regulator gives.
const TANK_PRESSURE_PA: u64 = 101_325;

/// The pressure of `gas` in what `who` breathes: the tile's air, or what
/// the tank gives at its regulator's pressure.
fn breathed_pa(air: &GasMix, tank: Option<GasMix>, gas: Gas) -> u64 {
    match tank {
        Some(t) if t.total() > 0 => TANK_PRESSURE_PA * u64::from(t.amount(gas)) / t.total(),
        Some(_) => 0,
        None => air.partial_pa(gas),
    }
}

/// What a body's surroundings do to it this tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Exposure {
    /// It gets a good breath: enough oxygen, from the air or a tank.
    pub breath_ok: bool,
    /// Suffocation each tick from too much carbon dioxide in what it
    /// breathes ([`crate::game::defs::BreathingDef::hypercapnia`]); while
    /// any, a breath does no good.
    pub co2_oxy_per_tick: u32,
    /// Breathing it in, the carbon dioxide is too much to recover from.
    pub hypercapnia: bool,
    /// It breathes from its tank this tick.
    pub from_tank: Option<Entity>,
    /// Unsealed in low pressure.
    pub vacuum: bool,
    /// Burn each tick from cold or heat, after protection.
    pub burn_per_tick: u32,
    /// The tile is cold enough to hurt (before protection).
    pub cold: bool,
    /// The tile is hot enough to hurt (before protection).
    pub hot: bool,
    /// It lies in a powered sleeper: a critical body gets no worse.
    pub stabilised: bool,
}

/// The gas on the tile at `at`: none off any level.
pub fn air_at(grids: &Grids, at: Position) -> GasMix {
    grids
        .get(at.grid)
        .and_then(|g| g.level(at.z))
        .filter(|l| at.x < l.atmos.width() && at.y < l.atmos.height())
        .map_or_else(GasMix::empty, |l| l.atmos.mix(at.x, at.y))
}

/// Whether `oxygen_pa` of oxygen gives `body` a good breath: cut by how
/// much of the lungs work, it reaches the least a breath needs.
fn good_breath(def: &MedicalDef, body: &Body, oxygen_pa: u64) -> bool {
    let lungs = body.organ_permille(def, Organ::Lungs) as u64;
    oxygen_pa * lungs / 1000 >= def.breathing.min_oxygen_pa as u64
}

/// The tank `who` breathes from on internals, if they can: a breath mask
/// worn and a tank with gas in it.
pub fn internals_tank(world: &World, gear: &Worn) -> Option<Entity> {
    let tank = gear.tank.filter(|_| gear.breath_mask)?;
    (tank_gas(world, tank).total() > 0).then_some(tank)
}

/// What the tile `who` stands on, and their gear, do to `body` this tick.
/// Their gear is read only when it matters (internals on, low pressure, a
/// hurtful temperature), so a body in good air costs little.
pub fn exposure(world: &World, grids: &Grids, who: Entity, body: &Body) -> Exposure {
    let Some(at) = world.get::<Position>(who).copied() else {
        if world.get::<Drifting>(who).is_some() {
            return exposure_in(world, who, body, GasMix::empty());
        }
        return Exposure::default();
    };
    Exposure {
        stabilised: super::sleeper::holds(world, grids, who),
        ..exposure_at(world, grids, who, body, at)
    }
}

/// What the tile `at` would do to `body`, `who` wearing what they wear: as
/// [`exposure`], wherever they stand, and never in a sleeper.
pub fn exposure_at(
    world: &World,
    grids: &Grids,
    who: Entity,
    body: &Body,
    at: Position,
) -> Exposure {
    exposure_in(world, who, body, air_at(grids, at))
}

/// What `air` round `who` would do to `body`, dressed as they are.
fn exposure_in(world: &World, who: Entity, body: &Body, air: GasMix) -> Exposure {
    let def = &world.resource::<Defs>().medical;
    let dressed = gear_matters(def, &air, body).then(|| dressed(world, who));
    exposure_dressed(def, &air, body, &dressed.unwrap_or_default())
}

/// Whether what someone wears changes what `air` does to `body`: they
/// breathe from a tank, or the pressure is low, or the cold or heat burns.
pub fn gear_matters(def: &MedicalDef, air: &GasMix, body: &Body) -> bool {
    body.internals
        || air.pressure_pa() < def.vacuum.below_pa
        || def.temperature_burn(air.temperature) > 0
}

/// What someone wears, read once: what their gear does, and the tank they
/// could breathe from ([`internals_tank`]) with the gas in it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Dressed {
    pub gear: Worn,
    pub tank: Option<(Entity, GasMix)>,
}

/// What `who` wears now.
pub fn dressed(world: &World, who: Entity) -> Dressed {
    let gear = worn(world, who);
    let tank = internals_tank(world, &gear).map(|t| (t, tank_gas(world, t)));
    Dressed { gear, tank }
}

/// What `air` does to `body`, dressed as `dressed`: the maths of
/// [`exposure_at`], with nothing read from the world.
pub fn exposure_dressed(
    def: &MedicalDef,
    air: &GasMix,
    body: &Body,
    dressed: &Dressed,
) -> Exposure {
    let air = *air;
    let gear = dressed.gear;
    let raw = def.temperature_burn(air.temperature);
    let low = air.pressure_pa() < def.vacuum.below_pa;
    let on_tank = dressed.tank.filter(|_| body.internals);
    let from_tank = on_tank.map(|(t, _)| t);
    let tank = on_tank.map(|(_, gas)| gas);
    let breath_ok = good_breath(def, body, breathed_pa(&air, tank, Gas::O2));
    let co2_oxy_per_tick = def
        .breathing
        .hypercapnia_per_tick(breathed_pa(&air, tank, Gas::CO2));
    let cold = raw > 0
        && def
            .cold
            .first()
            .is_some_and(|&(below, _)| air.temperature < below);
    let kept_out = if cold { gear.cold_pct } else { gear.heat_pct };
    Exposure {
        breath_ok,
        co2_oxy_per_tick,
        hypercapnia: co2_oxy_per_tick > 0,
        from_tank,
        vacuum: low && !gear.sealed,
        burn_per_tick: raw * (100 - kept_out) / 100,
        cold,
        hot: raw > 0 && !cold,
        stabilised: false,
    }
}

impl Exposure {
    /// Nothing here hurts: a good breath, no carbon dioxide to speak of,
    /// no vacuum and no burn.
    pub fn harmless(&self) -> bool {
        self.breath_ok && !self.hypercapnia && !self.vacuum && self.burn_per_tick == 0
    }
}
