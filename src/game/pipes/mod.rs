//! Gas in pipes (`docs/design/pipes.md`). Pipes lie under the floor in five
//! layers, each apart from the others; those of one layer that touch share
//! their gas ([`nets`]), with the tanks beside them. Pumps, valves, filters
//! and air supplies stand on the floor between two runs, vents and intakes
//! between a run and the room ([`fittings`]).
//!
//! A pipe holds a mix of gases with its own heat ([`Gases`]), so any layer
//! carries anything. The nets of a grid are kept on it ([`Pipes`]) and
//! found again when its tiles change. Numbers are in `pipes.ron`.

use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::atmosphere::MIX_INTERVAL;
use crate::game::defs::Defs;
use crate::game::grid::Grid;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::world::TileKind;

mod fittings;
mod gases;
mod nets;
mod orders;

pub use fittings::{pipe_name, Device, End, Fitting};
pub use gases::Gases;
pub use nets::{Node, PipeNet, LAYERS, TANK};
pub use orders::SetFitting;

/// A grid's pipes. Saved: the nets with their gas. The rest is found again.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Pipes {
    /// In the order of each one's first node.
    pub nets: Vec<PipeNet>,
    /// Each node's net.
    #[serde(skip)]
    net_of: nets::NetOf,
    /// Everything that works on them.
    #[serde(skip)]
    devices: Vec<Device>,
    /// The tiles they were found on: each level's `generation`. Emptied to
    /// have them found again.
    #[serde(skip)]
    seen: Vec<u64>,
}

impl Pipes {
    /// The net of the pipe of `layer` at `(x, y, z)`, or of the tank there
    /// ([`TANK`]).
    pub fn net_at(&self, z: i16, (x, y): (u16, u16), layer: u8) -> Option<&PipeNet> {
        self.nets.get(*self.net_of.get(&Node { z, y, x, layer })?)
    }

    /// What works on pipes at `(x, y, z)`.
    pub fn device_at(&self, z: i16, at: (u16, u16)) -> Option<&Device> {
        self.devices.iter().find(|d| (d.z, d.at) == (z, at))
    }

    /// Have everything found again on the next tick.
    pub(super) fn look_again(&mut self) {
        self.seen.clear();
    }
}

/// Whether `nets`, read from a save, are as the game keeps them: some
/// nodes in each, in order, on layers there are, none in two.
pub fn are_valid(nets: &[PipeNet]) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    nets.iter().all(|net| {
        !net.nodes.is_empty()
            && net.nodes.is_sorted()
            && net
                .nodes
                .iter()
                .all(|n| (n.layer == TANK || LAYERS.contains(&n.layer)) && seen.insert(*n))
    })
}

/// Whether a tile of `kind` can be set ([`Fitting`]).
pub fn is_fitting(kind: TileKind) -> bool {
    matches!(kind, TileKind::PipeValve | TileKind::GasTank) || MOVERS.contains(&kind)
}

/// What moves gas while it has power (`pipes.ron`, `movers`).
pub const MOVERS: [TileKind; 5] = [
    TileKind::GasPump,
    TileKind::GasFilter,
    TileKind::AirVent,
    TileKind::AirIntake,
    TileKind::AirSupply,
];

/// Find a grid's nets and fittings again if its tiles changed, their gas
/// kept, and what was in pipes now gone let out.
fn find_again(defs: &Defs, grid: &mut Grid) {
    let levels = || grid.levels.iter().map(|(_, l)| l.tile_map.generation());
    if !grid.pipes.seen.is_empty() && levels().eq(grid.pipes.seen.iter().copied()) {
        return;
    }
    let seen = levels().collect();
    let def = &defs.pipes;
    for (_, level) in grid.levels.iter_mut() {
        let map = &level.tile_map;
        let stands = |&(x, y): &(u16, u16)| map.tile(x, y).is_some_and(is_fitting);
        level.fittings.retain(|at, _| stands(at));
    }
    let (mut nets, net_of) = nets::find(&grid.levels);
    let old = std::mem::take(&mut grid.pipes.nets);
    for (node, gas) in nets::pass_on(def, old, &mut nets, &net_of) {
        if let Some(level) = grid.levels.get_mut(node.z) {
            if crate::game::atmosphere::holds_air(&level.tile_map, node.x, node.y) {
                level.atmos.pour(node.x, node.y, gas);
            }
        }
    }
    grid.pipes = Pipes {
        devices: fittings::find(def, &grid.levels, &net_of),
        nets,
        net_of,
        seen,
    };
}

/// Pumps and valves at work, on the ticks the gases of the air mix
/// ([`MIX_INTERVAL`]), each doing that many ticks' work. After the power
/// is shared, before the air moves.
pub fn pipes_system(world: &mut World) {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    with_grids(world, |world, grids| {
        let defs = world.resource::<Defs>();
        for grid in grids.iter_mut() {
            find_again(defs, grid);
            let Pipes { nets, devices, .. } = &mut grid.pipes;
            if tick.is_multiple_of(MIX_INTERVAL) {
                fittings::run(defs, &mut grid.levels, nets, devices);
            }
        }
    });
}

#[cfg(test)]
mod tests;
