// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Levels: the stack of tile layers a grid is made of.
//!
//! A grid is one or more **levels** tall, stacked by `z`. Level 0 is the
//! grid's base level; levels above it have positive `z` and levels below it
//! negative `z`, so a grid can span, say, −2 to +1. Every level has the same
//! width and height, so the tile above `(x, y, z)` is `(x, y, z + 1)`.
//!
//! [`Levels`] is addressed by `z` only: no code outside it turns a `z` into
//! a vector index, and nothing caches how many levels a grid has, so levels
//! can be added on top or underneath later. See `docs/design/z-levels.md`.

use std::collections::BTreeMap;

use crate::game::atmosphere::Atmosphere;
use crate::game::defs::StatOverrides;
use crate::game::grid::TileOverride;
use crate::game::lighting::LightMap;
use crate::game::power::PowerStatus;
use crate::game::tile_set::TileSet;
use crate::game::world::TileMap;

/// One level of a grid: its tiles and the simulation state that lives per
/// tile.
pub struct Level {
    /// Tiles, tile states, subfloor, underlay and headings.
    pub tile_map: TileMap,
    /// Gas in each tile.
    pub atmos: Atmosphere,
    /// Light level of each tile, rebuilt by the light system.
    pub light: LightMap,
    /// Which machines are powered, rebuilt by the power system.
    pub power: PowerStatus,
    /// Stockpile tiles and what each takes, by `(x, y)`
    /// ([`crate::game::storage::stockpile`]). Saved.
    pub stockpiles: BTreeMap<(u16, u16), crate::game::defs::StockpileFilter>,
    /// What each battery tile holds, by `(x, y)`; one without an entry is
    /// empty ([`crate::game::power::battery`]). Saved.
    pub batteries: crate::game::power::battery::Charges,
    /// The work each mining module has done on its present rock, by
    /// `(x, y)` ([`crate::game::mining`]). Saved.
    pub mining: crate::game::mining::Drilled,
    /// The ticks each laser turret waits before its next shot, by `(x, y)`
    /// ([`crate::game::turrets`]). Saved.
    pub turrets: crate::game::turrets::Cooling,
    /// The ore in each loaded refinery and how far it is, by `(x, y)`
    /// ([`crate::game::refining`]). Saved.
    pub refining: crate::game::refining::Loads,
    /// The ice in each ice melter, as millilitres of water, by `(x, y)`
    /// ([`crate::game::pipes::water`]). Saved.
    pub melters: BTreeMap<(u16, u16), u32>,
    /// The trays that grow something or are to, by `(x, y)`
    /// ([`crate::game::farming`]). Saved.
    pub trays: crate::game::farming::Trays,
    /// What each fabricator is to make and what is in it, by `(x, y)`
    /// ([`crate::game::fabricator`]). Saved.
    pub fabricators: crate::game::fabricator::Fabricators,
    /// The parts in its machines, by `(x, y)`
    /// ([`crate::game::crafting::parts`]). Saved.
    pub installed_parts: crate::game::crafting::parts::TileParts,
    /// The active radars that ping or cool down, by `(x, y)`
    /// ([`crate::game::sensors`]). Saved.
    pub radars: crate::game::sensors::Radars,
    /// How its pumps, valves and tanks are set, by `(x, y)`; one without an
    /// entry is as it was built ([`crate::game::pipes`]). Saved.
    pub fittings: BTreeMap<(u16, u16), crate::game::pipes::Fitting>,
    /// How what is on signal wires is set and what it sends, by tile; one
    /// with no entry is as it was built ([`crate::game::signals`]). Saved.
    pub wired: BTreeMap<(u16, u16), crate::game::signals::Wired>,
    /// Tiles whose stats differ from their definitions, by tile. An entry
    /// applies only while the tile is still `kind`: rebuilt or removed, the
    /// tile goes back to its definition. Changed only through the methods
    /// below, which count each change in `overrides_generation`.
    tile_overrides: BTreeMap<(u16, u16), TileOverride>,
    /// Bumped by every change to `tile_overrides`, so caches of what they
    /// feed (power) compare one number instead of the map. Derived, never
    /// saved: a loaded level starts a fresh count, and fresh caches.
    overrides_generation: u64,
    /// The tiles objects block walking on ([`crate::game::objects`]):
    /// derived from the objects, rebuilt every tick, never saved.
    blocked_by_objects: TileSet,
    /// Bumped when `blocked_by_objects` comes out different. Never saved.
    objects_generation: u64,
}

impl Level {
    /// Whether an object (a reactor) blocks walking on `(x, y)`.
    pub fn blocked_by_object(&self, x: u16, y: u16) -> bool {
        self.blocked_by_objects.contains(x, y)
    }

    /// Whether objects block walking onto any of its tiles.
    pub fn any_blocked_by_objects(&self) -> bool {
        !self.blocked_by_objects.is_empty()
    }

    /// Whether walking onto `(x, y)` is blocked: by its tile (out of bounds,
    /// a wall, a closed door) or by an object on it.
    pub fn is_blocked(&self, x: u16, y: u16) -> bool {
        self.tile_map.is_blocked(x, y) || self.blocked_by_object(x, y)
    }

