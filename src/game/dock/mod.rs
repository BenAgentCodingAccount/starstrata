// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Docking: links that join two grids at a pair of ports.
//!
//! A **port** is an Airlock tile with exactly one side open to the outside
//! (a Space tile or the map edge). That side is the port's **normal**. Two
//! grids dock by putting their ports face to face: the child's port tile
//! sits on the tile just outside the parent's port.
//!
//! A [`DockLink`] stores the exact tile mapping from child to parent: a
//! quarter turn and a whole-tile offset. Grid transforms are recomputed from
//! the links every tick, from the root of each dock tree down, never
//! accumulated (see `docs/design/grids.md`, Invariants).
//!
//! Links form a strict rooted tree: a link that would close a cycle is
//! refused. The root of a tree is the grid with no parent; it sets "up" for
//! every grid docked to it.
//!
//! Pure simulation: no rendering, no frame time.

use std::collections::BTreeSet;

use crate::game::grid::{Grid, GridId, GridTransform, Grids, TRANSFORM_UNITS_PER_TILE};
use crate::game::trig::{angle_delta, QUARTER_TURN};
use crate::game::world::{Position, TileKind, TileMap, TileState};

/// The four unit directions, in the fixed order up, right, down, left.
const DIRECTIONS: [(i8, i8); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// How far (in tiles, between tile centres) a ship's port may be from the
/// spot outside a free port for Dock to work.
pub const DOCK_RANGE_TILES: i64 = 2;

/// How far from square (in binary-angle steps) a ship may be turned for
/// Dock to work: about 20 degrees.
pub const DOCK_MAX_ANGLE: u16 = 3641;

/// A port tile and its normal, on one grid.
pub type PortSide = ((u16, u16), (i8, i8));

/// Turn a unit direction by `turn` quarter turns clockwise (y down).
pub fn turn_dir(turn: u8, (dx, dy): (i8, i8)) -> (i8, i8) {
    match turn % 4 {
        0 => (dx, dy),
        1 => (-dy, dx),
        2 => (-dx, -dy),
        _ => (dy, -dx),
    }
}

/// Turn tile `(x, y)` by `turn` quarter turns clockwise about the origin
/// corner: the tile whose centre is the turned centre.
pub fn turn_tile(turn: u8, x: i32, y: i32) -> (i32, i32) {
    match turn % 4 {
        0 => (x, y),
        1 => (-y - 1, x),
        2 => (-x - 1, -y - 1),
        _ => (y, -x - 1),
    }
}

/// The normal of a port: the one side of an Airlock tile that opens to the
/// outside (a Space tile or the map edge). `None` when the tile is not an
/// Airlock, or when no side or more than one side is open.
pub fn port_normal(map: &TileMap, x: u16, y: u16) -> Option<(i8, i8)> {
    if map.tile(x, y) != Some(TileKind::Airlock) {
        return None;
    }
    let mut normal = None;
    for (dx, dy) in DIRECTIONS {
        let nx = i32::from(x) + i32::from(dx);
        let ny = i32::from(y) + i32::from(dy);
        let outside = match (u16::try_from(nx), u16::try_from(ny)) {
            (Ok(nx), Ok(ny)) => !map.in_bounds(nx, ny) || map.tile(nx, ny) == Some(TileKind::Space),
            _ => true,
        };
        if outside {
            if normal.is_some() {
                return None;
            }
            normal = Some((dx, dy));
        }
    }
    normal
}

/// Every port of a map with its normal, in row-major order.
pub fn ports(map: &TileMap) -> Vec<PortSide> {
    let mut out = Vec::new();
    for y in 0..map.height() {
        for x in 0..map.width() {
            if let Some(n) = port_normal(map, x, y) {
                out.push(((x, y), n));
            }
        }
    }
    out
}

/// One side of a dock link: a grid, its port tile, the level the port is
/// on and the port's normal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PortRef {
    /// The grid.
    pub grid: GridId,
    /// The port tile, in that grid's coordinates.
    pub tile: (u16, u16),
    /// The level of the grid the port is on.
    pub z: i16,
    /// The port's normal (pointing outside), in that grid's coordinates.
    pub normal: (i8, i8),
}

