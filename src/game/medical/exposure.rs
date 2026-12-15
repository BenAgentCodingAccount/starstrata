//! What the surroundings do to a body each tick: the air it breathes,
//! vacuum and temperature (`docs/design/medical.md`, decision 8). Read-only,
//! so the medical system and the views share it.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::gear::{tank_gas, worn, Worn};
use super::{Body, Organ};
use crate::game::atmosphere::GasMix;
use crate::game::defs::{Defs, MedicalDef};
use crate::game::grid::Grids;
use crate::game::world::Position;

/// Standard air pressure, in pascals: what a tank's regulator gives.
const TANK_PRESSURE_PA: u64 = 101_325;

/// What a body's surroundings do to it this tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Exposure {
    /// It gets a good breath: enough oxygen, from the air or a tank.
    pub breath_ok: bool,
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

/// Whether air at `pressure_pa` gives `body` a good breath: its oxygen's
/// pressure, cut by how much of the lungs work, reaches the least a breath
/// needs.
fn good_breath(def: &MedicalDef, body: &Body, pressure_pa: u64) -> bool {
    let b = &def.breathing;
    let lungs = body.organ_permille(def, Organ::Lungs) as u64;
    let oxygen = pressure_pa * b.oxygen_permille as u64 / 1000 * lungs / 1000;
    oxygen >= b.min_oxygen_pa as u64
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
    let def = &world.resource::<Defs>().medical;
    let Some(at) = world.get::<Position>(who).copied() else {
        return Exposure::default();
    };
    let air = air_at(grids, at);
    let pressure = air.pressure_pa();
    let raw = def.temperature_burn(air.temperature);
    let low = pressure < def.vacuum.below_pa;
    let gear = (body.internals || low || raw > 0).then(|| worn(world, who));
    let gear = gear.unwrap_or_default();
    let from_tank = internals_tank(world, &gear).filter(|_| body.internals);
    let breath_ok = good_breath(def, body, from_tank.map_or(pressure, |_| TANK_PRESSURE_PA));
    let cold = raw > 0
        && def
            .cold
            .first()
            .is_some_and(|&(below, _)| air.temperature < below);
    let kept_out = if cold { gear.cold_pct } else { gear.heat_pct };
    Exposure {
        breath_ok,
        from_tank,
        vacuum: low && !gear.sealed,
        burn_per_tick: raw * (100 - kept_out) / 100,
        cold,
        hot: raw > 0 && !cold,
        stabilised: super::sleeper::holds(world, grids, who),
    }
}
