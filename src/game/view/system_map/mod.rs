//! The system map for its window: every site the player's side knows of and
//! no more of each than it knows, the player's ships, the hull sensors and
//! the active radar's ping.

use crate::game::defs::{Defs, PingDef};
use crate::game::engine::GameEngine;
use crate::game::grid::{Grid, GridId};
use crate::game::sector::{
    drive_fuel, scan_steps, trip::Trip, Body, BodyId, Drive, IntelLevel, SectorId, SectorSite,
    SiteKind,
};
use crate::game::sensors::RadarView;
use crate::game::sensors::{hearing, working_consoles, Hearing};
use crate::game::workplace::workers;
use crate::game::world::{Position, TileKind};

/// What is known of a site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapKnown {
    /// Something is there.
    Blip,
    /// Its kind.
    Rough(SiteKind),
    /// What it is, and how heavy (in tons), as a ping tells. `richness`, the
    /// ore veins in each asteroid of a field, is known only to those who have
    /// been there.
    Resolved {
        kind: SiteKind,
        name: String,
        tons: u32,
        richness: Option<u16>,
    },
}

/// A site at least known to be there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSite {
    pub id: SectorId,
    pub coords: (i32, i32),
    /// The planet, moon or belt it is by.
    pub by: BodyId,
    pub known: MapKnown,
    /// From where distances are measured ([`SystemMapView::from`]).
    pub distance: u32,
    /// The fuel to fly there, if its kind is known, it is not here and the
    /// ship is not under way already.
    pub fuel: Option<u32>,
    /// The ticks that takes.
    pub takes: Option<u32>,
    /// Whether the ship at whose helm the map was opened can engage its
    /// drive for it now, or why not; `None` with the map opened elsewhere,
    /// and for where the ship is.
    pub drive: Option<Result<(), &'static str>>,
    /// Of a blip, how far its kind is worked out, in percent.
    pub scanned: u32,
    /// Whether the sensors hear it, and someone listens.
    pub hearing: Hearing,
    pub visited: bool,
    /// An outpost nobody holds any more.
    pub cleared: bool,
}

impl MapSite {
    /// Whether it is only a way round a planet or moon.
    pub fn is_orbit(&self) -> bool {
        let orbit = |kind| kind == SiteKind::Orbit;
        matches!(self.known, MapKnown::Resolved { kind, .. } if orbit(kind))
    }
}

/// One of the player's ships, or where distances are measured from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapShip {
    pub grid: GridId,
    pub name: String,
    pub sector: SectorId,
    pub coords: (i32, i32),
    /// What it is by.
    pub by: BodyId,
    /// The fuel its drive could use.
    pub fuel: u64,
    /// Its trip, under way.
    pub trip: Option<Trip>,
}

/// The sensors of one kind, or the sensor consoles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSensor {
    pub kind: TileKind,
    pub name: String,
    pub built: u32,
    pub powered: u32,
}

/// The active radars' ping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapPing {
    /// The radar that can ping now, or why none can.
    pub check: Result<Position, &'static str>,
    /// Where that radar is on the map.
    pub from: (i32, i32),
    /// Ticks until the first radar has cooled down; 0 for none cooling.
    pub wait: u32,
    /// What a ping takes and gets.
    pub def: PingDef,
}

/// The system map as the player's side knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemMapView {
    /// The sun, planets, moons and belts, by [`BodyId`]: known from the
    /// start.
    pub bodies: Vec<Body>,
    pub sites: Vec<MapSite>,
    /// The player's ships that fly, by grid.
    pub ships: Vec<MapShip>,
    /// Where distances and fuel are from: the ship at whose helm the map was
    /// opened, else the player's first ship; `None` for home, with no ship.
    pub from: Option<MapShip>,
    pub at_helm: bool,
    /// The telescopes, passive radars and active radars, in that order.
    pub sensors: Vec<MapSensor>,
    pub consoles: MapSensor,
    /// Whether someone is at a console with power.
    pub manned: bool,
    pub ping: MapPing,
}

impl SystemMapView {
    pub fn site(&self, id: SectorId) -> Option<&MapSite> {
        self.sites.iter().find(|s| s.id == id)
    }

    pub fn body(&self, id: BodyId) -> Option<&Body> {
        self.bodies.get(usize::from(id.0))
    }

    /// The trip of the ship at whose helm the map was opened.
    pub fn trip(&self) -> Option<&Trip> {
        self.from.as_ref().filter(|_| self.at_helm)?.trip.as_ref()
    }

    /// The orbit a ship can go into round `id`; the station's place for its
    /// moon.
    pub fn orbit(&self, id: BodyId) -> Option<&MapSite> {
        let round = |s: &&MapSite| s.by == id && s.is_orbit();
        self.sites.iter().find(round)
    }
}