impl PortRef {
    /// The port tile as a position.
    pub fn position(&self) -> Position {
        Position::new(self.grid, self.tile.0, self.tile.1, self.z)
    }
}

/// Two grids docked port to port. The child's transform is locked to the
/// parent's at an exact quarter turn and whole-tile offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DockLink {
    /// The grid that was not being flown when the dock happened.
    pub parent: PortRef,
    /// The grid that docked to it.
    pub child: PortRef,
    /// Quarter turns (clockwise) from the child's frame to the parent's.
    pub turn: u8,
    /// Where the child's tile `(0, 0)` lands, before turning, in parent
    /// tiles: child tile `t` maps to `turn_tile(turn, t) + offset`.
    pub offset: (i32, i32),
    /// The child's level 0 in parent levels: child level `z` is parent
    /// level `z + level`. Set so the two ports are on one world level.
    pub level: i16,
    /// The child holds on to the hull itself: the parent's port may be a
    /// wall, or a hole where one was. It keeps the air in while it is there.
    pub clamped: bool,
}

impl DockLink {
    /// The link that puts `child`'s port face to face with `parent`'s:
    /// the child port tile on the tile just outside the parent port, its
    /// normal pointing back in.
    pub fn new(parent: PortRef, child: PortRef) -> DockLink {
        let back = (-parent.normal.0, -parent.normal.1);
        let turn = (0..4u8)
            .find(|t| turn_dir(*t, child.normal) == back)
            .expect("unit normals always line up after some quarter turn");
        let target = (
            i32::from(parent.tile.0) + i32::from(parent.normal.0),
            i32::from(parent.tile.1) + i32::from(parent.normal.1),
        );
        let turned = turn_tile(turn, i32::from(child.tile.0), i32::from(child.tile.1));
        DockLink {
            parent,
            child,
            turn,
            offset: (target.0 - turned.0, target.1 - turned.1),
            level: parent.z.wrapping_sub(child.z),
            clamped: false,
        }
    }

    /// Child tile `(x, y)` in parent tiles (may lie outside the parent map).
    pub fn child_to_parent(&self, x: i32, y: i32) -> (i32, i32) {
        let (tx, ty) = turn_tile(self.turn, x, y);
        (tx + self.offset.0, ty + self.offset.1)
    }

    /// The child's transform in the parent's tile space and levels.
    pub fn relative_transform(&self) -> GridTransform {
        GridTransform {
            level: self.level,
            ..GridTransform::at_tile(
                i64::from(self.offset.0),
                i64::from(self.offset.1),
                u16::from(self.turn) * QUARTER_TURN,
            )
        }
    }

    /// The side of this link on `grid`, and the other side.
    pub fn sides(&self, grid: GridId) -> Option<(PortRef, PortRef)> {
        if self.parent.grid == grid {
            Some((self.parent, self.child))
        } else if self.child.grid == grid {
            Some((self.child, self.parent))
        } else {
            None
        }
    }
}

/// Every dock link in the game.
#[derive(Debug, Clone, Default)]
pub struct Docks {
    links: Vec<DockLink>,
}

impl Docks {
    /// No links.
    pub fn new() -> Self {
        Self::default()
    }

    /// Every link, sorted by child grid id.
    pub fn links(&self) -> &[DockLink] {
        &self.links
    }

