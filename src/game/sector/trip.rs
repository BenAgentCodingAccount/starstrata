//! Trips: ships between two sites. For as long as it takes, a ship and all
//! docked to it are in a sector of their own ([`Trip::sector`]) with nothing
//! else in it, so nothing meets, sees or shoots at them, and everyone aboard
//! goes on as ever. The ship lies still there; how far it has come is only a
//! number, which gives where it is on the system map.
//!
//! Nobody gets off on the way: the airlocks onto space are kept shut
//! ([`shut_outside`]) and nobody steps out or lets go
//! ([`crate::game::spacewalk`]). A ship can turn round at any time
//! ([`Trip::turn`]), and has then as far to go back as it has come.

use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::bodies::BodyId;
use super::sites::{apart, SectorMap};
use super::SectorId;
use crate::game::grid::{Grid, GridId, Grids};
use crate::game::heading::Heading;
use crate::game::systems::{person_at, push_items_off};
use crate::game::world::{Position, TileKind, TileState};

/// The sectors of ships under way are numbered from here; no map has this
/// many sites.
const UNDER_WAY: u16 = 60_000;

impl SectorId {
    /// Whether it is that of a ship under way.
    pub fn is_under_way(self) -> bool {
        self.0 >= UNDER_WAY
    }
}

/// A ship between two sites.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trip {
    pub ship: GridId,
    /// Where its grids are on the way.
    pub sector: SectorId,
    pub from: SectorId,
    pub to: SectorId,
    /// The ticks from `from` it is, of the `long` between them.
    pub gone: u32,
    pub long: u32,
    /// Whether it turned round, and goes to `from`.
    pub back: bool,
}

impl Trip {
    /// The site it goes to now.
    pub fn bound_for(&self) -> SectorId {
        if self.back {
            self.from
        } else {
            self.to
        }
    }

    /// The site it would go to if it turned round.
    pub fn behind(&self) -> SectorId {
        if self.back {
            self.to
        } else {
            self.from
        }
    }

    /// The ticks until it is there.
    pub fn left(&self) -> u32 {
        if self.back {
            self.gone
        } else {
            self.long - self.gone
        }
    }

    pub(super) fn turn(&mut self) {
        self.back = !self.back;
    }

    /// A tick further. Whether it is there.
    pub(super) fn go_on(&mut self) -> bool {
        self.gone = match self.back {
            true => self.gone.saturating_sub(1),
            false => (self.gone + 1).min(self.long),
        };
        self.left() == 0
    }

    /// How much of the way is behind it, of 65536: it speeds up over the
    /// first half and slows down over the second.
    fn share(&self) -> i64 {
        const ALL: i64 = 65536;
        let t = i64::from(self.gone) * ALL / i64::from(self.long.max(1));
        let slow = |t: i64| 2 * t * t / ALL;
        if t < ALL / 2 {
            slow(t)
        } else {
            ALL - slow(ALL - t)
        }
    }
}

