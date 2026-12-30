// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Grids: a station or a ship, each with its own tiles and simulation state.
//!
//! A **grid** is one connected structure in space. A station is a grid that
//! cannot move; a ship is a grid that can. A grid is a stack of one or more
//! [`Level`]s (see [`crate::game::level`]), each with its own [`TileMap`],
//! atmosphere, light map and power, and the same tick systems run on each of
//! them. Entities say which grid and level they are on through
//! [`crate::game::world::Position`]; their tile coordinates are local to
//! that grid.
//!
//! See `docs/design/grids.md` for the whole design. Grids join by docking:
//! see [`crate::game::dock`].

use crate::game::dock::Docks;
use crate::game::level::{Level, Levels};
use crate::game::sector::SectorId;
use crate::game::trig::{angle_delta, rotate};
use crate::game::world::TileKind;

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
/// - `angle`: a binary angle, 65536 steps per full turn, clockwise;
/// - `level`: the world level of the grid's level 0. A grid's level `z` is
///   at world level `level + z`. It changes only in whole steps, so it is
///   never blended for drawing.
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
    /// World level of the grid's level 0.
    pub level: i16,
}

impl GridTransform {
    /// At the origin, unrotated.
    pub const IDENTITY: GridTransform = GridTransform {
        x: 0,
        y: 0,
        angle: 0,
        level: 0,
    };

    /// A transform at whole tile `(x, y)`, turned by `angle`, at world
    /// level 0.
    pub const fn at_tile(x: i64, y: i64, angle: u16) -> Self {
        GridTransform {
            x: x * TRANSFORM_UNITS_PER_TILE,
            y: y * TRANSFORM_UNITS_PER_TILE,
            angle,
            level: 0,
        }
    }

    /// Map a point from this grid's tile space to the parent space (both in
    /// 1/65536 tiles).
    pub fn to_parent(&self, x: i64, y: i64) -> (i64, i64) {
        let (rx, ry) = rotate(x, y, self.angle);
        (self.x + rx, self.y + ry)
    }

    /// Map a point from the parent space to this grid's tile space (both in
    /// 1/65536 tiles). The inverse of [`Self::to_parent`], up to rounding.
    pub fn from_parent(&self, x: i64, y: i64) -> (i64, i64) {
        rotate(x - self.x, y - self.y, self.angle.wrapping_neg())
    }

    /// This transform as seen from `frame`: where this grid sits, and how it
    /// is turned, in the tile space of the grid whose transform is `frame`.
    ///
    /// Renderers draw every grid in the frame of the grid you are on.
    pub fn relative_to(&self, frame: &GridTransform) -> GridTransform {
        let (x, y) = frame.from_parent(self.x, self.y);
        GridTransform {
            x,
            y,
            angle: self.angle.wrapping_sub(frame.angle),
            level: self.level.wrapping_sub(frame.level),
        }
    }

    /// The transform a fraction `t` of the way from `self` to `to`, where
    /// `t` runs from 0 (`self`) to 65536 (`to`). The angle takes the short
    /// way round. The world level is a jump, not a slide: it is `to`'s.
    /// Integer maths only, so the simulation may use it too: drawing blends
    /// between ticks with it, and collisions sub-step a move with it.
    pub fn lerp(&self, to: &GridTransform, t: u32) -> GridTransform {
        let t = i128::from(t.min(65536));
        let step = |a: i64, b: i64| -> i64 {
            (i128::from(a) + (i128::from(b) - i128::from(a)) * t / 65536) as i64
        };
        let turn = i128::from(angle_delta(self.angle, to.angle)) * t / 65536;
        GridTransform {
            x: step(self.x, to.x),
            y: step(self.y, to.y),
            angle: self.angle.wrapping_add(turn as i16 as u16),
            level: to.level,
        }
    }
}

/// The stats of one tile that differ from its definition.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TileOverride {
    /// The tile kind the overrides belong to.
    pub kind: TileKind,
    /// The overridden stats.
    pub stats: crate::game::defs::StatOverrides,
}

/// How far a grid moves each tick: `x`, `y` in 1/65536 tiles in its
/// parent's space, `angle` in binary-angle steps (clockwise). Flight sets
/// it from the helm controls each tick; nothing keeps it between ticks yet
/// (no inertia), but it is saved so inertia can come without a format
/// change.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
pub struct GridVelocity {
    /// Movement along x per tick, in 1/65536 tiles.
    pub x: i64,
    /// Movement along y per tick, in 1/65536 tiles.
    pub y: i64,
    /// Turn per tick, in binary-angle steps (clockwise).
    pub angle: i16,
}

