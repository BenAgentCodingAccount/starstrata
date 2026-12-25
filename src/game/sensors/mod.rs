//! Hull sensors find the sites of the system map and tell what they are.
//!
//! A telescope, a passive radar or an active radar hangs on the outside of
//! a hull as a mining module does ([`crate::game::mining::mount`]) and takes
//! its power through that wall. From wherever its grid is on the map it gets
//! something of every site in reach: how much depends on what the site looks
//! like and how far off it is ([`SensorDef::strength`]). Any one of them is
//! enough to learn all there is to know of a site; each is quick with some
//! and slow with others.
//!
//! The first two listen all the time they have power. An active radar does
//! nothing until it is told to ping ([`crate::game::GameEngine::ping`],
//! between ticks): then it draws a burst of power for a tick, batteries
//! helping, and gets a lot at once, but whoever is hostile and in reach has
//! heard it ([`SectorSite::hostile_exposure`]), and raids come of it
//! ([`crate::game::raid`]). Sensors see those coming ([`warning`]).
//!
//! What they get adds up as the site's scan progress, which decides how much
//! is known of it ([`SectorSite::scan`]). A sensor console with someone at it
//! (`console.rs`) makes every sensor of its grid better by their
//! skill, and teaches them. Crew do that by themselves with nothing else to
//! do ([`crate::game::jobs::JobKind::ManSensors`]), a shift at a time. The
//! numbers are in `sensors.ron`.
//!
//! [`SensorDef::strength`]: crate::game::defs::SensorDef::strength

use std::collections::BTreeMap;

use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::activity::other;
use crate::game::defs::{Defs, SensorDef};
use crate::game::grid::{Grid, Grids};
use crate::game::level::Level;
use crate::game::schedule::with_grids;
use crate::game::sector::{IntelLevel, SectorId, SectorMap, SectorSite, SiteKind};
use crate::game::world::{Position, TileKind};

mod console;
mod ping;
mod status;
#[cfg(test)]
mod tests;

use console::{best_at_consoles, staff};
pub use console::{is_ready, ready_consoles, tend, tend_system, working_consoles};
pub(crate) use ping::are_valid;
pub use ping::{ping_check, RadarView, NO_POWER};
pub use status::status;

/// Where an active radar is between pings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Radar {
    /// Ticks until it can ping again.
    pub wait: u32,
    /// It was told to ping, and does on the next tick.
    pub pinging: bool,
}

/// The active radars of a level that ping or cool down, by `(x, y)`.
pub type Radars = BTreeMap<(u16, u16), Radar>;

/// What the radars of `level` that ping draw this tick, in place of their
/// tile's own draw.
pub fn draws<'a>(level: &'a Level, defs: &'a Defs) -> impl Iterator<Item = ((u16, u16), u32)> + 'a {
    let spike = defs.sensors.ping().map_or(0, |p| p.power_spike);
    let draw = defs.tile(TileKind::ActiveRadar).power_draw + spike;
    let pinging = level.radars.iter().filter(|(_, r)| r.pinging);
    pinging.map(move |(&at, _)| (at, draw))
}

/// A powered hull sensor or sensor console of the player's.
#[derive(Debug, Clone, Copy)]
struct Powered {
    at: Position,
    kind: TileKind,
}

/// The hull sensors and sensor consoles of `grid` that have power, by level
/// and tile.
fn powered(grid: &Grid) -> impl Iterator<Item = Powered> + '_ {
    grid.levels.iter().flat_map(move |(z, level)| {
        level.power.powered.iter().filter_map(move |&(x, y)| {
            let kind = level.tile_map.tile(x, y)?;
            let ours = kind.is_hull_sensor() || kind == TileKind::SensorConsole;
            ours.then_some(Powered {
                at: Position::new(grid.id, x, y, z),
                kind,
            })
        })
    })
}

/// What a sensor of kind `def` in sector `from` gets of `site`.
fn strength(map: &SectorMap, def: &SensorDef, from: SectorId, site: &SectorSite) -> u32 {
    let distance = map.distance(from, site.id);
    distance.map_or(0, |d| def.strength(site.signature, d))
}

/// Whether anything of `grid`'s with power has a site to scan in reach: a
/// reason to sit at its consoles.
pub fn has_work(map: &SectorMap, defs: &Defs, grid: &Grid) -> bool {
    let left = map.sites.iter().filter(|s| s.intel < IntelLevel::Resolved);
    let left: Vec<&SectorSite> = left.collect();
    !left.is_empty()
        && powered(grid)
            .filter_map(|p| defs.sensors.of(p.kind))
            .any(|def| {
                left.iter()
                    .any(|site| strength(map, def, grid.sector, site) > 0)
            })
}

/// Whether a powered sensor of the player's that listens by itself gets
/// something of `site`.
pub fn is_scanned(map: &SectorMap, defs: &Defs, grids: &Grids, site: &SectorSite) -> bool {
    let ours = grids.iter().filter(|g| g.owner.is_player());
    ours.flat_map(|g| powered(g).map(move |p| (g.sector, p.kind)))
        .filter_map(|(from, kind)| Some((from, defs.sensors.of(kind)?)))
        .any(|(from, def)| def.ping.is_none() && strength(map, def, from, site) > 0)
}

