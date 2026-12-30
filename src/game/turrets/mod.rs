//! Laser turrets: a wired tile that shoots the enemies of whoever owns its
//! grid, by itself.
//!
//! A turret ([`TileKind::LaserTurret`]) is built on a floor, or on a Space
//! tile against the outer side of a hull wall ([`mount`]), where its power
//! comes through that wall ([`crate::game::power::grid_networks`]).
//!
//! Each tick it has power ([`turret_system`]) it cools down, and once cool
//! it shoots the nearest living enemy in range, in its arc and in sight,
//! on any grid of its sector or adrift in it, at its world level. Those who are down come
//! after everyone who is up, and only while nobody who is up is about
//! ([`threatened`]). It holds its fire while anything but an enemy
//! would take the shot: a crew mate, a window, a machine
//! ([`crate::game::guns::flight::first_struck`]). What it shoots is a shot
//! like any gun's, so armour, damage to walls and tracers are the guns' own.
//!
//! Without power it does nothing, not even cool down. The ticks it still
//! waits are kept in [`crate::game::level::Level::turrets`] (saved). Its
//! numbers are its tile's `turret` in `tiles.ron`
//! ([`crate::game::defs::TurretDef`]).

use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::ai::foes::{everyone, everyone_adrift, Fighter};
use crate::game::ai::line_of_fire::{offset_to, risk_towards, Line, Risk};
use crate::game::defs::{Defs, Stat, StatOverrides, PLAIN};
use crate::game::grid::{GridOwner, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::guns::fire::{leaving, let_fly, stray};
use crate::game::guns::flight::first_struck;
use crate::game::guns::path::Point;
use crate::game::guns::{Projectile, Weapon};
use crate::game::heading::Heading;
use crate::game::medical::is_downed;
use crate::game::schedule::with_grids;
use crate::game::sight::in_sight_of;
use crate::game::trig::{cos_q30, ONE_Q30};
use crate::game::workplace::level_of;
use crate::game::world::{Position, TileKind, TileMap};

/// The ticks each turret still waits before its next shot, by `(x, y)`. One
/// without an entry is ready.
pub type Cooling = BTreeMap<(u16, u16), u16>;

/// The shooter's id of a turret's shots: nobody's, so they pass no one by.
const NOBODY: u64 = u64::MAX;

/// The way a turret on the Space tile `(x, y)` of `map` would face: straight
/// away from the first hull tile it can hang on (north, south, west, east of
/// it) with Space, or the map's edge, in front. `None` where there is none.
pub fn mount(defs: &Defs, map: &TileMap, x: u16, y: u16) -> Option<Heading> {
    let mut ways = Heading::ALL.into_iter();
    ways.find(|&facing| hangs(defs, map, (x, y), facing))
}

/// Whether a turret on the Space tile `(x, y)` can hang there facing
/// `facing`: on a hull tile that is flat on that side.
pub fn hangs(defs: &Defs, map: &TileMap, (x, y): (u16, u16), facing: Heading) -> bool {
    let hull = facing.opposite().step(x, y);
    let hull = hull.filter(|&at| map.is_flush(at, facing));
    let hull = hull.and_then(|(x, y)| map.tile(x, y));
    let front = facing.step(x, y).and_then(|(x, y)| map.tile(x, y));
    hull.is_some_and(|kind| defs.turret().mounts_on.contains(&kind))
        && front.is_none_or(|kind| kind == TileKind::Space)
}

/// Turret system: a tick of every turret that has power, by grid, level and
/// `(y, x)`. Runs after `projectile_system`, which flies the shots of
/// earlier ticks, and flies a new shot's first tick itself, as the gun
/// system does.
pub fn turret_system(world: &mut World) {
    with_grids(world, |world, grids| {
        let ready = cool(grids);
        if ready.is_empty() {
            return;
        }
        for at in ready {
            // Looked up for each: the one before may have killed someone.
            let Some(foe) = aim(world, grids, at) else {
                continue;
            };
            shoot(world, grids, at, &foe);
        }
    });
}

/// A tick of cooling down for every powered turret; the ones ready to shoot,
/// in order. Turrets that are gone are forgotten.
fn cool(grids: &mut Grids) -> Vec<Position> {
    let mut ready = Vec::new();
    for grid in grids.iter_mut() {
        let id = grid.id;
        for (z, level) in grid.levels.iter_mut() {
            let map = &level.tile_map;
            let is_turret = |x, y| map.tile(x, y) == Some(TileKind::LaserTurret);
            level.turrets.retain(|&(x, y), _| is_turret(x, y));
            let first = ready.len();
            for &(x, y) in &level.power.powered {
                if !is_turret(x, y) {
                    continue;
                }
                if let Some(wait) = level.turrets.get_mut(&(x, y)) {
                    *wait = wait.saturating_sub(1);
                    if *wait > 0 {
                        continue;
                    }
                    level.turrets.remove(&(x, y));
                }
                ready.push(Position::new(id, x, y, z));
            }
            ready[first..].sort_unstable_by_key(|at| (at.y, at.x));
        }
    }
    ready
}

/// Someone alive on the level of a turret, on a tile or adrift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Mark {
    who: Entity,
    id: u64,
    side: GridOwner,
    /// Their middle in the sector.
    at: Point,
    /// The tile they are on; `None` adrift.
    tile: Option<Position>,
}