    /// Replace the tiles objects block walking on.
    pub fn set_blocked_by_objects(&mut self, tiles: impl IntoIterator<Item = (u16, u16)>) {
        let size = (self.tile_map.width(), self.tile_map.height());
        let tiles = TileSet::of(size, tiles);
        if self.blocked_by_objects != tiles {
            self.blocked_by_objects = tiles;
            self.objects_generation += 1;
        }
    }

    /// Counts the changes of which tiles objects block, for caches of ways
    /// over the level.
    pub fn objects_generation(&self) -> u64 {
        self.objects_generation
    }

    /// A level over `tile_map` with empty air, light and power and no
    /// overrides.
    pub fn new(tile_map: TileMap) -> Self {
        let (w, h) = (tile_map.width(), tile_map.height());
        Level {
            tile_map,
            atmos: Atmosphere::new(w, h),
            light: LightMap::new(w, h),
            power: PowerStatus::new(),
            stockpiles: BTreeMap::new(),
            batteries: BTreeMap::new(),
            mining: BTreeMap::new(),
            turrets: BTreeMap::new(),
            refining: BTreeMap::new(),
            melters: BTreeMap::new(),
            trays: BTreeMap::new(),
            fabricators: BTreeMap::new(),
            installed_parts: BTreeMap::new(),
            radars: BTreeMap::new(),
            fittings: BTreeMap::new(),
            wired: BTreeMap::new(),
            tile_overrides: BTreeMap::new(),
            overrides_generation: 0,
            blocked_by_objects: TileSet::default(),
            objects_generation: 0,
        }
    }

    /// Every tile override, by tile.
    pub fn tile_overrides(&self) -> &BTreeMap<(u16, u16), TileOverride> {
        &self.tile_overrides
    }

    /// A count that changes whenever the tile overrides do.
    pub fn overrides_generation(&self) -> u64 {
        self.overrides_generation
    }

    /// Give tile `(x, y)` stats that differ from its definition, replacing
    /// any override it had (which is returned).
    pub fn set_tile_override(
        &mut self,
        x: u16,
        y: u16,
        tile_override: TileOverride,
    ) -> Option<TileOverride> {
        self.overrides_generation += 1;
        self.tile_overrides.insert((x, y), tile_override)
    }

    /// Take tile `(x, y)`'s override away, if it has one.
    pub fn remove_tile_override(&mut self, x: u16, y: u16) -> Option<TileOverride> {
        let removed = self.tile_overrides.remove(&(x, y));
        if removed.is_some() {
            self.overrides_generation += 1;
        }
        removed
    }

    /// The overrides of tile `(x, y)` if it is still the kind they were
    /// made for.
    pub fn tile_override(&self, x: u16, y: u16) -> Option<&StatOverrides> {
        let o = self.tile_overrides.get(&(x, y))?;
        (self.tile_map.tile(x, y) == Some(o.kind)).then_some(&o.stats)
    }
}

/// A grid's levels, from its lowest `z` up, contiguous.
///
/// A `TileMap` converts into a stack of one level, at `z` 0.
pub struct Levels {
    /// The `z` of `levels[0]`.
    lowest: i16,
    /// Every level, lowest first. Never empty.
    levels: Vec<Level>,
}

impl Levels {
    /// One level, at `z` 0.
    pub fn single(level: Level) -> Self {
        Levels {
            lowest: 0,
            levels: vec![level],
        }
    }

    /// Levels from `lowest` up, in order. `None` when `levels` is empty or
    /// their sizes differ (every level of a grid has the same footprint).
    pub fn from_levels(lowest: i16, levels: Vec<Level>) -> Option<Self> {
        let first = levels.first()?;
        let size = (first.tile_map.width(), first.tile_map.height());
        let same = levels
            .iter()
            .all(|l| (l.tile_map.width(), l.tile_map.height()) == size);
        let fits = i16::try_from(levels.len())
            .ok()
            .and_then(|n| lowest.checked_add(n - 1))
            .is_some();
        (same && fits).then_some(Levels { lowest, levels })
    }

    fn index(&self, z: i16) -> Option<usize> {
        let i = usize::try_from(i32::from(z) - i32::from(self.lowest)).ok()?;
        (i < self.levels.len()).then_some(i)
    }

    /// The level at `z`, if the grid has one there.
    pub fn get(&self, z: i16) -> Option<&Level> {
        self.index(z).map(|i| &self.levels[i])
    }

    /// The level at `z`, mutably, if the grid has one there.
    pub fn get_mut(&mut self, z: i16) -> Option<&mut Level> {
        self.index(z).map(|i| &mut self.levels[i])
    }

    /// Whether the grid has a level at `z`.
    pub fn contains(&self, z: i16) -> bool {
        self.index(z).is_some()
    }

    /// The lowest level's `z`.
    pub fn lowest(&self) -> i16 {
        self.lowest
    }