/// How many ticks before they arrive in `sector` raiders are seen: by the
/// best powered sensor the player has there, with whoever is at the consoles.
pub fn warning(world: &World, grids: &Grids, sector: SectorId) -> u32 {
    let defs = &world.resource::<Defs>().sensors;
    let ours = grids.in_sector(sector).filter(|g| g.owner.is_player());
    let of_grid = |grid: &Grid| {
        let on: Vec<Powered> = powered(grid).collect();
        let seen = on.iter().filter_map(|p| defs.of(p.kind));
        let best = seen.map(|def| def.raid_warning).max();
        best.map_or(0, |ticks| ticks * best_at_consoles(world, &on) / 100)
    };
    ours.map(of_grid).max().unwrap_or(0)
}

/// Something the sensors brought, told once all of them are done.
enum Found {
    Site(SectorId, IntelLevel),
    Pinged(Position, bool),
}

/// Sensor system: a tick of every sensor the player has, after power. By
/// grid, level and tile; what one gets does not depend on another.
pub fn sensor_system(world: &mut World) {
    with_grids(world, |world, grids| {
        cool(grids);
        let mut map = world
            .remove_resource::<SectorMap>()
            .expect("every game has a system map");
        let mut found = Vec::new();
        // With every site known only a ping still does anything: it is heard.
        let left = map.sites.iter().any(|s| s.intel < IntelLevel::Resolved);
        for grid in grids.iter().filter(|g| g.owner.is_player()) {
            if !left && !pings(grid) {
                continue;
            }
            let on: Vec<Powered> = powered(grid).collect();
            if on.is_empty() {
                continue;
            }
            let pct = best_at_consoles(world, &on);
            scan(world, &mut map, grid, &on, pct, &mut found);
        }
        for grid in grids.iter_mut() {
            for (z, level) in grid.levels.iter_mut() {
                let ping = world.resource::<Defs>().sensors.ping();
                let wait = ping.map_or(0, |p| p.cooldown_ticks);
                let ids = (grid.id, z);
                for at in end_pings(level, wait) {
                    let (tile, went) = at;
                    let at = Position::new(ids.0, tile.0, tile.1, ids.1);
                    found.push(Found::Pinged(at, went));
                }
            }
        }
        staff(world, grids, &map);
        world.insert_resource(map);
        for news in found {
            match news {
                Found::Site(id, intel) => other::scanned(world, id, intel),
                Found::Pinged(at, went) => other::pinged(world, at, went),
            }
        }
    });
}

/// Whether a radar of `grid` was told to ping.
fn pings(grid: &Grid) -> bool {
    let mut levels = grid.levels.iter();
    levels.any(|(_, level)| level.radars.values().any(|r| r.pinging))
}

/// Every radar one tick nearer its next ping; one taken down is forgotten.
fn cool(grids: &mut Grids) {
    for grid in grids.iter_mut() {
        for (_, level) in grid.levels.iter_mut() {
            let map = &level.tile_map;
            level.radars.retain(|&(x, y), radar| {
                radar.wait = radar.wait.saturating_sub(1);
                map.tile(x, y) == Some(TileKind::ActiveRadar) && *radar != Radar::default()
            });
        }
    }
}

/// Radars told to ping did, if they had the power, and wait `wait` ticks
/// for the next. Which they were, and whether they did.
fn end_pings(level: &mut Level, wait: u32) -> Vec<((u16, u16), bool)> {
    let powered = &level.power.powered;
    let pinging = level.radars.iter_mut().filter(|(_, r)| r.pinging);
    let done = pinging.map(|(&at, radar)| {
        let went = powered.binary_search(&at).is_ok();
        *radar = Radar {
            wait: if went { wait } else { 0 },
            pinging: false,
        };
        (at, went)
    });
    done.collect()
}

/// A tick of the sensors `on` of `grid`, each `pct` percent as good as by
/// itself, over every site in reach.
fn scan(
    world: &World,
    map: &mut SectorMap,
    grid: &Grid,
    on: &[Powered],
    pct: u32,
    found: &mut Vec<Found>,
) {
    let defs = &world.resource::<Defs>().sensors;
    let pinging = |at: Position| {
        let level = grid.level(at.z);
        level.is_some_and(|l| l.radars.get(&at.xy()).is_some_and(|r| r.pinging))
    };
    // What works this tick, and whether it is a ping.
    let working: Vec<&SensorDef> = on
        .iter()
        .filter_map(|p| Some((defs.of(p.kind)?, p.at)))
        .filter(|(def, at)| def.ping.is_none() || pinging(*at))
        .map(|(def, _)| def)
        .collect();
    if working.is_empty() {
        return;
    }
    for i in 0..map.sites.len() {
        let site = &map.sites[i];
        if site.kind == SiteKind::Home {
            continue;
        }
        let (mut parts, mut heard) = (0, 0);
        for def in &working {
            let got = strength(map, def, grid.sector, site);
            let points = if def.ping.is_some() { 1000 } else { 1 };
            parts += got * pct * points / 100;
            heard += if got > 0 { def.emission } else { 0 };
        }
        let site = &mut map.sites[i];
        if site.kind == SiteKind::HostileOutpost {
            site.hostile_exposure = site.hostile_exposure.saturating_add(heard);
        }
        if let Some(intel) = site.scan(parts) {
            found.push(Found::Site(site.id, intel));
        }
    }
}