    /// Add a link. Fails when the child already has a parent, when either
    /// port is already in use, or when it would close a cycle.
    pub fn add(&mut self, link: DockLink) -> Result<(), &'static str> {
        if link.parent.grid == link.child.grid {
            return Err("A grid can't dock to itself");
        }
        if self.parent_link(link.child.grid).is_some() {
            return Err("Already docked");
        }
        if self.link_at(link.parent.position()).is_some()
            || self.link_at(link.child.position()).is_some()
        {
            return Err("That port is already in use");
        }
        if self.root(link.parent.grid) == self.root(link.child.grid) {
            return Err("Those grids are already docked together");
        }
        let at = self
            .links
            .binary_search_by_key(&link.child.grid, |l| l.child.grid)
            .unwrap_or_else(|at| at);
        self.links.insert(at, link);
        Ok(())
    }

    /// Remove and return the link joining `child` to its parent.
    pub fn remove(&mut self, child: GridId) -> Option<DockLink> {
        let at = self
            .links
            .binary_search_by_key(&child, |l| l.child.grid)
            .ok()?;
        Some(self.links.remove(at))
    }

    /// The link joining `child` to its parent, if docked.
    pub fn parent_link(&self, child: GridId) -> Option<&DockLink> {
        self.links
            .binary_search_by_key(&child, |l| l.child.grid)
            .ok()
            .map(|i| &self.links[i])
    }

    /// Quarter turns (clockwise) from `grid`'s frame to its dock tree's
    /// root's: a direction `d` on `grid` points `d.turned(turns)` in the
    /// root's frame, the tree's "up". 0 for a root.
    pub fn turns_to_root(&self, grid: GridId) -> u8 {
        let mut turns = 0u8;
        let mut g = grid;
        // A tree is acyclic, so this ends within `links.len()` steps.
        for _ in 0..=self.links.len() {
            match self.parent_link(g) {
                Some(l) => {
                    turns = (turns + l.turn) % 4;
                    g = l.parent.grid;
                }
                None => break,
            }
        }
        turns
    }

    /// The root of the dock tree `grid` belongs to (itself when undocked).
    pub fn root(&self, grid: GridId) -> GridId {
        let mut g = grid;
        // A tree is acyclic, so this ends within `links.len()` steps.
        for _ in 0..=self.links.len() {
            match self.parent_link(g) {
                Some(l) => g = l.parent.grid,
                None => return g,
            }
        }
        g
    }

    /// Every grid in the tree `grid` belongs to: the root first, then
    /// breadth first, children in id order.
    pub fn tree(&self, grid: GridId) -> Vec<GridId> {
        let mut out = vec![self.root(grid)];
        let mut i = 0;
        while i < out.len() {
            let g = out[i];
            out.extend(
                self.links
                    .iter()
                    .filter(|l| l.parent.grid == g)
                    .map(|l| l.child.grid),
            );
            i += 1;
        }
        out
    }

    /// The link with a port at `pos`, if any.
    pub fn link_at(&self, pos: Position) -> Option<&DockLink> {
        self.links
            .iter()
            .find(|l| l.parent.position() == pos || l.child.position() == pos)
    }

    /// The port across the link from the port at `pos`, if `pos` is a
    /// docked port.
    pub fn across(&self, pos: Position) -> Option<PortRef> {
        let link = self.link_at(pos)?;
        let (_, other) = link.sides(pos.grid)?;
        Some(other)
    }

    /// Stepping from `pos` in direction `dir`: when `pos` is a docked port
    /// and `dir` is its normal, the step crosses to the port on the other
    /// side. Returns that tile and the step's direction there.
    pub fn step_across(&self, pos: Position, dir: (i8, i8)) -> Option<(Position, (i8, i8))> {
        let link = self.link_at(pos)?;
        let (here, there) = link.sides(pos.grid)?;
        if here.normal != dir {
            return None;
        }
        Some((there.position(), (-there.normal.0, -there.normal.1)))
    }

    /// The tile one step from `pos` along `dir`: across a dock when `pos` is
    /// a docked port facing that way, otherwise on the same grid.
    pub fn neighbour(&self, pos: Position, dir: (i8, i8)) -> Option<Position> {
        if let Some((p, _)) = self.step_across(pos, dir) {
            return Some(p);
        }
        let x = u16::try_from(i32::from(pos.x) + i32::from(dir.0)).ok()?;
        let y = u16::try_from(i32::from(pos.y) + i32::from(dir.1)).ok()?;
        Some(pos.with_xy(x, y))
    }

    /// The docked ports on level `z` of `grid` with their normals: their
    /// outside side is covered by the other grid's port, so air does not
    /// leak out there.
    pub fn covered_ports(&self, grid: GridId, z: i16) -> Vec<PortSide> {
        self.links
            .iter()
            .filter_map(|l| l.sides(grid))
            .filter(|(here, _)| here.z == z)
            .map(|(here, _)| (here.tile, here.normal))
            .collect()
    }

    /// Tile `(x, y)` of `grid` in the tile space of its tree's root. Exact:
    /// every link is a quarter turn and a whole-tile offset.
    pub fn to_root_tile(&self, grid: GridId, x: i32, y: i32) -> (i32, i32) {
        let (mut g, mut p) = (grid, (x, y));
        for _ in 0..=self.links.len() {
            match self.parent_link(g) {
                Some(l) => {
                    p = l.child_to_parent(p.0, p.1);
                    g = l.parent.grid;
                }
                None => break,
            }
        }
        p
    }

    /// Level `z` of `grid` in the levels of its tree's root. Exact: every
    /// link is a whole number of levels.
    pub fn to_root_level(&self, grid: GridId, z: i16) -> i32 {
        let (mut g, mut level) = (grid, i32::from(z));
        for _ in 0..=self.links.len() {
            match self.parent_link(g) {
                Some(l) => {
                    level += i32::from(l.level);
                    g = l.parent.grid;
                }
                None => break,
            }
        }
        level
    }
}