impl GameEngine {
    /// The system map; with `at_helm`, opened from the helm the player is at,
    /// for that ship to fly by.
    pub fn system_map_view(&self, at_helm: bool) -> SystemMapView {
        let flown = self.piloting().map(|p| p.grid).filter(|_| at_helm);
        let ours = || self.grids().iter().filter(|g| g.owner.is_player());
        let ships: Vec<MapShip> = ours()
            .filter(|g| !g.anchored)
            .filter_map(|g| self.map_ship(g))
            .collect();
        let from = match flown {
            Some(grid) => ships.iter().find(|s| s.grid == grid),
            None => ships.first(),
        };
        let from = from.cloned();
        let here = from.as_ref().map_or(SectorId::HOME, |s| s.sector);
        let known = self.sector_map().sites.iter();
        let drive = flown.and_then(|id| Drive::of(&self.ecs, self.grids(), id).ok());
        let sites = known.filter_map(|site| self.map_site(site, here, drive));
        SystemMapView {
            bodies: self.sector_map().bodies.clone(),
            sites: sites.collect(),
            at_helm: flown.is_some(),
            sensors: [
                TileKind::Telescope,
                TileKind::PassiveRadar,
                TileKind::ActiveRadar,
            ]
            .map(|kind| count(self.defs(), ours(), kind))
            .to_vec(),
            consoles: count(self.defs(), ours(), TileKind::SensorConsole),
            manned: ours()
                .flat_map(working_consoles)
                .any(|at| !workers(&self.ecs, at).is_empty()),
            ping: self.map_ping(here),
            ships,
            from,
        }
    }

    fn map_ship(&self, grid: &Grid) -> Option<MapShip> {
        let map = self.sector_map();
        Some(MapShip {
            grid: grid.id,
            name: grid.label(),
            sector: grid.sector,
            coords: map.coords(grid.sector)?,
            by: map.by(grid.sector)?,
            trip: map.trip_in(grid.sector).cloned(),
            fuel: drive_fuel(&self.ecs, self.grids(), grid.id),
        })
    }

    /// What is known of `site`, seen from `here`; `None` if nothing is.
    fn map_site(&self, site: &SectorSite, here: SectorId, drive: Option<Drive>) -> Option<MapSite> {
        let known = match site.intel {
            IntelLevel::Unknown => return None,
            IntelLevel::Blip => MapKnown::Blip,
            IntelLevel::RoughType => MapKnown::Rough(site.kind),
            IntelLevel::Resolved => MapKnown::Resolved {
                kind: site.kind,
                name: site.name.clone(),
                tons: site.tons,
                richness: site.visited.then_some(site.richness),
            },
        };
        let map = self.sector_map();
        let away = site.id != here;
        let def = &self.defs().sectors;
        let known_way = away && known != MapKnown::Blip && !here.is_under_way();
        Some(MapSite {
            id: site.id,
            coords: site.coords,
            by: site.by,
            distance: map.distance(here, site.id)?,
            fuel: map.fuel(def, here, site.id).filter(|_| known_way),
            takes: map.trip(def, here, site.id).filter(|_| known_way),
            drive: drive.filter(|_| away).map(|d| d.check(&self.ecs, site.id)),
            scanned: {
                let (blip, rough) = scan_steps();
                let got = site.scan_progress.clamp(blip, rough) - blip;
                got * 100 / (rough - blip)
            },
            hearing: hearing(&self.ecs, map, self.grids(), site),
            visited: site.visited,
            cleared: site.cleared,
            known,
        })
    }

    /// The radar that can ping, best one in sector `here`; else why the one
    /// nearest to it can't.
    fn map_ping(&self, here: SectorId) -> MapPing {
        let radars = self.radars();
        let sector = |r: &&RadarView| self.grids().sector_of(r.at.grid);
        let ready = radars.iter().filter(|r| r.check.is_ok());
        let ready = ready.min_by_key(|r| sector(r) != here);
        let cooling = radars.iter().filter(|r| r.wait > 0).min_by_key(|r| r.wait);
        let first = ready.or(cooling).or(radars.first());
        MapPing {
            check: match first {
                None => Err("No active radar"),
                Some(radar) => radar.check.map(|()| radar.at),
            },
            wait: match ready {
                Some(_) => 0,
                None => cooling.map_or(0, |r| r.wait),
            },
            from: first
                .and_then(|r| self.sector_map().coords(sector(&r)))
                .unwrap_or((0, 0)),
            def: self.defs().sensors.ping().unwrap_or_default(),
        }
    }
}

/// How many of `kind` there are on `grids`, and have power.
fn count<'a>(defs: &Defs, grids: impl Iterator<Item = &'a Grid>, kind: TileKind) -> MapSensor {
    let (mut built, mut powered) = (0, 0);
    for level in grids.flat_map(|g| g.levels.iter().map(|(_, level)| level)) {
        let map = &level.tile_map;
        built += map.cells().0.iter().filter(|&&k| k == kind).count();
        let on = level.power.powered.iter();
        powered += on.filter(|&&(x, y)| map.tile(x, y) == Some(kind)).count();
    }
    MapSensor {
        kind,
        name: defs.tile(kind).name.clone(),
        built: built as u32,
        powered: powered as u32,
    }
}

#[cfg(test)]
mod tests;