/// `ticks` as minutes and seconds.
pub fn how_long(ticks: u32) -> String {
    let seconds = ticks.div_ceil(10);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl SectorMap {
    /// The trip of the ship in `sector`, if that is under way.
    pub fn trip_in(&self, sector: SectorId) -> Option<&Trip> {
        self.trips.iter().find(|t| t.sector == sector)
    }

    /// Whether there is a sector `id`: a site's, or a ship's under way.
    pub fn has(&self, id: SectorId) -> bool {
        self.get(id).is_some() || self.trip_in(id).is_some()
    }

    /// Where on the map `sector` is; a ship under way is on the line between
    /// its two sites.
    pub fn coords(&self, sector: SectorId) -> Option<(i32, i32)> {
        if let Some(site) = self.get(sector) {
            return Some(site.coords);
        }
        let trip = self.trip_in(sector)?;
        let (a, b) = (self.get(trip.from)?.coords, self.get(trip.to)?.coords);
        let on = |a: i32, b: i32| a + (i64::from(b - a) * trip.share() / 65536) as i32;
        Some((on(a.0, b.0), on(a.1, b.1)))
    }

    /// The body `sector` is by; for a ship under way the nearer end's.
    pub fn by(&self, sector: SectorId) -> Option<BodyId> {
        let near = self.trip_in(sector).map(|t| match t.gone * 2 < t.long {
            true => t.from,
            false => t.to,
        });
        Some(self.get(near.unwrap_or(sector))?.by)
    }

    /// What the player's side calls `sector`.
    pub fn name_of(&self, sector: SectorId) -> String {
        let site = |id| self.get(id).map(|s| s.label());
        let trip = self.trip_in(sector);
        let bound = trip.and_then(|t| site(t.bound_for()));
        match bound {
            Some(to) => format!("under way to {to}"),
            None => site(sector).unwrap_or("open space".to_string()),
        }
    }

    /// Put `ship` on its way from `from` to `to`, `long` ticks. Its sector.
    pub(super) fn set_off(
        &mut self,
        ship: GridId,
        (from, to): (SectorId, SectorId),
        long: u32,
    ) -> SectorId {
        let free = |id: &SectorId| self.trip_in(*id).is_none();
        let sector = (UNDER_WAY..).map(SectorId).find(free);
        let sector = sector.expect("fewer ships than numbers");
        self.trips.push(Trip {
            ship,
            sector,
            from,
            to,
            gone: 0,
            long: long.max(1),
            back: false,
        });
        sector
    }

    /// What is wrong with a loaded trip, if anything.
    pub(super) fn trip_fault(&self) -> Option<String> {
        let wrong = |t: &&Trip| {
            let same = self.trips.iter().filter(|o| o.sector == t.sector);
            !t.sector.is_under_way()
                || same.count() != 1
                || self.get(t.from).is_none()
                || self.get(t.to).is_none()
                || t.long == 0
                || t.gone > t.long
        };
        let bad = self.trips.iter().find(wrong)?;
        Some(format!("the trip of grid {} is wrong", bad.ship.0))
    }

    /// How far apart two sectors are on the map, rounded down.
    pub fn distance(&self, a: SectorId, b: SectorId) -> Option<u32> {
        Some(apart(self.coords(a)?, self.coords(b)?))
    }
}

/// Whether the tile at `at` is an airlock onto space, docked to nothing.
pub fn opens_on_space(grids: &Grids, at: Position) -> bool {
    let level = grids.get(at.grid).and_then(|g| g.level(at.z));
    level.is_some_and(|l| {
        let map = &l.tile_map;
        let space = |way| {
            let beside = at.faced(way).and_then(|(x, y)| map.tile(x, y));
            beside.is_none_or(|k| k == TileKind::Space)
        };
        map.tile(at.x, at.y) == Some(TileKind::Airlock)
            && Heading::ALL.into_iter().any(space)
            && grids.docks.link_at(at).is_none()
    })
}

/// Whether `at` is an airlock kept shut, for the ship is under way.
pub fn kept_shut(grids: &Grids, at: Position) -> bool {
    grids.sector_of(at.grid).is_under_way() && opens_on_space(grids, at)
}

/// The airlocks of `grid` onto space that are open.
fn open_outside(grids: &Grids, grid: &Grid) -> Vec<Position> {
    let mut found = Vec::new();
    for (z, level) in grid.levels.iter() {
        let map = &level.tile_map;
        for (i, _) in map
            .cells()
            .0
            .iter()
            .enumerate()
            .filter(|(_, &k)| k == TileKind::Airlock)
        {
            let wide = usize::from(map.width());
            let at = Position::new(grid.id, (i % wide) as u16, (i / wide) as u16, z);
            let sealed = Some(TileState::Airlock { sealed: true });
            if map.state(at.x, at.y) != sealed && opens_on_space(grids, at) {
                found.push(at);
            }
        }
    }
    found
}

/// Shut every airlock of `tree` onto space, but one with someone in it.
/// Whether all are shut.
pub(super) fn shut_outside(world: &mut World, grids: &mut Grids, tree: &[GridId]) -> bool {
    let open = tree.iter().filter_map(|&id| grids.get(id));
    let open: Vec<_> = open.flat_map(|g| open_outside(grids, g)).collect();
    let mut all = true;
    for at in open {
        if person_at(world, at) {
            all = false;
            continue;
        }
        let level = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z));
        let Some(level) = level else { continue };
        let shut = TileState::Airlock { sealed: true };
        let _ = level.tile_map.set_state(at.x, at.y, shut);
        push_items_off(world, at, &level.tile_map);
    }
    all
}