/// The way from the turret at `at` to whom it would shoot now, were it cool,
/// in its grid's tile space; `None` with nobody to shoot.
pub(crate) fn aims_at(world: &World, grids: &Grids, at: Position) -> Option<Point> {
    offset_to(grids, at, aim(world, grids, at)?.at)
}

/// Everyone in the sector and on the world level of the turret at `at`:
/// `all` on their tiles, and those adrift.
fn marks(world: &World, grids: &Grids, all: &[Fighter], at: Position) -> Vec<Mark> {
    let (sector, level) = (grids.sector_of(at.grid), grids.world_level(at));
    let standing = all
        .iter()
        .filter(|f| grids.sector_of(f.at.grid) == sector && grids.world_level(f.at) == level)
        .filter_map(|f| {
            Some(Mark {
                who: f.who,
                id: f.id,
                side: f.side,
                at: grids.middle_of(f.at)?,
                tile: Some(f.at),
            })
        });
    let adrift = everyone_adrift(world);
    let adrift = adrift
        .iter()
        .filter(|f| f.body.sector == sector && Some(f.body.z) == level)
        .map(|f| Mark {
            who: f.who,
            id: f.id,
            side: f.side,
            at: (f.body.x, f.body.y),
            tile: None,
        });
    standing.chain(adrift).collect()
}

/// The stats the turret at `at` has of its own.
fn own_of(grids: &Grids, at: Position) -> Option<&StatOverrides> {
    level_of(grids, at)?.tile_override(at.x, at.y)
}

/// How far the turret at `at` looks for enemies.
pub(crate) fn range_of(defs: &Defs, grids: &Grids, at: Position) -> i64 {
    let reach = StatOverrides::mult(own_of(grids, at), Stat::Range);
    i64::from(defs.turret().range_tiles) * TILE * i64::from(reach) / i64::from(PLAIN)
}

/// The first of its [`targets`] the turret at `at` can hit; `None` with
/// nobody to shoot. It saves its fire rather than shoot someone who is down
/// while an enemy who is up is about.
fn aim(world: &World, grids: &Grids, at: Position) -> Option<Mark> {
    let side = grids.get(at.grid)?.owner;
    let all = everyone(world);
    let marks = marks(world, grids, &all, at);
    let targets = targets(world, grids, &marks, at, side);
    let (down, up): (Vec<Mark>, Vec<Mark>) =
        targets.into_iter().partition(|m| is_downed(world, m.who));
    let first = |foes: &[Mark]| {
        let mut foes = foes.iter();
        foes.find(|foe| can_hit(world, grids, &all, at, side, foe))
            .copied()
    };
    first(&up).or_else(|| {
        let waits = down.is_empty() || !up.is_empty() || threatened(world, grids, &marks, at, side);
        (!waits).then(|| first(&down)).flatten()
    })
}

/// Whether an enemy of `side` who is up is in sight of the turret at `at`,
/// however far off.
fn threatened(world: &World, grids: &Grids, marks: &[Mark], at: Position, side: GridOwner) -> bool {
    let defs = world.resource::<Defs>();
    marks
        .iter()
        .filter(|m| side.is_hostile_to(m.side) && !is_downed(world, m.who))
        .any(|m| in_sight_of(defs, grids, at, m.at, m.tile))
}