/// One station or ship.
pub struct Grid {
    /// This grid's id.
    pub id: GridId,
    /// The grid's levels: tiles, air, light, power and overrides, by `z`.
    pub levels: Levels,
    /// Which sector it is in: only grids of one sector meet
    /// ([`crate::game::sector`]). Saved.
    pub sector: SectorId,
    /// Where the grid is in space, in its sector.
    pub transform: GridTransform,
    /// An anchored grid never moves (a station).
    pub anchored: bool,
    /// How far the grid moved on the last tick; see [`GridVelocity`].
    pub velocity: GridVelocity,
    /// Where the grid was before the last tick, for drawing between ticks
    /// ([`Grid::drawn_transform`]). Presentation only: not saved or
    /// hashed, and the simulation never reads it.
    pub previous_transform: GridTransform,
    /// Whose grid it is. Saved.
    pub owner: GridOwner,
    /// Whether its mining modules drill, switched at its helm
    /// ([`crate::game::mining`]). Off at first. Saved.
    pub mining_on: bool,
    /// Whether they mine whatever is in reach, not only what is marked. Off
    /// at first. Saved.
    pub auto_mine: bool,
    /// What they have brought in since it last undocked. Saved.
    pub mined: crate::game::mining::Trip,
    /// Its pipes and what is in them ([`crate::game::pipes`]). The nets
    /// are saved.
    pub pipes: crate::game::pipes::Pipes,
    /// Its signal wires and what they carry ([`crate::game::signals`]); found
    /// again on load.
    pub signals: crate::game::signals::Signals,
    /// Whether it is a ship still being built, not launched yet
    /// ([`crate::game::shipyard`]): it doesn't undock or fly. Saved.
    pub unfinished: bool,
    /// What it is called ("Station", "Shuttle"); empty when it has no name
    /// ([`Grid::label`]). It may change in play: whatever shows it reads it
    /// here. Saved.
    pub name: String,
    /// Its machines over time, for the player's. Saved.
    pub machine_log: crate::game::machine_log::MachineLog,
}

/// Whose a grid, or a person ([`crate::game::allegiance::Allegiance`]),
/// is: the player's, nobody's, or a faction's (by number).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum GridOwner {
    Player,
    Neutral,
    Faction(u16),
}

impl GridOwner {
    /// Whether it is the player's.
    pub fn is_player(self) -> bool {
        self == GridOwner::Player
    }

    /// Whether `self` is friendly to `other`. For now only an owner to
    /// itself (no diplomacy yet; neutral grids are friendly to no one).
    pub fn is_friendly_to(self, other: GridOwner) -> bool {
        self == other && self != GridOwner::Neutral
    }

    /// Whether `self` and `other` fight: either is a faction, and they
    /// are not the same one. The player and the neutral never fight each
    /// other. (Later, a reputation table.)
    pub fn is_hostile_to(self, other: GridOwner) -> bool {
        let faction = |o: GridOwner| matches!(o, GridOwner::Faction(_));
        self != other && (faction(self) || faction(other))
    }
}

impl Grid {
    /// Where to draw the grid a fraction `t` of the way through the tick
    /// after the last one (0 = where it was before the last tick, 65536 =
    /// where it is now).
    pub fn drawn_transform(&self, t: u32) -> GridTransform {
        self.previous_transform.lerp(&self.transform, t)
    }

    /// The level at `z`, if the grid has one there.
    pub fn level(&self, z: i16) -> Option<&Level> {
        self.levels.get(z)
    }

    /// The level at `z`, mutably, if the grid has one there.
    pub fn level_mut(&mut self, z: i16) -> Option<&mut Level> {
        self.levels.get_mut(z)
    }

    /// Whether the grid moved or turned on the last tick.
    pub fn moving(&self) -> bool {
        self.previous_transform != self.transform
    }

    /// A grid made of `levels`. A bare `TileMap` makes a grid one level
    /// tall, with empty air, light and power.
    pub fn new(
        id: GridId,
        levels: impl Into<Levels>,
        transform: GridTransform,
        anchored: bool,
    ) -> Self {
        Grid {
            id,
            levels: levels.into(),
            sector: SectorId::HOME,
            mining_on: false,
            auto_mine: false,
            mined: Default::default(),
            unfinished: false,
            pipes: Default::default(),
            signals: Default::default(),
            transform,
            anchored,
            velocity: GridVelocity::default(),
            previous_transform: transform,
            // The first grid (the station a game starts on) is the
            // player's; any other is nobody's until said otherwise.
            owner: if id == GridId::PRIMARY {
                GridOwner::Player
            } else {
                GridOwner::Neutral
            },
            name: String::new(),
            machine_log: Default::default(),
        }
    }

