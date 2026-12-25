//! Which pipes join up: runs of one layer side by side, tanks beside them,
//! and risers carrying every layer up and down between levels. When the
//! tiles change, the gas goes with the pipes it was in; what was in a pipe
//! that is gone comes out onto its tile.

use serde::{Deserialize, Serialize};

use super::{Fitting, Gases};
use crate::game::defs::PipesDef;
pub use crate::game::laid_nets::Node;
pub(super) use crate::game::laid_nets::{beside, NetOf};
use crate::game::laid_nets::{run_on, Family};
use crate::game::level::Levels;
use crate::game::world::{SubfloorKind, TileKind, TileMap};

/// The layer of a gas tank's node: it is on none of its own.
pub const TANK: u8 = 0;

/// The same for a water tank's.
pub const WATER_TANK: u8 = 100;

/// The pipe layers there are, counted from 1.
pub const LAYERS: std::ops::RangeInclusive<u8> = 1..=5;

/// Pipes, with tanks as nodes of their own ([`TANK`]).
const PIPES: Family = Family {
    layer: SubfloorKind::pipe_layer,
    layers: (1, 5),
    own: &[(TileKind::GasTank, TANK), (TileKind::WaterTank, WATER_TANK)],
};

/// How much `node` holds.
fn volume(node: &Node, def: &PipesDef) -> u64 {
    u64::from(match node.layer {
        TANK => def.tank_volume,
        WATER_TANK => 0,
        _ => def.pipe_volume,
    })
}

/// Pipes and tanks that share their gas.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PipeNet {
    /// In order; never empty.
    pub nodes: Vec<Node>,
    pub gas: Gases,
    /// Millilitres of water ([`super::water`]).
    pub water: u64,
}

impl PipeNet {
    /// How much it holds, in thousandths of a tile.
    pub fn volume(&self, def: &PipesDef) -> u64 {
        self.nodes.iter().map(|n| volume(n, def)).sum()
    }

    pub fn pressure_pa(&self, def: &PipesDef) -> u64 {
        self.gas.pressure_pa(self.volume(def))
    }
}

/// The layer of pipe a tank joins: the one `chosen`, else, beside it, the
/// one it `likes`, else the lowest there is.
pub fn tank_layer(
    map: &TileMap,
    at: (u16, u16),
    chosen: Option<u8>,
    likes: Option<u8>,
) -> Option<u8> {
    let there = || beside(at).flat_map(|(x, y)| PIPES.on(map, x, y));
    let liked = || there().find(|&l| Some(l) == likes);
    chosen.or_else(liked).or_else(|| there().min())
}

/// The layer the node of a tank of `kind` is on, and the pipe it likes.
pub fn tank(def: &PipesDef, kind: TileKind) -> Option<(u8, Option<u8>)> {
    match kind {
        TileKind::GasTank => Some((TANK, None)),
        TileKind::WaterTank => Some((WATER_TANK, Some(def.water.pipe))),
        _ => None,
    }
}

/// Every node of the grid, in order, each with whether it is a riser's.
pub(super) fn nodes(levels: &Levels) -> Vec<(Node, bool)> {
    PIPES.nodes(levels)
}

/// The nodes `node` shares its gas with, there or not.
fn joined(def: &PipesDef, levels: &Levels, node: Node) -> Vec<Node> {
    let Some(level) = levels.get(node.z) else {
        return Vec::new();
    };
    let map = &level.tile_map;
    let at = (node.x, node.y);
    let chosen = |at| level.fittings.get(&at).and_then(|f: &Fitting| f.from);
    let on = |(x, y), layer| Node {
        x,
        y,
        layer,
        ..node
    };
    // The tank at a tile: its node's layer, and the pipe it joins.
    let tank_at = |at: (u16, u16)| {
        let (own, likes) = tank(def, map.tile(at.0, at.1)?)?;
        Some((own, tank_layer(map, at, chosen(at), likes)?))
    };
    if !LAYERS.contains(&node.layer) {
        let layer = tank_at(at).map(|(_, layer)| layer).into_iter();
        return layer
            .flat_map(|l| beside(at).map(move |at| on(at, l)))
            .collect();
    }
    let mut out = run_on(levels, node);
    out.extend(beside(at).filter_map(|at| {
        let (own, layer) = tank_at(at)?;
        (layer == node.layer).then(|| on(at, own))
    }));
    out
}

/// The nets `there` form in a grid, empty, in the order of each one's first
/// node; and the net of each node.
pub(super) fn find(
    def: &PipesDef,
    levels: &Levels,
    there: &[(Node, bool)],
) -> (Vec<PipeNet>, NetOf) {
    let (nets, net_of) = PIPES.nets(levels, there, |node| joined(def, levels, node));
    let empty = |nodes| PipeNet {
        nodes,
        gas: Gases::default(),
        water: 0,
    };
    (nets.into_iter().map(empty).collect(), net_of)
}

/// Share the gas of `old` nets out over `nets`, each node taking what was
/// in it with it. What was in a node that is gone comes back, with it.
pub(super) fn pass_on(
    def: &PipesDef,
    old: Vec<PipeNet>,
    nets: &mut [PipeNet],
    net_of: &NetOf,
) -> Vec<(Node, Gases)> {
    let mut lost = Vec::new();
    for PipeNet {
        nodes,
        mut gas,
        mut water,
    } in old
    {
        let mut dry: u64 = nodes.iter().map(|n| super::water::room(n, def)).sum();
        let mut left: u64 = nodes.iter().map(|n| volume(n, def)).sum();
        for node in nodes {
            let share = volume(&node, def);
            let its = gas.take(share, left);
            left -= share;
            let room = super::water::room(&node, def);
            let wet = (water * room).checked_div(dry).unwrap_or(0);
            water -= wet;
            dry -= room;
            match net_of.get(&node) {
                Some(&net) => {
                    nets[net].gas.add(its);
                    nets[net].water += wet;
                }
                None if its.total() > 0 => lost.push((node, its)),
                None => {}
            }
        }
    }
    lost
}