    /// Where to arrive when nothing else picks a level: level 0 when the
    /// grid has one, else its lowest level.
    pub fn base_z(&self) -> i16 {
        if self.contains(0) {
            0
        } else {
            self.lowest
        }
    }

    /// The highest level's `z`.
    pub fn highest(&self) -> i16 {
        // `from_levels` checked that this fits.
        self.lowest + (self.levels.len() as i16 - 1)
    }

    /// Every `z`, lowest first.
    pub fn zs(&self) -> std::ops::RangeInclusive<i16> {
        self.lowest..=self.highest()
    }

    /// Every level with its `z`, lowest first.
    pub fn iter(&self) -> impl Iterator<Item = (i16, &Level)> {
        self.zs().zip(self.levels.iter())
    }

    /// Every level with its `z`, mutably, lowest first.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (i16, &mut Level)> {
        self.zs().zip(self.levels.iter_mut())
    }

    /// The level at `lower_z` and the one above it, both mutably, when the
    /// grid has both.
    pub fn pair_mut(&mut self, lower_z: i16) -> Option<(&mut Level, &mut Level)> {
        let i = self.index(lower_z)?;
        if i + 1 >= self.levels.len() {
            return None;
        }
        let (low, high) = self.levels.split_at_mut(i + 1);
        Some((&mut low[i], &mut high[0]))
    }

    /// The width and height every level shares.
    pub fn size(&self) -> (u16, u16) {
        let map = &self.levels[0].tile_map;
        (map.width(), map.height())
    }
}

impl From<TileMap> for Levels {
    fn from(tile_map: TileMap) -> Self {
        Levels::single(Level::new(tile_map))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::TileKind;

    fn level(kind: TileKind) -> Level {
        Level::new(TileMap::filled(3, 2, kind))
    }

    #[test]
    fn a_single_level_is_level_zero() {
        let levels = Levels::single(level(TileKind::Floor));
        assert_eq!(levels.zs(), 0..=0);
        assert!(levels.get(0).is_some());
        assert!(levels.get(1).is_none());
        assert!(levels.get(-1).is_none());
        assert_eq!(levels.size(), (3, 2));
    }

    #[test]
    fn levels_can_reach_below_zero() {
        let stack = vec![
            level(TileKind::Ground),
            level(TileKind::Floor),
            level(TileKind::Wall),
        ];
        let levels = Levels::from_levels(-2, stack).unwrap();
        assert_eq!((levels.lowest(), levels.highest()), (-2, 0));
        assert_eq!(levels.base_z(), 0);
        assert_eq!(
            levels.get(-2).unwrap().tile_map.tile(0, 0),
            Some(TileKind::Ground)
        );
        assert_eq!(
            levels.get(0).unwrap().tile_map.tile(0, 0),
            Some(TileKind::Wall)
        );
        assert!(!levels.contains(1));
        assert!(!levels.contains(-3));
        let zs: Vec<i16> = levels.iter().map(|(z, _)| z).collect();
        assert_eq!(zs, vec![-2, -1, 0]);
    }

    #[test]
    fn levels_must_share_a_footprint_and_not_be_empty() {
        let other = Level::new(TileMap::filled(4, 2, TileKind::Floor));
        assert!(Levels::from_levels(0, vec![level(TileKind::Floor), other]).is_none());
        assert!(Levels::from_levels(0, Vec::new()).is_none());
    }

    #[test]
    fn a_stack_past_the_top_z_is_refused() {
        let stack = vec![level(TileKind::Floor), level(TileKind::Floor)];
        assert!(Levels::from_levels(i16::MAX, stack).is_none());
        let above = Levels::from_levels(2, vec![level(TileKind::Floor)]).unwrap();
        assert_eq!(above.base_z(), 2);
    }

    #[test]
    fn an_override_applies_only_to_its_kind() {
        let mut l = level(TileKind::Floor);
        l.set_tile_override(
            1,
            1,
            TileOverride {
                kind: TileKind::Wall,
                stats: StatOverrides::default(),
            },
        );
        assert!(l.tile_override(1, 1).is_none());
        l.tile_map.set_tile(1, 1, TileKind::Wall).unwrap();
        assert!(l.tile_override(1, 1).is_some());
    }

    #[test]
    fn every_override_change_moves_the_generation() {
        let mut l = level(TileKind::Floor);
        let o = TileOverride {
            kind: TileKind::Floor,
            stats: StatOverrides::default(),
        };
        let start = l.overrides_generation();
        assert!(l.remove_tile_override(1, 1).is_none());
        assert_eq!(l.overrides_generation(), start, "nothing removed");
        l.set_tile_override(1, 1, o.clone());
        let set = l.overrides_generation();
        assert_ne!(set, start);
        assert_eq!(l.set_tile_override(1, 1, o.clone()), Some(o));
        assert_ne!(l.overrides_generation(), set, "replaced");
        let replaced = l.overrides_generation();
        assert!(l.remove_tile_override(1, 1).is_some());
        assert_ne!(l.overrides_generation(), replaced);
        assert!(l.tile_overrides().is_empty());
    }
}