/// Compose a child's transform from its parent's world transform and the
/// child's transform relative to the parent.
pub fn compose(parent: &GridTransform, relative: &GridTransform) -> GridTransform {
    let (x, y) = parent.to_parent(relative.x, relative.y);
    GridTransform {
        x,
        y,
        angle: parent.angle.wrapping_add(relative.angle),
        level: parent.level.wrapping_add(relative.level),
    }
}

/// Set every docked grid's transform from its tree's root, down the links.
/// Roots keep their own transform. Never accumulated: each child is
/// rebuilt from the root every call.
pub fn update_transforms(grids: &mut Grids) {
    let ids: Vec<GridId> = grids.iter().map(|g| g.id).collect();
    for id in ids {
        let root = grids.docks.root(id);
        if root == id {
            continue;
        }
        let Some(root_transform) = grids.get(root).map(|r| r.transform) else {
            continue;
        };
        let world = pose_under_root(grids, id, &root_transform);
        if let Some(grid) = grids.get_mut(id) {
            grid.transform = world;
        }
    }
}

/// Where grid `id` sits when the root of its dock tree sits at `root`:
/// `root` composed down the links to `id` (exact, never accumulated). A
/// grid with no parent sits at `root` itself. Collisions use it to pose a
/// whole tree at a trial transform of its root.
pub fn pose_under_root(grids: &Grids, id: GridId, root: &GridTransform) -> GridTransform {
    // The chain of links from this grid up to its root.
    let mut chain = Vec::new();
    let mut g = id;
    while let Some(l) = grids.docks.parent_link(g) {
        chain.push(l.relative_transform());
        g = l.parent.grid;
        if chain.len() > grids.docks.links().len() {
            break;
        }
    }
    chain.iter().rev().fold(*root, |t, rel| compose(&t, rel))
}

mod airlocks;
mod find;
mod overlap;

pub use airlocks::{lets_air_out, open_docked_airlocks, sealed_docked_airlock};
pub(crate) use find::{can_clamp, join};
pub use find::{dock, drop_broken_links, find_dock, undock};

#[cfg(test)]
mod tests;
