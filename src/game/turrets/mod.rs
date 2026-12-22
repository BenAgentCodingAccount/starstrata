//! Laser turrets: a wired tile that shoots the enemies of whoever owns its
//! grid, by itself.
//!
//! A turret ([`TileKind::LaserTurret`]) is built on a floor, or on a Space
//! tile against the outer side of a hull wall ([`mount`]), where its power
//! comes through that wall ([`crate::game::power::grid_networks`]).
//!
//! Each tick it has power ([`turret_system`]) it cools down, and once cool
//! it shoots the nearest living enemy in range, in its arc and in sight,
//! on any grid of its sector at its world level. Those who are down come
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

use crate::game::ai::foes::{everyone, Fighter};
use crate::game::ai::line_of_fire::{offset, risk, Line, Risk};
use crate::game::defs::Defs;
use crate::game::grid::{GridOwner, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::guns::fire::{leaving, let_fly, stray};
use crate::game::guns::flight::first_struck;
use crate::game::guns::path::Point;
use crate::game::guns::{Projectile, Weapon};
use crate::game::heading::Heading;
use crate::game::medical::is_downed;
use crate::game::schedule::with_grids;
use crate::game::sight::in_sight_across;
use crate::game::trig::{cos_q30, ONE_Q30};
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
/// `facing`.
pub fn hangs(defs: &Defs, map: &TileMap, (x, y): (u16, u16), facing: Heading) -> bool {
    let hull = facing.opposite().step(x, y);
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
            let Some(shot) = aim(world, grids, at) else {
                continue;
            };
            shoot(world, grids, at, shot);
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

/// The way from the turret at `at` to whom it would shoot now, were it cool,
/// in its grid's tile space; `None` with nobody to shoot.
pub(crate) fn aims_at(world: &World, grids: &Grids, at: Position) -> Option<Point> {
    offset(grids, at, aim(world, grids, at)?.aimed?)
}

/// The shot, dead on, that the turret at `at` has at the first of its
/// [`targets`] it can hit; `None` with nobody to shoot. It saves its fire
/// rather than shoot someone who is down while an enemy who is up is about.
fn aim(world: &World, grids: &Grids, at: Position) -> Option<Projectile> {
    let side = grids.get(at.grid)?.owner;
    let all = everyone(world);
    let targets = targets(world, grids, at, side);
    let (down, up): (Vec<Fighter>, Vec<Fighter>) =
        targets.into_iter().partition(|f| is_downed(world, f.who));
    let first = |foes: &[Fighter]| {
        foes.iter()
            .find_map(|foe| clear_shot(world, grids, &all, at, side, foe.at))
    };
    first(&up).or_else(|| {
        let waits = down.is_empty() || !up.is_empty() || threatened(world, grids, &all, at, side);
        (!waits).then(|| first(&down)).flatten()
    })
}

/// Whether an enemy of `side` who is up is in sight of the turret at `at`,
/// however far off.
fn threatened(
    world: &World,
    grids: &Grids,
    all: &[Fighter],
    at: Position,
    side: GridOwner,
) -> bool {
    let defs = world.resource::<Defs>();
    all.iter()
        .filter(|f| side.is_hostile_to(f.side) && !is_downed(world, f.who))
        .filter(|f| on_its_level(grids, at, f.at))
        .any(|f| in_sight_across(defs, grids, at, f.at))
}

/// Whether `there` is in the sector and on the world level of the turret at
/// `at`.
fn on_its_level(grids: &Grids, at: Position, there: Position) -> bool {
    grids.sector_of(there.grid) == grids.sector_of(at.grid)
        && grids.world_level(there) == grids.world_level(at)
}

/// The shot, dead on, from the turret at `at` at an enemy of `side` on the
/// tile `to`, if it sees them, puts none of its own at risk and an enemy is
/// the first thing it meets.
fn clear_shot(
    world: &World,
    grids: &Grids,
    all: &[Fighter],
    at: Position,
    side: GridOwner,
    to: Position,
) -> Option<Projectile> {
    let defs = world.resource::<Defs>();
    if !in_sight_across(defs, grids, at, to) {
        return None;
    }
    let line = Line {
        shooter: NOBODY,
        side,
        from: at,
        to,
        spread: defs.turret().spread,
    };
    if risk(world, grids, all, &line) != Risk::Clear {
        return None;
    }
    let shot = shot_at(defs, grids, at, to, 0)?;
    let struck: Entity = first_struck(world, grids, &shot)?;
    let hostile = crate::game::allegiance::allegiance_of(world, struck).is_hostile_to(side);
    hostile.then_some(shot)
}

/// The living enemies of `side` within range and arc of the turret at `at`,
/// on its world level: those who are up before those who are down (critical
/// or knocked down), then nearest, then the lowest
/// `PersistId`.
fn targets(world: &World, grids: &Grids, at: Position, side: GridOwner) -> Vec<Fighter> {
    let def = world.resource::<Defs>().turret();
    let range = i64::from(def.range_tiles) * TILE;
    let mut found: Vec<(bool, i64, Fighter)> = everyone(world)
        .into_iter()
        .filter(|f| side.is_hostile_to(f.side))
        .filter(|f| on_its_level(grids, at, f.at))
        .filter_map(|f| {
            let off = offset(grids, at, f.at)?;
            let away = off
                .0
                .saturating_mul(off.0)
                .saturating_add(off.1.saturating_mul(off.1));
            let facing = grids
                .get(at.grid)?
                .level(at.z)?
                .tile_map
                .heading(at.x, at.y);
            let reached = away <= range * range && in_arc(facing, def.arc, off);
            reached.then(|| (is_downed(world, f.who), away, f))
        })
        .collect();
    found.sort_unstable_by_key(|&(down, away, f)| (down, away, f.id));
    found.into_iter().map(|(_, _, f)| f).collect()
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

/// A shot from the turret at `at` towards the middle of tile `to`, turned
/// off it by `turn`.
fn shot_at(
    defs: &Defs,
    grids: &Grids,
    at: Position,
    to: Position,
    turn: u16,
) -> Option<Projectile> {
    let off = offset(grids, at, to)?;
    let mut shot = leaving(defs, grids, (Weapon::LaserTurret, NOBODY), at, off, turn)?;
    shot.aimed = Some(to);
    Some(shot)
}

/// The turret at `at` shoots as `aimed`, off it by its spread, and starts to
/// cool down.
fn shoot(world: &mut World, grids: &mut Grids, at: Position, aimed: Projectile) {
    let def = world.resource::<Defs>().turret();
    let (wait, spread) = (def.fire_cooldown_ticks, def.spread);
    let turn = stray(world, spread);
    let shot = aimed
        .aimed
        .and_then(|to| shot_at(world.resource::<Defs>(), grids, at, to, turn));
    if let Some(shot) = shot {
        let_fly(world, grids, shot);
    }
    if let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) {
        level.turrets.insert((at.x, at.y), wait);
    }
}

#[cfg(test)]
mod tests;
