//! Gas in pipes (`docs/design/pipes.md`). Pipes lie under the floor in five
//! layers, each apart from the others; those of one layer that touch share
//! their gas ([`nets`]), with the tanks beside them. Pumps, valves, filters
//! and air supplies stand on the floor between two runs, vents and intakes
//! between a run and the room ([`fittings`]).
//!
//! A pipe holds a mix of gases with its own heat ([`Gases`]), so any layer
//! carries anything. The nets of a grid are kept on it ([`Pipes`]) and
//! found again when its tiles change. Numbers are in `pipes.ron`. Water runs
//! in them too ([`water`]).

use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::atmosphere::MIX_INTERVAL;
use crate::game::defs::{Defs, PipesDef};
use crate::game::grid::Grid;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::world::TileKind;

mod fittings;
mod gases;
mod nets;
mod orders;
pub mod water;

pub use fittings::{pipe_name, Device, End, Fitting};
pub use gases::Gases;
pub use nets::{tank, tank_layer, Node, PipeNet, LAYERS, TANK, WATER_TANK};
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
    pub(crate) devices: Vec<Device>,
    /// The tiles they were found on: each level's `built_generation`, or
    /// its `generation` when any is `by_door`. Emptied to have them found
    /// again.
    #[serde(skip)]
    seen: Vec<u64>,
    /// Whether something that moves gas has a door or an airlock behind or
    /// ahead of it: then the room there comes and goes with the door.
    #[serde(skip)]
    by_door: bool,
    /// Every node there is, each with whether it is a riser's: while these
    /// stay, so do the nets, whatever else changes on the tiles.
    #[serde(skip)]
    there: Vec<(Node, bool)>,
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
        self.there.clear();
    }
}

/// Whether `nets`, read from a save, are as the game keeps them: some
/// nodes in each, in order, on layers there are, none in two.
pub fn are_valid(nets: &[PipeNet]) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    nets.iter().all(|net| {
        !net.nodes.is_empty()
            && net.nodes.is_sorted()
            && net.nodes.iter().all(|n| {
                ([TANK, WATER_TANK].contains(&n.layer) || LAYERS.contains(&n.layer))
                    && seen.insert(*n)
            })
    })
}

/// Whether a tile of `kind` can be set ([`Fitting`]).
pub fn is_fitting(kind: TileKind) -> bool {
    matches!(
        kind,
        TileKind::PipeValve | TileKind::GasTank | TileKind::WaterTank
    ) || MOVERS.contains(&kind)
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
    let now = |grid: &Grid| -> Vec<u64> {
        let of = match grid.pipes.by_door {
            true => crate::game::world::TileMap::generation,
            false => crate::game::world::TileMap::built_generation,
        };
        grid.levels.iter().map(|(_, l)| of(&l.tile_map)).collect()
    };
    if !grid.pipes.seen.is_empty() && now(grid) == grid.pipes.seen {
        return;
    }
    let def = &defs.pipes;
    for (_, level) in grid.levels.iter_mut() {
        let map = &level.tile_map;
        let stands = |&(x, y): &(u16, u16)| map.tile(x, y).is_some_and(is_fitting);
        level.fittings.retain(|at, _| stands(at));
    }
    let there = nets::nodes(&grid.levels);
    if there != grid.pipes.there || grid.pipes.net_of.is_empty() {
        relay(def, grid, there);
    }
    grid.pipes.devices = fittings::find(def, &grid.levels, &grid.pipes.net_of);
    grid.pipes.by_door = fittings::any_by_door(&grid.levels, &grid.pipes.devices);
    grid.pipes.seen = now(grid);
}

/// The pipes changed: find the nets again.
fn relay(def: &PipesDef, grid: &mut Grid, there: Vec<(Node, bool)>) {
    let (mut nets, net_of) = nets::find(def, &grid.levels, &there);
    let old = std::mem::take(&mut grid.pipes.nets);
    for (node, gas) in nets::pass_on(def, old, &mut nets, &net_of) {
        if let Some(level) = grid.levels.get_mut(node.z) {
            if crate::game::atmosphere::holds_air(&level.tile_map, node.x, node.y) {
                level.atmos.pour(node.x, node.y, gas);
            }
        }
    }
    grid.pipes.nets = nets;
    grid.pipes.net_of = net_of;
    grid.pipes.there = there;
}

/// Fill what each air supply of `grid` feeds with good air, and the pipes
/// and tanks its ice melters are on with water, as if they had run for
/// long: for a scene's start.
pub fn charge(defs: &Defs, grid: &mut Grid) {
    find_again(defs, grid);
    let def = &defs.pipes;
    let pipes = &mut grid.pipes;
    for device in &pipes.devices {
        let (Some(mover), End::Net(net, _)) = (def.mover(device.kind), device.to) else {
            continue;
        };
        let net = &mut pipes.nets[net];
        if mover.makes > 0 && net.gas.total() == 0 {
            let room = u64::from(crate::game::atmosphere::ROOM_TEMPERATURE);
            let n = Gases::amount_for(u64::from(mover.kpa) * 1000, net.volume(def), room);
            net.gas = Gases::fresh(n);
        }
    }
    for (z, level) in grid.levels.iter_mut() {
        let width = usize::from(level.tile_map.width());
        let tiles = level.tile_map.cells().0.iter().enumerate();
        let melters = tiles.filter(|(_, k)| **k == TileKind::WaterMelter);
        let place = |(idx, _)| ((idx % width) as u16, (idx / width) as u16);
        for at in melters.map(place).collect::<Vec<(u16, u16)>>() {
            level.melters.insert(at, def.water.melter_ml);
            if let Some(net) = water::net_near(pipes, def, z, at) {
                pipes.nets[net].water = pipes.nets[net].capacity(def);
            }
        }
    }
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
            if tick.is_multiple_of(MIX_INTERVAL) {
                water::melt(defs, &mut grid.levels, &mut grid.pipes);
                let Pipes { nets, devices, .. } = &mut grid.pipes;
                fittings::run(defs, &mut grid.levels, nets, devices);
            }
        }
    });
}

#[cfg(test)]
mod tests;
