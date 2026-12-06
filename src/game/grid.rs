// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Grids: a station or a ship, each with its own tiles and simulation state.
//!
//! A **grid** is one connected structure in space. A station is a grid that
//! cannot move; a ship is a grid that can. Every grid has its own
//! [`TileMap`], [`Atmosphere`], [`LightMap`] and [`PowerStatus`], and the
//! same tick systems run on each of them. Entities say which grid they are
//! on through [`crate::game::world::Position::grid`]; their tile coordinates
//! are local to that grid.
//!
//! See `docs/design/grids.md` for the whole design. Today the game has one
//! grid ([`GridId::PRIMARY`]) and every transform is the identity.

use crate::game::atmosphere::Atmosphere;
use crate::game::lighting::LightMap;
use crate::game::power::PowerStatus;
use crate::game::world::TileMap;

/// Identifies a grid. Ids are assigned in creation order and never reused.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct GridId(pub u16);

impl GridId {
    /// The first grid of a game (the station in the demo).
    pub const PRIMARY: GridId = GridId(0);
}

/// Fixed-point units per tile in a [`GridTransform`] position.
pub const TRANSFORM_UNITS_PER_TILE: i64 = 1 << 16;

/// Where a grid sits in space.
///
/// Integer fixed-point, so motion stays deterministic:
/// - `x`, `y`: the position of the grid's tile `(0, 0)` corner, in
///   1/65536-tile steps ([`TRANSFORM_UNITS_PER_TILE`]);
/// - `angle`: a binary angle, 65536 steps per full turn, clockwise.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
pub struct GridTransform {
    /// Position x in 1/65536 tiles.
    pub x: i64,
    /// Position y in 1/65536 tiles.
    pub y: i64,
    /// Angle in 1/65536 turns.
    pub angle: u16,
}

impl GridTransform {
    /// At the origin, unrotated.
    pub const IDENTITY: GridTransform = GridTransform {
        x: 0,
        y: 0,
        angle: 0,
    };
}

/// One station or ship.
pub struct Grid {
    /// This grid's id.
    pub id: GridId,
    /// Tiles, tile states, subfloor and underlay.
    pub tile_map: TileMap,
    /// Gas in each tile.
    pub atmos: Atmosphere,
    /// Light level of each tile, rebuilt by the light system.
    pub light: LightMap,
    /// Which machines are powered, rebuilt by the power system.
    pub power: PowerStatus,
    /// Where the grid is in space.
    pub transform: GridTransform,
    /// An anchored grid never moves (a station).
    pub anchored: bool,
}

impl Grid {
    /// A grid over `tile_map` with empty atmosphere, light and power.
    pub fn new(id: GridId, tile_map: TileMap, transform: GridTransform, anchored: bool) -> Self {
        let (w, h) = (tile_map.width(), tile_map.height());
        Grid {
            id,
            tile_map,
            atmos: Atmosphere::new(w, h),
            light: LightMap::new(w, h),
            power: PowerStatus::new(),
            transform,
            anchored,
        }
    }
}

/// Every grid in the game, in id order.
#[derive(Default)]
pub struct Grids {
    grids: Vec<Grid>,
}

impl Grids {
    /// No grids.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a grid over `tile_map` and return its id: the one place grids are
    /// created, for the demo today and for player-built ships later.
    pub fn spawn_grid(
        &mut self,
        tile_map: TileMap,
        transform: GridTransform,
        anchored: bool,
    ) -> GridId {
        let id = self.next_id();
        self.grids
            .push(Grid::new(id, tile_map, transform, anchored));
        id
    }

    /// Add a grid that already has an id (loading a save). Keeps id order.
    ///
    /// Panics if the id is taken: a save with two grids of one id is corrupt
    /// and is rejected before this is called.
    pub fn insert(&mut self, grid: Grid) {
        let at = match self.grids.binary_search_by_key(&grid.id, |g| g.id) {
            Ok(_) => panic!("grid {:?} already exists", grid.id),
            Err(at) => at,
        };
        self.grids.insert(at, grid);
    }

    /// The id the next spawned grid gets.
    pub fn next_id(&self) -> GridId {
        self.grids
            .last()
            .map(|g| GridId(g.id.0 + 1))
            .unwrap_or(GridId::PRIMARY)
    }

    /// The grid with `id`, if any.
    pub fn get(&self, id: GridId) -> Option<&Grid> {
        self.grids
            .binary_search_by_key(&id, |g| g.id)
            .ok()
            .map(|i| &self.grids[i])
    }

    /// The grid with `id`, mutably, if any.
    pub fn get_mut(&mut self, id: GridId) -> Option<&mut Grid> {
        self.grids
            .binary_search_by_key(&id, |g| g.id)
            .ok()
            .map(|i| &mut self.grids[i])
    }

    /// The first grid. Every game has at least one.
    ///
    /// Panics when there are no grids.
    pub fn primary(&self) -> &Grid {
        self.grids.first().expect("the game has no grids")
    }

    /// The first grid, mutably.
    ///
    /// Panics when there are no grids.
    pub fn primary_mut(&mut self) -> &mut Grid {
        self.grids.first_mut().expect("the game has no grids")
    }

    /// Every grid, in id order.
    pub fn iter(&self) -> impl Iterator<Item = &Grid> {
        self.grids.iter()
    }

    /// Every grid, mutably, in id order.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Grid> {
        self.grids.iter_mut()
    }

    /// Number of grids.
    pub fn len(&self) -> usize {
        self.grids.len()
    }

    /// Whether there are no grids.
    pub fn is_empty(&self) -> bool {
        self.grids.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::TileKind;

    #[test]
    fn grids_get_sequential_ids_and_stay_in_order() {
        let mut grids = Grids::new();
        let a = grids.spawn_grid(
            TileMap::filled(4, 4, TileKind::Floor),
            GridTransform::IDENTITY,
            true,
        );
        let b = grids.spawn_grid(
            TileMap::filled(2, 3, TileKind::Floor),
            GridTransform::IDENTITY,
            false,
        );
        assert_eq!((a, b), (GridId::PRIMARY, GridId(1)));
        assert_eq!(grids.primary().id, a);
        assert_eq!(grids.get(b).unwrap().tile_map.height(), 3);
        assert!(grids.get(GridId(7)).is_none());
        assert_eq!(grids.iter().map(|g| g.id).collect::<Vec<_>>(), vec![a, b]);
    }

    #[test]
    fn a_new_grid_has_state_sized_to_its_map() {
        let grid = Grid::new(
            GridId(3),
            TileMap::filled(5, 2, TileKind::Floor),
            GridTransform::IDENTITY,
            false,
        );
        assert_eq!((grid.atmos.width(), grid.atmos.height()), (5, 2));
        // The light map covers the map: its last tile reads without panicking.
        assert_eq!(grid.light.light(4, 1).level, 0);
    }

    #[test]
    fn insert_keeps_id_order() {
        let mut grids = Grids::new();
        for id in [4, 1, 9] {
            grids.insert(Grid::new(
                GridId(id),
                TileMap::filled(1, 1, TileKind::Floor),
                GridTransform::IDENTITY,
                true,
            ));
        }
        assert_eq!(
            grids.iter().map(|g| g.id.0).collect::<Vec<_>>(),
            vec![1, 4, 9]
        );
        assert_eq!(grids.next_id(), GridId(10));
    }
}