/// Whether the turret at `at` has a shot, dead on, at `foe`: it sees them,
/// puts none of its own at risk and an enemy is the first thing the shot
/// meets.
fn can_hit(
    world: &World,
    grids: &Grids,
    all: &[Fighter],
    at: Position,
    side: GridOwner,
    foe: &Mark,
) -> bool {
    let defs = world.resource::<Defs>();
    if !in_sight_of(defs, grids, at, foe.at, foe.tile) {
        return false;
    }
    let Some(way) = offset_to(grids, at, foe.at) else {
        return false;
    };
    let line = Line {
        shooter: NOBODY,
        side,
        from: at,
        to: foe.tile.unwrap_or(at),
        spread: StatOverrides::scaled(own_of(grids, at), Stat::SpreadMult, defs.turret().spread),
    };
    if risk_towards(world, grids, all, &line, way) != Risk::Clear {
        return false;
    }
    let struck = shot_at(defs, grids, at, foe, 0).and_then(|s| first_struck(world, grids, &s));
    struck.is_some_and(|who| crate::game::allegiance::allegiance_of(world, who).is_hostile_to(side))
}

/// The enemies of `side` among `marks` within range and arc of the turret at
/// `at`: those who are up before those who are down (critical or knocked
/// down), then nearest, then the lowest `PersistId`.
fn targets(
    world: &World,
    grids: &Grids,
    marks: &[Mark],
    at: Position,
    side: GridOwner,
) -> Vec<Mark> {
    let def = world.resource::<Defs>().turret();
    let range = range_of(world.resource(), grids, at);
    let map = grids.get(at.grid).and_then(|g| g.level(at.z));
    let Some(facing) = map.map(|l| l.tile_map.heading(at.x, at.y)) else {
        return Vec::new();
    };
    let mut found: Vec<(bool, i64, Mark)> = marks
        .iter()
        .filter(|m| side.is_hostile_to(m.side))
        .filter_map(|m| {
            let off = offset_to(grids, at, m.at)?;
            let away = off
                .0
                .saturating_mul(off.0)
                .saturating_add(off.1.saturating_mul(off.1));
            let reached = away <= range * range && in_arc(facing, def.arc, off);
            reached.then(|| (is_downed(world, m.who), away, *m))
        })
        .collect();
    found.sort_unstable_by_key(|&(down, away, m)| (down, away, m.id));
    found.into_iter().map(|(_, _, m)| m).collect()
}

/// Whether `(x, y)` is within `arc` degrees about `facing`, half to a side.
fn in_arc(facing: Heading, arc: u16, (x, y): Point) -> bool {
    if arc >= 360 {
        return true;
    }
    let half = (u32::from(arc) * 65536 / 720) as u16;
    let ahead = x * i64::from(facing.dx()) + y * i64::from(facing.dy());
    let long = (x * x + y * y).isqrt();
    i128::from(ahead) * i128::from(ONE_Q30) >= i128::from(long) * i128::from(cos_q30(half))
}

/// A shot from the turret at `at` towards the middle of `foe`, turned off it
/// by `turn`.
fn shot_at(defs: &Defs, grids: &Grids, at: Position, foe: &Mark, turn: u16) -> Option<Projectile> {
    let off = offset_to(grids, at, foe.at)?;
    let mut shot = leaving(defs, grids, (Weapon::LaserTurret, NOBODY), at, off, turn)?;
    let its = own_of(grids, at);
    shot.damage = StatOverrides::mult(its, Stat::Damage);
    shot.range = StatOverrides::mult(its, Stat::Range);
    shot.aimed = foe.tile;
    // On a tile, it is meant for whoever is there.
    shot.meant = foe.tile.is_none().then_some(foe.id);
    Some(shot)
}

/// The turret at `at` shoots at `foe`, off by its spread, and starts to cool
/// down.
fn shoot(world: &mut World, grids: &mut Grids, at: Position, foe: &Mark) {
    let def = world.resource::<Defs>().turret();
    let (wait, spread) = (def.fire_cooldown_ticks, def.spread);
    let spread = StatOverrides::scaled(own_of(grids, at), Stat::SpreadMult, spread);
    let turn = stray(world, spread);
    if let Some(shot) = shot_at(world.resource::<Defs>(), grids, at, foe, turn) {
        let_fly(world, grids, shot);
    }
    if let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) {
        level.turrets.insert((at.x, at.y), wait);
    }
}

#[cfg(test)]
mod tests;
