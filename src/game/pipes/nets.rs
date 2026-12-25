//! Which pipes join up: runs of one layer side by side, tanks beside them,
//! and risers carrying every layer up and down between levels. When the
//! tiles change, the gas goes with the pipes it was in; what was in a pipe
//! that is gone comes out onto its tile.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Fitting, Gases};
use crate::game::defs::PipesDef;
use crate::game::level::Levels;
use crate::game::world::{SubfloorKind, TileKind, TileMap};

/// The layer of a tank's node: it is on none of its own.
pub const TANK: u8 = 0;

/// The pipe layers there are, counted from 1.
pub const LAYERS: std::ops::RangeInclusive<u8> = 1..=5;

/// A tile of pipe on one layer, or a tank ([`TANK`]). In order: by level,
/// row, column, then layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Node {
    pub z: i16,
    pub y: u16,
    pub x: u16,
    pub layer: u8,
}

impl Node {
    /// How much it holds.
    fn volume(&self, def: &PipesDef) -> u64 {
        u64::from(match self.layer {
            TANK => def.tank_volume,
            _ => def.pipe_volume,
        })
    }
}

/// Pipes and tanks that share their gas.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PipeNet {
    /// In order; never empty.
    pub nodes: Vec<Node>,
    pub gas: Gases,
}

impl PipeNet {
    /// How much it holds, in thousandths of a tile.
    pub fn volume(&self, def: &PipesDef) -> u64 {
        self.nodes.iter().map(|n| n.volume(def)).sum()
    }

    pub fn pressure_pa(&self, def: &PipesDef) -> u64 {
        self.gas.pressure_pa(self.volume(def))
    }
}

/// The layers of the pipes laid on `(x, y)`.
fn layers_on(map: &TileMap, x: u16, y: u16) -> impl Iterator<Item = u8> {
    map.laid(x, y).kinds().filter_map(SubfloorKind::pipe_layer)
}

/// The tiles beside `(x, y)`.
pub(super) fn beside((x, y): (u16, u16)) -> impl Iterator<Item = (u16, u16)> {
    const SIDES: [(i16, i16); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];
    SIDES
        .into_iter()
        .filter_map(move |(dx, dy)| Some((x.checked_add_signed(dx)?, y.checked_add_signed(dy)?)))
}

/// The nodes of a grid, each with the number of its net.
pub(super) type NetOf = BTreeMap<Node, usize>;

/// The layer of pipe a tank joins: the one `chosen`, else the lowest there
/// is beside it.
fn tank_layer(map: &TileMap, at: (u16, u16), chosen: Option<u8>) -> Option<u8> {
    chosen.or_else(|| beside(at).flat_map(|(x, y)| layers_on(map, x, y)).min())
}

/// Every node of the grid, in order, each with whether it is a riser's.
pub(super) fn nodes(levels: &Levels) -> Vec<(Node, bool)> {
    let mut found = Vec::new();
    for (z, level) in levels.iter() {
        let map = &level.tile_map;
        let (tiles, _) = map.cells();
        let width = usize::from(map.width());
        for (idx, (kind, laid)) in tiles.iter().zip(map.laid_cells()).enumerate() {
            let riser = *kind == TileKind::CableRiser;
            if laid.is_empty() && !riser && *kind != TileKind::GasTank {
                continue;
            }
            let (x, y) = ((idx % width) as u16, (idx / width) as u16);
            let mut add = |layer| found.push((Node { z, y, x, layer }, riser));
            if *kind == TileKind::GasTank {
                add(TANK);
            }
            if riser {
                LAYERS.for_each(add);
            } else {
                let layers = laid.kinds().filter_map(SubfloorKind::pipe_layer);
                layers.for_each(add);
            }
        }
    }
    found
}

/// The nodes `node` shares its gas with, there or not.
fn joined(levels: &Levels, node: Node) -> Vec<Node> {
    let Some(level) = levels.get(node.z) else {
        return Vec::new();
    };
    let map = &level.tile_map;
    let at = (node.x, node.y);
    let chosen = |at| level.fittings.get(&at).and_then(|f: &Fitting| f.from);
    let layer = match node.layer {
        TANK => tank_layer(map, at, chosen(at)),
        layer => Some(layer),
    };
    let Some(layer) = layer else {
        return Vec::new();
    };
    let on = |(x, y), layer| Node {
        x,
        y,
        layer,
        ..node
    };
    let mut out: Vec<Node> = beside(at).map(|at| on(at, layer)).collect();
    if node.layer != TANK {
        let tanks = beside(at).filter(|&at| {
            map.tile(at.0, at.1) == Some(TileKind::GasTank)
                && tank_layer(map, at, chosen(at)) == Some(layer)
        });
        out.extend(tanks.map(|at| on(at, TANK)));
        let riser = |z| {
            let there = levels.get(z).map(|l| l.tile_map.tile(node.x, node.y));
            there == Some(Some(TileKind::CableRiser))
        };
        if riser(node.z) {
            let near = [node.z.checked_sub(1), node.z.checked_add(1)];
            let near = near.into_iter().flatten().filter(|&z| riser(z));
            out.extend(near.map(|z| Node { z, ..node }));
        }
    }
    out
}

/// Whether `node` is more than the way through a riser.
fn is_laid(levels: &Levels, node: &Node) -> bool {
    let map = levels.get(node.z).map(|l| &l.tile_map);
    node.layer == TANK || map.is_some_and(|m| layers_on(m, node.x, node.y).any(|l| l == node.layer))
}

/// The nets `there` form in a grid, empty, in the order of each one's first
/// node; and the net of each node.
pub(super) fn find(levels: &Levels, there: &[(Node, bool)]) -> (Vec<PipeNet>, NetOf) {
    let mut net_of: NetOf = there.iter().map(|&(n, _)| (n, usize::MAX)).collect();
    let mut nets: Vec<PipeNet> = Vec::new();
    for &(first, _) in there {
        if net_of.get(&first) != Some(&usize::MAX) {
            continue;
        }
        net_of.insert(first, nets.len());
        let mut nodes = vec![first];
        let mut done = 0;
        while let Some(&node) = nodes.get(done) {
            done += 1;
            for near in joined(levels, node) {
                if let Some(net) = net_of.get_mut(&near).filter(|n| **n == usize::MAX) {
                    *net = nets.len();
                    nodes.push(near);
                }
            }
        }
        if nodes.iter().any(|n| is_laid(levels, n)) {
            nodes.sort_unstable();
            let gas = Gases::default();
            nets.push(PipeNet { nodes, gas });
        } else {
            // A riser no pipe runs to.
            nodes.iter().for_each(|n| _ = net_of.remove(n));
        }
    }
    (nets, net_of)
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
    for PipeNet { nodes, mut gas } in old {
        let mut left: u64 = nodes.iter().map(|n| n.volume(def)).sum();
        for node in nodes {
            let volume = node.volume(def);
            let its = gas.take(volume, left);
            left -= volume;
            match net_of.get(&node) {
                Some(&net) => nets[net].gas.add(its),
                None if its.total() > 0 => lost.push((node, its)),
                None => {}
            }
        }
    }
    lost
}
