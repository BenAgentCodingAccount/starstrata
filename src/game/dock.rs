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

use std::collections::{BTreeSet, HashSet};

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

/// How a dock candidate ranks: distance squared, then parent grid, parent
/// port and ship port, so the choice is deterministic.
type DockRank = (i128, GridId, i16, (u16, u16), i16, (u16, u16));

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

    /// Replace every link (loading a save).
    pub fn set_links(&mut self, mut links: Vec<DockLink>) {
        links.sort_by_key(|l| l.child.grid);
        self.links = links;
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
        if chain.is_empty() {
            continue;
        }
        let Some(root) = grids.get(g).map(|r| r.transform) else {
            continue;
        };
        let world = chain.iter().rev().fold(root, |t, rel| compose(&t, rel));
        if let Some(grid) = grids.get_mut(id) {
            grid.transform = world;
        }
    }
}

/// The non-Space tiles of every level of every grid in `tree`, as `(x, y,
/// level)` in the root's tile space and levels.
fn solid_root_tiles(grids: &Grids, tree: &[GridId]) -> HashSet<(i32, i32, i32)> {
    let mut out = HashSet::new();
    for &id in tree {
        let Some(grid) = grids.get(id) else { continue };
        for (z, level) in grid.levels.iter() {
            let map = &level.tile_map;
            let root_z = grids.docks.to_root_level(id, z);
            for y in 0..map.height() {
                for x in 0..map.width() {
                    if map.tile(x, y) != Some(TileKind::Space) {
                        let (rx, ry) = grids.docks.to_root_tile(id, i32::from(x), i32::from(y));
                        out.insert((rx, ry, root_z));
                    }
                }
            }
        }
    }
    out
}

/// Every port on every level of `grid`, lowest level first.
fn grid_ports(grid: &Grid) -> Vec<PortRef> {
    grid.levels
        .iter()
        .flat_map(|(z, level)| {
            ports(&level.tile_map)
                .into_iter()
                .map(move |(tile, normal)| PortRef {
                    grid: grid.id,
                    tile,
                    z,
                    normal,
                })
        })
        .collect()
}

/// Centre of tile `(x, y)` of a grid in world units (1/65536 tiles).
fn world_centre(t: &GridTransform, x: i32, y: i32) -> (i64, i64) {
    let half = TRANSFORM_UNITS_PER_TILE / 2;
    t.to_parent(
        i64::from(x) * TRANSFORM_UNITS_PER_TILE + half,
        i64::from(y) * TRANSFORM_UNITS_PER_TILE + half,
    )
}

/// Find the dock for `ship`: its free port nearest to the spot outside a
/// free port of another grid, within [`DOCK_RANGE_TILES`] and
/// [`DOCK_MAX_ANGLE`] of square, on the same world level. The other grid
/// becomes the parent.
///
/// Errors say why Dock is not available, for the player to read.
pub fn find_dock(grids: &Grids, ship: GridId) -> Result<DockLink, &'static str> {
    let Some(ship_grid) = grids.get(ship) else {
        return Err("No such grid");
    };
    if ship_grid.anchored {
        return Err("Only a ship can dock: board one first");
    }
    if grids.docks.parent_link(ship).is_some() {
        return Err("Already docked");
    }
    let ship_tree: BTreeSet<GridId> = grids.docks.tree(ship).into_iter().collect();
    let in_use = |pos: Position| grids.docks.link_at(pos).is_some();
    let range = DOCK_RANGE_TILES * TRANSFORM_UNITS_PER_TILE;
    let range2 = i128::from(range) * i128::from(range);

    let mut candidates: Vec<(DockRank, DockLink)> = Vec::new();
    let ship_ports = grid_ports(ship_grid);
    for other in grids.iter() {
        if ship_tree.contains(&other.id) {
            continue;
        }
        for port in grid_ports(other) {
            if in_use(port.position()) {
                continue;
            }
            let (pz, ptile) = (port.z, port.tile);
            let port_level = i32::from(other.transform.level) + i32::from(pz);
            let target = (
                i32::from(ptile.0) + i32::from(port.normal.0),
                i32::from(ptile.1) + i32::from(port.normal.1),
            );
            let target_world = world_centre(&other.transform, target.0, target.1);
            for &ship_port in &ship_ports {
                if in_use(ship_port.position()) {
                    continue;
                }
                let (sz, stile) = (ship_port.z, ship_port.tile);
                // Ports dock only on one world level.
                if i32::from(ship_grid.transform.level) + i32::from(sz) != port_level {
                    continue;
                }
                let link = DockLink::new(port, ship_port);
                let wanted = other
                    .transform
                    .angle
                    .wrapping_add(u16::from(link.turn) * QUARTER_TURN);
                if angle_delta(ship_grid.transform.angle, wanted).unsigned_abs() > DOCK_MAX_ANGLE {
                    continue;
                }
                let here =
                    world_centre(&ship_grid.transform, i32::from(stile.0), i32::from(stile.1));
                let (dx, dy) = (
                    i128::from(here.0 - target_world.0),
                    i128::from(here.1 - target_world.1),
                );
                let d2 = dx * dx + dy * dy;
                if d2 > range2 {
                    continue;
                }
                let rank: DockRank = (d2, other.id, pz, ptile, sz, stile);
                candidates.push((rank, link));
            }
        }
    }
    // The closest pair that can dock. A nearer pair that can't (a quarter
    // turn, an overlap) does not hide it; when none can, the closest pair's
    // reason is given.
    candidates.sort_by_key(|(rank, _)| *rank);
    first_that_docks(&candidates, |link| {
        if link.turn != 0 {
            // The simulation handles any quarter turn, but drawing a docked
            // grid turned a quarter from its root (sprites kept upright by
            // the root) is not built yet.
            Some("These ports would dock at a quarter turn, which is not supported yet")
        } else if overlaps(grids, &ship_tree, link) {
            Some("Docking there would overlap")
        } else {
            None
        }
    })
}

