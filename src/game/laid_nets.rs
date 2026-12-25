//! Which things laid on the subfloor join up, for pipes and signal wires:
//! runs of one layer side by side, and cable risers carrying every layer up
//! and down between levels.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::game::level::Levels;
use crate::game::world::{SubfloorKind, TileKind, TileMap};

/// A tile of one layer. In order: by level, row, column, then layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Node {
    pub z: i16,
    pub y: u16,
    pub x: u16,
    pub layer: u8,
}

/// The nodes of a grid, each with the number of its net.
pub type NetOf = BTreeMap<Node, usize>;

/// One family of laid things that joins up by layers.
#[derive(Clone, Copy)]
pub struct Family {
    /// The layer of a kind, if it is of the family.
    pub layer: fn(SubfloorKind) -> Option<u8>,
    pub layers: Layers,
    /// Kinds of tile that are nodes of their own, each on a layer nothing
    /// is laid on.
    pub own: &'static [(TileKind, u8)],
}

/// The first and the last layer.
pub type Layers = (u8, u8);

impl Family {
    fn every(&self) -> RangeInclusive<u8> {
        self.layers.0..=self.layers.1
    }

    /// The layers laid on `(x, y)`.
    pub fn on(self, map: &TileMap, x: u16, y: u16) -> impl Iterator<Item = u8> {
        map.laid(x, y).kinds().filter_map(self.layer)
    }

    /// Every node of a grid, in order, each with whether it is a riser's.
    pub fn nodes(&self, levels: &Levels) -> Vec<(Node, bool)> {
        let mut found = Vec::new();
        for (z, level) in levels.iter() {
            let map = &level.tile_map;
            let (tiles, _) = map.cells();
            let width = usize::from(map.width());
            for (idx, (kind, laid)) in tiles.iter().zip(map.laid_cells()).enumerate() {
                let riser = *kind == TileKind::CableRiser;
                let own = self.own.iter().find(|(k, _)| k == kind);
                if laid.is_empty() && !riser && own.is_none() {
                    continue;
                }
                let (x, y) = ((idx % width) as u16, (idx / width) as u16);
                let mut add = |layer| found.push((Node { z, y, x, layer }, riser));
                if let Some(&(_, layer)) = own {
                    add(layer);
                }
                if riser {
                    self.every().for_each(add);
                } else {
                    laid.kinds().filter_map(self.layer).for_each(add);
                }
            }
        }
        found
    }

    /// Whether `node` is more than the way through a riser.
    fn is_laid(self, levels: &Levels, node: &Node) -> bool {
        let map = levels.get(node.z).map(|l| &l.tile_map);
        let own = self.own.iter().any(|&(_, l)| l == node.layer);
        own || map.is_some_and(|m| self.on(m, node.x, node.y).any(|l| l == node.layer))
    }

    /// The nets `there` form, by what each node is `joined` to (there or
    /// not): each one's nodes in order, by its first; and the net of each
    /// node. A riser nothing runs to is in none.
    pub fn nets(
        self,
        levels: &Levels,
        there: &[(Node, bool)],
        joined: impl Fn(Node) -> Vec<Node>,
    ) -> (Vec<Vec<Node>>, NetOf) {
        let mut net_of: NetOf = there.iter().map(|&(n, _)| (n, usize::MAX)).collect();
        let mut nets: Vec<Vec<Node>> = Vec::new();
        for &(first, _) in there {
            if net_of.get(&first) != Some(&usize::MAX) {
                continue;
            }
            net_of.insert(first, nets.len());
            let mut nodes = vec![first];
            let mut done = 0;
            while let Some(&node) = nodes.get(done) {
                done += 1;
                for near in joined(node) {
                    if let Some(net) = net_of.get_mut(&near).filter(|n| **n == usize::MAX) {
                        *net = nets.len();
                        nodes.push(near);
                    }
                }
            }
            if nodes.iter().any(|n| self.is_laid(levels, n)) {
                nodes.sort_unstable();
                nets.push(nodes);
            } else {
                nodes.iter().for_each(|n| _ = net_of.remove(n));
            }
        }
        (nets, net_of)
    }
}

/// The tiles beside `(x, y)`.
pub fn beside((x, y): (u16, u16)) -> impl Iterator<Item = (u16, u16)> {
    const SIDES: [(i16, i16); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];
    SIDES
        .into_iter()
        .filter_map(move |(dx, dy)| Some((x.checked_add_signed(dx)?, y.checked_add_signed(dy)?)))
}

/// What a run at `node` joins, there or not: its layer on the tiles beside
/// it and, from a riser, on the risers above and below.
pub fn run_on(levels: &Levels, node: Node) -> Vec<Node> {
    let near = beside((node.x, node.y)).map(|(x, y)| Node { x, y, ..node });
    let mut out: Vec<Node> = near.collect();
    let riser = |z| {
        let there = levels.get(z).map(|l| l.tile_map.tile(node.x, node.y));
        there == Some(Some(TileKind::CableRiser))
    };
    if riser(node.z) {
        let near = [node.z.checked_sub(1), node.z.checked_add(1)];
        let near = near.into_iter().flatten().filter(|&z| riser(z));
        out.extend(near.map(|z| Node { z, ..node }));
    }
    out
}
