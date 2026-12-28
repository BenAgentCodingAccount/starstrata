//! Hull sensors find the sites of the system map and tell what they are.
//!
//! A telescope, a passive radar or an active radar hangs on the outside of
//! a hull as a mining module does ([`crate::game::mining::mount`]) and takes
//! its power through that wall.
//!
//! The first two **listen**, all round and all the time they have power, and
//! hear what gives off heat or radio, slowly, fainter the farther off
//! ([`SensorsDef::heard`]). By themselves they only find that something is
//! there. With someone at a sensor console of the same grid (`console.rs`)
//! they work out what kind of thing it is, enough to fly there, and never
//! more. Crew sit there by themselves while there is such a contact to work
//! out ([`crate::game::jobs::JobKind::ManSensors`]), a shift at a time.
//!
//! An active radar does nothing until it is told to **ping**, into a cone
//! ([`PingAim`], `ping.rs`; [`crate::game::GameEngine::ping`], between
//! ticks): then it draws a burst of power for a tick, batteries helping, and
//! gets a lot at once of all in it ([`PingDef::points`]). Only a ping finds
//! what is cold and silent, and tells a site's name and size from afar. But
//! whoever is hostile and in the cone has heard it
//! ([`SectorSite::hostile_exposure`]), and raids come of it
//! ([`crate::game::raid`]).
//!
//! Sensors also see attacks coming ([`warning`]), earlier with someone at a
//! console, which is what an order to keep watch there is for.
//!
//! What they get adds up as the site's scan progress, which decides how much
//! is known of it ([`SectorSite::scan`]). The numbers are in `sensors.ron`.
//!
//! [`SensorsDef::heard`]: crate::game::defs::SensorsDef::heard
//! [`PingDef::points`]: crate::game::defs::PingDef::points

use std::collections::BTreeMap;

use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::activity::other;
use crate::game::defs::Defs;
use crate::game::grid::{Grid, Grids};
use crate::game::level::Level;
use crate::game::schedule::{with_grids, TickCount};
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
pub use ping::{ping_check, PingAim, RadarView, NO_POWER};
pub use status::status;

/// Where an active radar is between pings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Radar {
    /// Ticks until it can ping again.
    pub wait: u32,
    /// Where it was told to ping, which it does on the next tick.
    pub pinging: Option<PingAim>,
}

/// The active radars of a level that ping or cool down, by `(x, y)`.
pub type Radars = BTreeMap<(u16, u16), Radar>;

/// What the radars of `level` that ping draw this tick, in place of their
/// tile's own draw.
pub fn draws<'a>(level: &'a Level, defs: &'a Defs) -> impl Iterator<Item = ((u16, u16), u32)> + 'a {
    let spike = defs.sensors.ping().map_or(0, |p| p.power_spike);
    let draw = defs.tile(TileKind::ActiveRadar).power_draw + spike;
    let pinging = level.radars.iter().filter(|(_, r)| r.pinging.is_some());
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

/// How often sensors listen, in ticks.
const LISTEN_EVERY: u64 = 10;

/// What the powered sensors `on` of a grid in sector `from` hear of `site`
/// together, in thousandths of a point.
fn heard(map: &SectorMap, defs: &Defs, on: &[Powered], from: SectorId, site: &SectorSite) -> u32 {
    if site.is_silent() {
        return 0;
    }
    let Some(distance) = map.distance(from, site.id) else {
        return 0;
    };
    let listening = on.iter().filter_map(|p| defs.sensors.of(p.kind));
    let of = |sensor| defs.sensors.heard(sensor, site.signature, distance);
    listening.map(of).sum()
}

/// What is being done to know more of a site by listening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hearing {
    /// No powered sensor hears it.
    Nothing,
    /// One does, with nobody at the consoles there.
    Heard,
    /// And someone at one works out what it is.
    WorkedOn,
}

/// How well `site` is heard by the player's sensors now.
pub fn hearing(world: &World, map: &SectorMap, grids: &Grids, site: &SectorSite) -> Hearing {
    let defs = world.resource::<Defs>();
    let mut best = Hearing::Nothing;
    for grid in grids.iter().filter(|g| g.owner.is_player()) {
        let on: Vec<Powered> = powered(grid).collect();
        if heard(map, defs, &on, grid.sector, site) == 0 {
            continue;
        }
        if best_at_consoles(world, &on).is_some() {
            return Hearing::WorkedOn;
        }
        best = Hearing::Heard;
    }
    best
}

/// What `amount` is with the best of whoever is at the consoles, `rate`
/// percent good at it: that much more, and `manned_percent` on top. The
/// same with nobody there.
fn with_watch(defs: &Defs, amount: u32, rate: Option<u32>) -> u32 {
    let pct = rate.map_or(100, |r| r.max(100) + defs.sensors.manned_percent);
    amount * pct / 100
}

/// How many ticks before they arrive in `sector` raiders are seen: by the
/// best powered sensor the player has there, with whoever is at the consoles.
pub fn warning(world: &World, grids: &Grids, sector: SectorId) -> u32 {
    best_there(world, grids, sector, |def| def.raid_warning)
}

/// How much of the time that stones for `sector` are on their way the
/// player's sensors see them, of `all`: half of it, longer with someone at
/// a console, and none without a sensor.
pub fn sees_stones(world: &World, grids: &Grids, sector: SectorId, all: u32) -> u32 {
    best_there(world, grids, sector, |_| all / 2).min(all)
}