/// The first of `candidates` (closest first) that `refusal` lets dock.
/// When none does, the closest one's refusal; with no candidates, "No free
/// port in range".
fn first_that_docks(
    candidates: &[(DockRank, DockLink)],
    refusal: impl Fn(&DockLink) -> Option<&'static str>,
) -> Result<DockLink, &'static str> {
    let mut first_refusal = None;
    for (_, link) in candidates {
        match refusal(link) {
            None => return Ok(*link),
            Some(why) => {
                first_refusal.get_or_insert(why);
            }
        }
    }
    Err(first_refusal.unwrap_or("No free port in range"))
}

/// Whether snapping the ship's tree (`ship_tree`) into place by `link`
/// would overlap the parent's tree: a non-Space tile of one on a non-Space
/// tile of the other, on the same level.
fn overlaps(grids: &Grids, ship_tree: &BTreeSet<GridId>, link: &DockLink) -> bool {
    let parent_tree = grids.docks.tree(link.parent.grid);
    let occupied = solid_root_tiles(grids, &parent_tree);
    for &id in ship_tree {
        let Some(g) = grids.get(id) else { continue };
        for (z, level) in g.levels.iter() {
            let map = &level.tile_map;
            // Ship-tree level -> ship root -> parent grid -> parent root.
            let ship_root_z = grids.docks.to_root_level(id, z);
            let parent_z = ship_root_z + i32::from(link.level);
            let Ok(parent_z) = i16::try_from(parent_z) else {
                return true;
            };
            let pz = grids.docks.to_root_level(link.parent.grid, parent_z);
            for y in 0..map.height() {
                for x in 0..map.width() {
                    if map.tile(x, y) == Some(TileKind::Space) {
                        continue;
                    }
                    // Ship-tree tile -> ship root -> parent grid -> parent root.
                    let (sx, sy) = grids.docks.to_root_tile(id, i32::from(x), i32::from(y));
                    let (px, py) = link.child_to_parent(sx, sy);
                    let (rx, ry) = grids.docks.to_root_tile(link.parent.grid, px, py);
                    if occupied.contains(&(rx, ry, pz)) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Drop every link whose port on either side is no longer that port: an
/// airlock with the same one outside side (deconstructed, say, or built
/// round). A link never outlives its ports, so nobody walks, and no air or
/// power passes, through a port that is gone. Returns the dropped links;
/// their grids keep their transforms, as on undock.
pub fn drop_broken_links(grids: &mut Grids) -> Vec<DockLink> {
    let still_port = |grids: &Grids, side: &PortRef| {
        grids
            .get(side.grid)
            .and_then(|g| g.level(side.z))
            .and_then(|l| port_normal(&l.tile_map, side.tile.0, side.tile.1))
            == Some(side.normal)
    };
    let broken: Vec<DockLink> = grids
        .docks
        .links()
        .iter()
        .filter(|l| !still_port(grids, &l.parent) || !still_port(grids, &l.child))
        .copied()
        .collect();
    for link in &broken {
        grids.docks.remove(link.child.grid);
        for side in [link.parent, link.child] {
            if let Some(level) = grids.get_mut(side.grid).and_then(|g| g.level_mut(side.z)) {
                level.atmos.notify_tile_change();
            }
        }
    }
    broken
}

/// Dock `ship` (see [`find_dock`]): add the link and snap the ship's tree
/// into place. Both grids' air is told the tiles changed, since the ports'
/// outside sides are now covered.
pub fn dock(grids: &mut Grids, ship: GridId) -> Result<DockLink, &'static str> {
    let link = find_dock(grids, ship)?;
    grids.docks.add(link)?;
    update_transforms(grids);
    for side in [link.parent, link.child] {
        if let Some(level) = grids.get_mut(side.grid).and_then(|g| g.level_mut(side.z)) {
            level.atmos.notify_tile_change();
        }
    }
    Ok(link)
}

/// Undock `ship` from its parent. Refused while `occupied` reports either
/// port tile (the dock system reports a person there). Seals both port
/// airlocks and removes the link in one step; the ship keeps its current
/// transform.
pub fn undock(
    grids: &mut Grids,
    ship: GridId,
    occupied: impl Fn(Position) -> bool,
) -> Result<DockLink, &'static str> {
    let Some(link) = grids.docks.parent_link(ship).copied() else {
        return Err("Not docked");
    };
    if occupied(link.parent.position()) || occupied(link.child.position()) {
        return Err("The port is not clear");
    }
    for side in [link.parent, link.child] {
        if let Some(level) = grids.get_mut(side.grid).and_then(|g| g.level_mut(side.z)) {
            if level.tile_map.tile(side.tile.0, side.tile.1) == Some(TileKind::Airlock) {
                let _ = level.tile_map.set_state(
                    side.tile.0,
                    side.tile.1,
                    TileState::Airlock { sealed: true },
                );
            }
            level.atmos.notify_tile_change();
        }
    }
    grids.docks.remove(ship);
    Ok(link)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::Underlay;

    /// A `w`x`h` room of floor walled round, with an airlock at `port`.
    fn room(w: u16, h: u16, port: (u16, u16)) -> TileMap {
        let mut map = TileMap::filled(w, h, TileKind::Floor);
        map.set_underlay(Underlay::Space);
        for y in 0..h {
            for x in 0..w {
                if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                    let _ = map.set_tile(x, y, TileKind::Wall);
                }
            }
        }
        let _ = map.set_tile(port.0, port.1, TileKind::Airlock);
        map
    }

    /// A station (anchored, 10x6 room in a 14x10 map of space, port east at
    /// (10, 4)) and a 4x3 ship with its port at the west end, floating
    /// just east of the station port.
    fn station_and_ship(ship_at: GridTransform) -> (Grids, GridId, GridId) {
        let mut station = TileMap::filled(14, 10, TileKind::Space);
        station.set_underlay(Underlay::Space);
        for y in 1..=7u16 {
            for x in 1..=10u16 {
                let edge = x == 1 || y == 1 || x == 10 || y == 7;
                let kind = if edge {
                    TileKind::Wall
                } else {
                    TileKind::Floor
                };
                let _ = station.set_tile(x, y, kind);
            }
        }
        let _ = station.set_tile(10, 4, TileKind::Airlock);
        let mut grids = Grids::new();
        let s = grids.spawn_grid(station, GridTransform::IDENTITY, true);
        let ship = grids.spawn_grid(room(4, 3, (0, 1)), ship_at, false);
        (grids, s, ship)
    }

    #[test]
    fn quarter_turns_map_tiles_and_directions_exactly() {
        assert_eq!(turn_tile(1, 0, 0), (-1, 0));
        assert_eq!(turn_tile(2, 2, 3), (-3, -4));
        assert_eq!(turn_tile(3, 2, 3), (3, -3));
        for t in 0..4 {
            for (x, y) in [(0, 0), (5, -2), (-7, 3)] {
                let back = turn_tile((4 - t) % 4, turn_tile(t, x, y).0, turn_tile(t, x, y).1);
                assert_eq!(back, (x, y));
            }
        }
        assert_eq!(turn_dir(1, (1, 0)), (0, 1));
        assert_eq!(turn_dir(3, (1, 0)), (0, -1));
    }

    #[test]
    fn a_port_is_an_airlock_with_one_side_outside() {
        let map = room(5, 4, (0, 2));
        assert_eq!(port_normal(&map, 0, 2), Some((-1, 0)));
        assert_eq!(port_normal(&map, 1, 1), None); // floor
                                                   // An airlock between two rooms opens to no outside: not a port.
        let mut map = room(5, 4, (2, 0));
        let _ = map.set_tile(2, 1, TileKind::Airlock);
        assert_eq!(port_normal(&map, 2, 1), None);
        assert_eq!(ports(&map), vec![((2, 0), (0, -1))]);
    }

    #[test]
    fn a_link_puts_the_ports_face_to_face() {
        let link = DockLink::new(
            PortRef {
                grid: GridId(0),
                tile: (10, 4),
                normal: (1, 0),
                z: 0,
            },
            PortRef {
                grid: GridId(1),
                tile: (0, 1),
                normal: (-1, 0),
                z: 0,
            },
        );
        assert_eq!(link.turn, 0);
        assert_eq!(link.child_to_parent(0, 1), (11, 4));
        // A ship whose port faces down docks a quarter turn round.
        let link = DockLink::new(
            PortRef {
                grid: GridId(0),
                tile: (10, 4),
                normal: (1, 0),
                z: 0,
            },
            PortRef {
                grid: GridId(1),
                tile: (2, 3),
                normal: (0, 1),
                z: 0,
            },
        );
        assert_eq!(turn_dir(link.turn, (0, 1)), (-1, 0));
        assert_eq!(link.child_to_parent(2, 3), (11, 4));
        // The ship tile next in from the port lands one further out.
        assert_eq!(link.child_to_parent(2, 2), (12, 4));
    }

    #[test]
    fn docking_snaps_the_ship_and_links_the_ports() {
        // Ship nearly in place: half a tile off and turned 10 degrees.
        let near = GridTransform {
            x: (11 << 16) + (1 << 15),
            y: 3 << 16,
            angle: 1820,
            level: 0,
        };
        let (mut grids, station, ship) = station_and_ship(near);
        let link = dock(&mut grids, ship).expect("in range");
        assert_eq!(link.parent.grid, station);
        assert_eq!(
            grids.get(ship).unwrap().transform,
            GridTransform::at_tile(11, 3, 0)
        );
        assert_eq!(grids.docks.root(ship), station);
        assert_eq!(grids.docks.tree(ship), vec![station, ship]);
        // Stepping east out of the station port lands in the ship's port.
        let from = Position::new(station, 10, 4, 0);
        assert_eq!(
            grids.docks.step_across(from, (1, 0)),
            Some((Position::new(ship, 0, 1, 0), (1, 0)))
        );
        assert_eq!(grids.docks.step_across(from, (0, 1)), None);
        assert_eq!(
            grids.docks.neighbour(Position::new(ship, 0, 1, 0), (-1, 0)),
            Some(from)
        );
        assert_eq!(grids.docks.to_root_tile(ship, 3, 2), (14, 5));
        // A second dock is refused.
        assert_eq!(find_dock(&grids, ship), Err("Already docked"));
    }

    #[test]
    fn dock_needs_a_port_in_range_and_near_square() {
        let far = GridTransform::at_tile(20, 3, 0);
        let (grids, _, ship) = station_and_ship(far);
        assert_eq!(find_dock(&grids, ship), Err("No free port in range"));
        let turned = GridTransform {
            angle: 0x1000, // 22.5 degrees
            ..GridTransform::at_tile(11, 3, 0)
        };
        let (grids, _, ship) = station_and_ship(turned);
        assert_eq!(find_dock(&grids, ship), Err("No free port in range"));
        let (grids, station, _) = station_and_ship(GridTransform::at_tile(11, 3, 0));
        assert_eq!(
            find_dock(&grids, station),
            Err("Only a ship can dock: board one first")
        );
    }

    #[test]
    fn dock_refuses_to_overlap() {
        let (mut grids, station, ship) = station_and_ship(GridTransform::at_tile(11, 3, 0));
        // A wall built outside the station where the ship would go.
        let _ = grids
            .get_mut(station)
            .unwrap()
            .level_mut(0)
            .unwrap()
            .tile_map
            .set_tile(13, 4, TileKind::Wall);
        assert_eq!(find_dock(&grids, ship), Err("Docking there would overlap"));
    }

    #[test]
    fn undock_seals_both_ports_and_keeps_the_ship_where_it_is() {
        let (mut grids, station, ship) = station_and_ship(GridTransform::at_tile(11, 3, 0));
        dock(&mut grids, ship).unwrap();
        for (g, x, y) in [(station, 10, 4), (ship, 0, 1)] {
            let _ = grids
                .get_mut(g)
                .unwrap()
                .level_mut(0)
                .unwrap()
                .tile_map
                .set_state(x, y, TileState::Airlock { sealed: false });
        }
        let busy = Position::new(ship, 0, 1, 0);
        assert_eq!(
            undock(&mut grids, ship, |p| p == busy),
            Err("The port is not clear")
        );
        undock(&mut grids, ship, |_| false).unwrap();
        assert!(grids.docks.links().is_empty());
        assert_eq!(
            grids.get(ship).unwrap().transform,
            GridTransform::at_tile(11, 3, 0)
        );
        for (g, x, y) in [(station, 10, 4), (ship, 0, 1)] {
            assert_eq!(
                grids.get(g).unwrap().level(0).unwrap().tile_map.state(x, y),
                Some(TileState::Airlock { sealed: true })
            );
        }
        assert_eq!(undock(&mut grids, ship, |_| false), Err("Not docked"));
    }

    #[test]
    fn links_form_a_tree_and_children_follow_the_root() {
        let mut docks = Docks::new();
        let port = |g: u16, x: u16, n: (i8, i8)| PortRef {
            grid: GridId(g),
            tile: (x, 0),
            normal: n,
            z: 0,
        };
        docks
            .add(DockLink::new(port(0, 5, (0, -1)), port(1, 2, (0, 1))))
            .unwrap();
        docks
            .add(DockLink::new(port(1, 7, (0, -1)), port(2, 1, (0, 1))))
            .unwrap();
        assert_eq!(docks.root(GridId(2)), GridId(0));
        assert_eq!(docks.tree(GridId(1)), vec![GridId(0), GridId(1), GridId(2)]);
        // Closing the loop is refused.
        assert_eq!(
            docks.add(DockLink::new(port(2, 9, (0, -1)), port(0, 3, (0, 1)))),
            Err("Those grids are already docked together")
        );
        assert_eq!(
            docks.add(DockLink::new(port(2, 9, (0, -1)), port(3, 3, (0, 1)))),
            Ok(())
        );
        assert_eq!(docks.root(GridId(3)), GridId(0));
    }

    #[test]
    fn transforms_are_rebuilt_from_the_root() {
        let (mut grids, station, ship) = station_and_ship(GridTransform::at_tile(11, 3, 0));
        dock(&mut grids, ship).unwrap();
        // Move and turn the root: the ship follows exactly.
        grids.get_mut(station).unwrap().transform = GridTransform::at_tile(100, 50, 0x4000);
        update_transforms(&mut grids);
        let expected = compose(
            &GridTransform::at_tile(100, 50, 0x4000),
            &GridTransform::at_tile(11, 3, 0),
        );
        assert_eq!(grids.get(ship).unwrap().transform, expected);
        assert_eq!(expected, GridTransform::at_tile(97, 61, 0x4000));
    }

    #[test]
    fn a_closer_pair_that_cannot_dock_does_not_hide_one_that_can() {
        let port = |grid, tile, normal| PortRef {
            grid: GridId(grid),
            tile,
            normal,
            z: 0,
        };
        let station = port(0, (10, 4), (1, 0));
        // Closest: a quarter turn. Next: face to face.
        let turned = DockLink::new(station, port(1, (2, 3), (0, 1)));
        let straight = DockLink::new(station, port(1, (0, 1), (-1, 0)));
        assert_ne!(turned.turn, 0);
        let rank = |d2| -> DockRank { (d2, GridId(0), 0, (0, 0), 0, (0, 0)) };
        let candidates = [(rank(1), turned), (rank(4), straight)];
        let refuse_turned = |l: &DockLink| (l.turn != 0).then_some("turned");
        assert_eq!(first_that_docks(&candidates, refuse_turned), Ok(straight));
        // None can: the closest one's reason.
        assert_eq!(first_that_docks(&candidates, |_| Some("no")), Err("no"));
        assert_eq!(
            first_that_docks(&[], refuse_turned),
            Err("No free port in range")
        );
    }

    #[test]
    fn a_link_whose_port_is_taken_down_is_dropped() {
        let near = GridTransform::at_tile(11, 3, 0);
        let (mut grids, station, ship) = station_and_ship(near);
        let link = dock(&mut grids, ship).expect("in range");
        assert!(
            drop_broken_links(&mut grids).is_empty(),
            "both ports intact"
        );
        // Deconstruct the station's port: the airlock becomes floor.
        let map = &mut grids
            .get_mut(station)
            .unwrap()
            .level_mut(0)
            .unwrap()
            .tile_map;
        map.set_tile(10, 4, TileKind::Floor).unwrap();
        assert_eq!(drop_broken_links(&mut grids), vec![link]);
        assert!(grids.docks.links().is_empty());
        assert_eq!(
            grids.docks.step_across(link.parent.position(), (1, 0)),
            None
        );
        assert_eq!(
            grids.get(ship).unwrap().transform,
            near,
            "the ship stays put"
        );
    }
}