    /// Its name, or "Grid <id>" when it has none.
    pub fn label(&self) -> String {
        if self.name.is_empty() {
            format!("Grid {}", self.id.0)
        } else {
            self.name.clone()
        }
    }
}

/// Every grid in the game, in id order.
#[derive(Default, bevy_ecs::system::Resource)]
pub struct Grids {
    grids: Vec<Grid>,
    /// No grid gets an id below this: those before it may have been taken
    /// away. Saved.
    pub first_free: GridId,
    /// Dock links between the grids.
    pub docks: Docks,
}

impl Grids {
    /// The middle of tile `at` in its sector's space; `None` on no grid.
    pub fn middle_of(&self, at: crate::game::world::Position) -> Option<(i64, i64)> {
        let middle =
            |v: u16| i64::from(v) * TRANSFORM_UNITS_PER_TILE + TRANSFORM_UNITS_PER_TILE / 2;
        let pose = self.get(at.grid)?.transform;
        Some(pose.to_parent(middle(at.x), middle(at.y)))
    }

    /// The world level `at` is on; `None` on no grid.
    pub fn world_level(&self, at: crate::game::world::Position) -> Option<i16> {
        Some(self.get(at.grid)?.transform.level.saturating_add(at.z))
    }

    /// No grids.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a grid made of `levels` and return its id: the one place grids
    /// are created, for the demo today and for player-built ships later. A
    /// bare `TileMap` makes a grid one level tall.
    pub fn spawn_grid(
        &mut self,
        levels: impl Into<Levels>,
        transform: GridTransform,
        anchored: bool,
    ) -> GridId {
        let id = self.next_id();
        self.grids
            .push(Grid::new(id, levels.into(), transform, anchored));
        id
    }