fn best_there(
    world: &World,
    grids: &Grids,
    sector: SectorId,
    of: impl Fn(&crate::game::defs::SensorDef) -> u32,
) -> u32 {
    let defs = world.resource::<Defs>();
    let ours = grids.in_sector(sector).filter(|g| g.owner.is_player());
    let of_grid = |grid: &Grid| {
        let on: Vec<Powered> = powered(grid).collect();
        let seen = on.iter().filter_map(|p| defs.sensors.of(p.kind));
        let best = seen.map(&of).max();
        best.map_or(0, |ticks| {
            with_watch(defs, ticks, best_at_consoles(world, &on))
        })
    };
    ours.map(of_grid).max().unwrap_or(0)
}

/// Something the sensors brought, told once all of them are done.
enum Found {
    Site(SectorId, IntelLevel),
    /// A radar did, or had not the power; and whether something answered.
    Pinged(Position, bool, bool),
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
        let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
        let listens = (tick + 1).is_multiple_of(LISTEN_EVERY);
        let mut answered = Vec::new();
        for grid in grids.iter().filter(|g| g.owner.is_player()) {
            if !listens && !pings(grid) {
                continue;
            }
            let on: Vec<Powered> = powered(grid).collect();
            if on.is_empty() {
                continue;
            }
            let manned = best_at_consoles(world, &on);
            if listens {
                listen(world, &mut map, grid, &on, manned, &mut found);
            }
            answered.extend(ping(world, &mut map, grid, &on, manned, &mut found));
        }
        for grid in grids.iter_mut() {
            for (z, level) in grid.levels.iter_mut() {
                let ping = world.resource::<Defs>().sensors.ping();
                let wait = ping.map_or(0, |p| p.cooldown_ticks);
                let ids = (grid.id, z);
                for at in end_pings(level, wait) {
                    let (tile, went) = at;
                    let at = Position::new(ids.0, tile.0, tile.1, ids.1);
                    found.push(Found::Pinged(at, went, answered.contains(&at)));
                }
            }
        }
        staff(world, grids, &map);
        world.insert_resource(map);
        for news in found {
            match news {
                Found::Site(id, intel) => other::scanned(world, id, intel),
                Found::Pinged(at, went, answer) => other::pinged(world, at, went, answer),
            }
        }
    });
}

/// Whether a radar of `grid` was told to ping.
fn pings(grid: &Grid) -> bool {
    let mut levels = grid.levels.iter();
    levels.any(|(_, level)| level.radars.values().any(|r| r.pinging.is_some()))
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
    let pinging = level.radars.iter_mut().filter(|(_, r)| r.pinging.is_some());
    let done = pinging.map(|(&at, radar)| {
        let went = powered.binary_search(&at).is_ok();
        *radar = Radar {
            wait: if went { wait } else { 0 },
            pinging: None,
        };
        (at, went)
    });
    done.collect()
}

/// What the sensors `on` of `grid` hear in a while, of every site: enough to
/// find it, and, with someone at a console (`manned`), to know its kind.
fn listen(
    world: &World,
    map: &mut SectorMap,
    grid: &Grid,
    on: &[Powered],
    manned: Option<u32>,
    found: &mut Vec<Found>,
) {
    let defs = world.resource::<Defs>();
    let most = match manned {
        Some(_) => IntelLevel::RoughType,
        None => IntelLevel::Blip,
    };
    for i in 0..map.sites.len() {
        let site = &map.sites[i];
        if site.intel > most || site.is_silent() {
            continue;
        }
        let parts = heard(map, defs, on, grid.sector, site) * manned.unwrap_or(100) / 100;
        let site = &mut map.sites[i];
        if let Some(intel) = site.scan(parts, most) {
            found.push(Found::Site(site.id, intel));
        }
    }
}

/// The radars among `on` told to ping, do. Returns those something new
/// answered.
fn ping(
    world: &World,
    map: &mut SectorMap,
    grid: &Grid,
    on: &[Powered],
    manned: Option<u32>,
    found: &mut Vec<Found>,
) -> Vec<Position> {
    let defs = world.resource::<Defs>();
    let (Some(def), Some(from)) = (defs.sensors.ping(), map.coords(grid.sector)) else {
        return Vec::new();
    };
    let mut answered = Vec::new();
    for at in on.iter().map(|p| p.at) {
        let radar = grid.level(at.z).and_then(|l| l.radars.get(&at.xy()));
        let Some(aim) = radar.and_then(|r| r.pinging) else {
            continue;
        };
        for site in map.sites.iter_mut() {
            let to = (site.coords.0 - from.0, site.coords.1 - from.1);
            if site.kind == SiteKind::Home || !aim.covers(to) {
                continue;
            }
            let distance = crate::game::sector::apart(site.coords, from);
            if distance > def.reach_of(aim.width) {
                continue;
            }
            if site.kind == SiteKind::HostileOutpost {
                site.hostile_exposure = site.hostile_exposure.saturating_add(def.emission);
            }
            let points = def.points(site.signature, distance, aim.width);
            let points = with_watch(defs, points, manned);
            if let Some(intel) = site.scan(points * 1000, IntelLevel::Resolved) {
                answered.push(at);
                found.push(Found::Site(site.id, intel));
            }
        }
    }
    answered
}
