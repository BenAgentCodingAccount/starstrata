//! What a sensor can read, as a whole number.

use serde::{Deserialize, Serialize};

use crate::game::atmosphere::Gas;
use crate::game::defs::Defs;
use crate::game::grid::Grid;
use crate::game::laid_nets::beside;
use crate::game::level::Level;
use crate::game::pipes::{LAYERS, TANK};
use crate::game::world::Position;

/// What a sensor reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Sense {
    /// The air's pressure on its tile, in kilopascals.
    #[default]
    Pressure,
    /// Oxygen in the air, in thousandths.
    Oxygen,
    /// Carbon dioxide in the air, in thousandths.
    CarbonDioxide,
    /// The air's temperature, in degrees Celsius.
    Temperature,
    /// How many people are on its tile or close by.
    People,
    /// The pressure in the pipe or tank under or beside it, in kilopascals.
    Pipe,
    /// How full the batteries of the power network beside it are, in
    /// hundredths.
    Batteries,
    /// How full of water the pipe or tank under or beside it is, in
    /// hundredths.
    Water,
}

impl Sense {
    pub const ALL: [Sense; 8] = [
        Sense::Pressure,
        Sense::Oxygen,
        Sense::CarbonDioxide,
        Sense::Temperature,
        Sense::People,
        Sense::Pipe,
        Sense::Batteries,
        Sense::Water,
    ];
}

/// The nearest kilopascal.
fn kpa(pa: u64) -> i32 {
    i32::try_from((pa + 500) / 1000).unwrap_or(i32::MAX)
}

/// What a sensor at `at` set to `sense` reads, with `people` about.
pub(super) fn read(
    defs: &Defs,
    grid: &Grid,
    level: &Level,
    at: Position,
    (sense, people): (Sense, &[Position]),
) -> i32 {
    let mix = level.atmos.mix(at.x, at.y);
    let part = |gas: Gas| {
        let whole = mix.total().max(1);
        i32::try_from(u64::from(mix.amounts[gas.index()]) * 1000 / whole).unwrap_or(0)
    };
    match sense {
        Sense::Pressure => kpa(mix.pressure_pa()),
        Sense::Oxygen => part(Gas::O2),
        Sense::CarbonDioxide => part(Gas::CO2),
        Sense::Temperature => mix.temperature as i32 / 100 - 273,
        Sense::People => {
            let far = defs.signals.people_reach;
            let near = |p: &&Position| {
                p.z == at.z && p.x.abs_diff(at.x) <= far && p.y.abs_diff(at.y) <= far
            };
            people.iter().filter(near).count() as i32
        }
        Sense::Pipe => {
            let mut tiles = std::iter::once(at.xy()).chain(beside(at.xy()));
            let net = tiles.find_map(|tile| {
                let mut layers = std::iter::once(TANK).chain(LAYERS);
                layers.find_map(|layer| grid.pipes.net_at(at.z, tile, layer))
            });
            net.map_or(0, |net| kpa(net.pressure_pa(&defs.pipes)))
        }
        Sense::Water => {
            let def = &defs.pipes;
            let net = crate::game::pipes::water::net_near(&grid.pipes, def, at.z, at.xy());
            let net = net.and_then(|n| grid.pipes.nets.get(n));
            let full = |n: &crate::game::pipes::PipeNet| n.water * 100 / n.capacity(def).max(1);
            net.map_or(0, |net| full(net) as i32)
        }
        Sense::Batteries => {
            let mut tiles = std::iter::once(at.xy()).chain(beside(at.xy()));
            let net = tiles.find_map(|(x, y)| level.power.tiles.network_of(x, y));
            let net = net.and_then(|n| level.power.networks.get(n));
            let full = |n: &crate::game::power::NetworkPower| {
                u64::from(n.stored) * 100 / u64::from(n.storage).max(1)
            };
            net.map_or(0, |net| full(net) as i32)
        }
    }
}
