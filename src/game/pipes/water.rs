//! Water in pipes. A net holds water beside its gas, as much as its pipes
//! and water tanks take ([`capacity`]), all of it to be had anywhere along
//! the net at once: nothing flows. Ice melters fill it ([`melt`]); what
//! needs water draws it from the pipe under or beside itself ([`draw`]),
//! the green one for choice (`water_pipe` in `pipes.ron`).
//!
//! Amounts are millilitres. A pipe or tank that is taken down loses its
//! share.

use super::nets::{beside, Node, PipeNet, TANK, WATER_TANK};
use super::Pipes;
use crate::game::atmosphere::MIX_INTERVAL;
use crate::game::defs::{Defs, PipesDef};
use crate::game::level::{Level, Levels};
use crate::game::world::{TileKind, TileState};

/// How much water `node` takes.
pub(super) fn room(node: &Node, def: &PipesDef) -> u64 {
    u64::from(match node.layer {
        TANK => 0,
        WATER_TANK => def.water.tank_ml,
        _ => def.water.pipe_ml,
    })
}

impl PipeNet {
    /// The most water it holds, in millilitres.
    pub fn capacity(&self, def: &PipesDef) -> u64 {
        self.nodes.iter().map(|n| room(n, def)).sum()
    }
}

/// The net something at `at` on level `z` has its water from: a tank there,
/// else the pipe under it, else one beside it; on each tile the green pipe
/// first, then the lowest.
pub fn net_near(pipes: &Pipes, def: &PipesDef, z: i16, at: (u16, u16)) -> Option<usize> {
    let mut near = std::iter::once(at).chain(beside(at));
    near.find_map(|(x, y)| {
        let first = [WATER_TANK, def.water.pipe];
        let mut layers = first.into_iter().chain(super::LAYERS);
        layers.find_map(|layer| pipes.net_of.get(&Node { z, y, x, layer }).copied())
    })
}

/// Take up to `ml` of water for something at `at` on level `z`; how much
/// there was.
pub fn draw(pipes: &mut Pipes, def: &PipesDef, z: i16, at: (u16, u16), ml: u64) -> u64 {
    let Some(net) = net_near(pipes, def, z, at) else {
        return 0;
    };
    let water = &mut pipes.nets[net].water;
    let got = ml.min(*water);
    *water -= got;
    got
}

/// Whether the melter at `at` of `level` is switched on and has power.
pub fn melter_runs(level: &Level, (x, y): (u16, u16)) -> bool {
    level.tile_map.tile(x, y) == Some(TileKind::WaterMelter)
        && level.tile_map.state(x, y) != Some(TileState::Machine { on: false })
        && level.power.powered.binary_search(&(x, y)).is_ok()
}

/// How many more pieces of ice the melter at `at` of `level` takes.
pub fn melter_room(level: &Level, def: &PipesDef, at: (u16, u16)) -> u16 {
    if level.tile_map.tile(at.0, at.1) != Some(TileKind::WaterMelter) {
        return 0;
    }
    let ice = level.melters.get(&at).copied().unwrap_or(0);
    let room = def.water.melter_ml.saturating_sub(ice) / def.water.ice_ml;
    u16::try_from(room).unwrap_or(u16::MAX)
}

/// Whether the melter at `at` could do with ice: it runs, has little left,
/// and what it fills is not half full.
pub fn melter_wants(
    level: &Level,
    pipes: &Pipes,
    def: &PipesDef,
    (z, at): (i16, (u16, u16)),
) -> bool {
    let ice = level.melters.get(&at).copied().unwrap_or(0);
    let net = net_near(pipes, def, z, at).map(|n| &pipes.nets[n]);
    ice < def.water.ice_ml
        && melter_runs(level, at)
        && net.is_some_and(|n| n.water * 2 < n.capacity(def))
}

/// The ice in every melter that runs goes into the water it is on.
pub(super) fn melt(defs: &Defs, levels: &mut Levels, pipes: &mut Pipes) {
    let def = &defs.pipes;
    for (z, level) in levels.iter_mut() {
        let at: Vec<(u16, u16)> = level.melters.keys().copied().collect();
        for at in at {
            if level.tile_map.tile(at.0, at.1) != Some(TileKind::WaterMelter) {
                level.melters.remove(&at);
                continue;
            }
            let Some(net) = net_near(pipes, def, z, at).filter(|_| melter_runs(level, at)) else {
                continue;
            };
            let net = &mut pipes.nets[net];
            let room = net.capacity(def).saturating_sub(net.water);
            let most = u64::from(def.water.melt_per_tick) * MIX_INTERVAL;
            let Some(ice) = level.melters.get_mut(&at) else {
                continue;
            };
            let ml = most.min(room).min(u64::from(*ice));
            *ice -= ml as u32;
            net.water += ml;
            if *ice == 0 {
                level.melters.remove(&at);
            }
        }
    }
}