    /// Add a grid that already has an id (loading a save). Keeps id order.
    ///
    /// Refuses a grid whose id is taken (a corrupt save), leaving the grids
    /// as they were.
    pub fn insert(&mut self, grid: Grid) -> Result<(), &'static str> {
        match self.grids.binary_search_by_key(&grid.id, |g| g.id) {
            Ok(_) => Err("duplicate grid id"),
            Err(at) => {
                self.grids.insert(at, grid);
                Ok(())
            }
        }
    }

    /// The id the next spawned grid gets.
    pub fn next_id(&self) -> GridId {
        let last = self.grids.last();
        let next = last.map_or(GridId::PRIMARY, |g| GridId(g.id.0 + 1));
        next.max(self.first_free)
    }

    /// Take the grid `id` away, and its dock link to its parent. Its id is
    /// never used again. The caller sees to what stood on it.
    pub fn remove(&mut self, id: GridId) -> Option<Grid> {
        let at = self.grids.binary_search_by_key(&id, |g| g.id).ok()?;
        self.first_free = self.next_id();
        self.docks.remove(id);
        Some(self.grids.remove(at))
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

    /// Open the closed door at `at` (on its own grid and level); `true`
    /// when there was one. See [`crate::game::world::TileMap::open_closed_door`].
    pub fn open_closed_door(&mut self, at: crate::game::world::Position) -> bool {
        self.get_mut(at.grid)
            .and_then(|g| g.level_mut(at.z))
            .is_some_and(|l| l.tile_map.open_closed_door(at.x, at.y))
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

    /// Every grid of every sector, in id order. To compare places in space
    /// use [`Grids::in_sector`].
    pub fn iter(&self) -> impl Iterator<Item = &Grid> {
        self.grids.iter()
    }

    /// Every grid, mutably, in id order.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Grid> {
        self.grids.iter_mut()
    }

    /// Two different grids, both mutably, in the order asked. `None` when
    /// either is missing or they are the same grid.
    pub fn pair_mut(&mut self, a: GridId, b: GridId) -> Option<(&mut Grid, &mut Grid)> {
        if a == b {
            return None;
        }
        let ia = self.grids.binary_search_by_key(&a, |g| g.id).ok()?;
        let ib = self.grids.binary_search_by_key(&b, |g| g.id).ok()?;
        if ia < ib {
            let (lo, hi) = self.grids.split_at_mut(ib);
            Some((&mut lo[ia], &mut hi[0]))
        } else {
            let (lo, hi) = self.grids.split_at_mut(ia);
            Some((&mut hi[0], &mut lo[ib]))
        }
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
    use crate::game::world::{TileKind, TileMap};

    #[test]
    fn lerp_runs_from_one_transform_to_the_other() {
        let a = GridTransform {
            x: 0,
            y: 100,
            angle: 65_000,
            level: 0,
        };
        let b = GridTransform {
            x: 1000,
            y: -100,
            angle: 536,
            level: 0,
        };
        assert_eq!(a.lerp(&b, 0), a);
        assert_eq!(a.lerp(&b, 65536), b);
        assert_eq!(a.lerp(&b, 1 << 20), b, "t past the end clamps");
        // Halfway, and the angle takes the short way across zero.
        assert_eq!(
            a.lerp(&b, 32768),
            GridTransform {
                x: 500,
                y: 0,
                angle: 0,
                level: 0,
            }
        );
    }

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
        assert_eq!(grids.get(b).unwrap().level(0).unwrap().tile_map.height(), 3);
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
        assert_eq!(
            (
                grid.level(0).unwrap().atmos.width(),
                grid.level(0).unwrap().atmos.height()
            ),
            (5, 2)
        );
        // The light map covers the map: its last tile reads without panicking.
        assert_eq!(grid.level(0).unwrap().light.light(4, 1).level, 0);
    }

    #[test]
    fn to_parent_and_from_parent_invert_each_other() {
        let t = GridTransform {
            x: 120 << 16,
            y: -(7 << 16) + 123,
            angle: 0x1555,
            level: 0,
        };
        for (x, y) in [(0, 0), (3 << 16, 5 << 16), (-(40 << 16), 17 << 16)] {
            let (px, py) = t.to_parent(x, y);
            let (bx, by) = t.from_parent(px, py);
            assert!((bx - x).abs() <= 2 && (by - y).abs() <= 2, "({x}, {y})");
        }
    }

    #[test]
    fn a_quarter_turn_maps_tiles_exactly() {
        // Turned a quarter clockwise: local +x points down (+y) in the parent.
        let t = GridTransform::at_tile(10, 20, 0x4000);
        assert_eq!(t.to_parent(1 << 16, 0), (10 << 16, 21 << 16));
        assert_eq!(t.to_parent(0, 1 << 16), (9 << 16, 20 << 16));
    }

    #[test]
    fn relative_to_a_frame_moves_into_its_tile_space() {
        let station = GridTransform::at_tile(5, 5, 0);
        let ship = GridTransform::at_tile(15, 5, 0x2000);
        let rel = ship.relative_to(&station);
        assert_eq!((rel.x, rel.y, rel.angle), (10 << 16, 0, 0x2000));
        // Seen from the ship, the station is turned the other way.
        let back = station.relative_to(&ship);
        assert_eq!(back.angle, 0x2000u16.wrapping_neg());
        // Any frame seen from itself is the identity.
        let own = ship.relative_to(&ship);
        assert_eq!((own.x, own.y, own.angle), (0, 0, 0));
        // A point on the ship lands in the same place either way round.
        let p = (2 << 16, 3 << 16);
        let via_world = station.from_parent(ship.to_parent(p.0, p.1).0, ship.to_parent(p.0, p.1).1);
        let direct = rel.to_parent(p.0, p.1);
        assert!((via_world.0 - direct.0).abs() <= 2 && (via_world.1 - direct.1).abs() <= 2);
    }

    #[test]
    fn insert_keeps_id_order() {
        let mut grids = Grids::new();
        for id in [4, 1, 9] {
            grids
                .insert(Grid::new(
                    GridId(id),
                    TileMap::filled(1, 1, TileKind::Floor),
                    GridTransform::IDENTITY,
                    true,
                ))
                .unwrap();
        }
        assert_eq!(
            grids.iter().map(|g| g.id.0).collect::<Vec<_>>(),
            vec![1, 4, 9]
        );
        assert_eq!(grids.next_id(), GridId(10));
    }

    #[test]
    fn insert_refuses_a_taken_id() {
        let grid = |w| {
            Grid::new(
                GridId(3),
                TileMap::filled(w, 1, TileKind::Floor),
                GridTransform::IDENTITY,
                true,
            )
        };
        let mut grids = Grids::new();
        grids.insert(grid(1)).unwrap();
        assert_eq!(grids.insert(grid(2)), Err("duplicate grid id"));
        assert_eq!(grids.len(), 1);
        let kept = grids.get(GridId(3)).unwrap().level(0).unwrap();
        assert_eq!(kept.tile_map.width(), 1, "the first grid is kept");
    }
}
