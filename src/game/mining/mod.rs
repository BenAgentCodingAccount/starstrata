//! Mining: modules mounted on the outside of a hull drill the asteroid rock
//! in front of them and pass the ore in through the hull.
//!
//! A module ([`TileKind::MiningModule`]) stands on a Space tile against the
//! outer side of a hull wall, facing away from it, with open floor behind
//! the wall ([`mount`]): that is where its ore comes out ([`Mount::bay`]).
//! It takes power from the cables in and behind the wall
//! ([`crate::game::power::grid_networks`]).
//!
//! The modules of a ship are switched on and off together, from its helm
//! ([`PlayerCommand::SetMining`], [`crate::game::grid::Grid::mining_on`]):
//! off to begin with, and as left when nobody is there. Off, they draw no
//! power.
//!
//! While it is on and has power, a rock tile in reach ([`target`]) and room for the
//! ore, it drills; each `mine_ticks` of work takes one rock tile away and
//! leaves `yield_per_cycle` of one ore in the bay. Someone at the helm of
//! its ship speeds it up. Without any of those it waits, keeping the work
//! it has done ([`crate::game::level::Level::mining`], saved). Its numbers
//! are its tile's `mining` in `tiles.ron` ([`MiningDef`]); what a rock
//! holds is that tile's `ores`.

use std::collections::BTreeMap;

use bevy_ecs::world::World;

use crate::game::crafting::grade::graded;
use crate::game::defs::{Defs, MiningDef};
use crate::game::equipment::stock::pile_up_made;
use crate::game::grid::{GridId, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::heading::Heading;
use crate::game::orders::take_commands;
use crate::game::rng::SimRng;
use crate::game::schedule::with_grids;
use crate::game::systems::{notify, TAKE_THE_HELM};
use crate::game::world::{Piloting, PlayerCommand, Position, TileKind, TileMap};

mod status;
mod vein;

pub use status::{modules, status, Status};
pub use vein::{vein_grade, vein_grades};

/// The work each module has done on its present rock, by `(x, y)`: percent
/// of a plain tick, summed. A module without an entry has done none.
pub type Drilled = BTreeMap<(u16, u16), u32>;

/// The work a module does each tick with nobody at the helm: 100%.
const PLAIN_WORK: u32 = 100;

/// How a module at some tile hangs on its hull.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mount {
    /// The way it faces: straight away from the hull.
    pub facing: Heading,
    /// The hull tile it is fixed to.
    pub hull: (u16, u16),
    /// The floor behind that hull tile, where its ore comes out.
    pub bay: (u16, u16),
}

/// How a module at `(x, y)` of `map` would hang there: on the first side
/// (south, north, east, west facing) with Space, or the map's edge, in
/// front, a tile it `mounts_on` behind and open floor behind that. `None`
/// where it can't.
pub fn mount(defs: &Defs, map: &TileMap, x: u16, y: u16) -> Option<Mount> {
    Heading::ALL
        .into_iter()
        .find_map(|facing| mount_facing(defs, map, (x, y), facing))
}

/// Whether a module at `at` can hang there facing `facing`.
pub fn hangs(defs: &Defs, map: &TileMap, at: (u16, u16), facing: Heading) -> bool {
    mount_facing(defs, map, at, facing).is_some()
}

/// [`mount`] for one way of facing.
fn mount_facing(defs: &Defs, map: &TileMap, at: (u16, u16), facing: Heading) -> Option<Mount> {
    let front = facing
        .step(at.0, at.1)
        .and_then(|(x, y)| map.tile(x, y))
        .unwrap_or(TileKind::Space);
    let hull = facing.opposite().step(at.0, at.1)?;
    let bay = facing.opposite().step(hull.0, hull.1)?;
    let on_hull = defs.mining().mounts_on.contains(&map.tile(hull.0, hull.1)?);
    let open = map.in_bounds(bay.0, bay.1) && !map.is_blocked(bay.0, bay.1);
    (front == TileKind::Space && on_hull && open).then_some(Mount { facing, hull, bay })
}

/// The hull tile the module at `at` is fixed to, whatever is there now.
pub fn hull_behind(map: &TileMap, at: (u16, u16)) -> Option<(u16, u16)> {
    map.heading(at.0, at.1).opposite().step(at.0, at.1)
}

/// The rock tile a module at `at` works on: the nearest one with ore within
/// `range_tiles`, middle to middle, in the quarter in front of it, on any
/// grid of its sector at its world level. Ties go to the lowest grid, then `(y, x)`.
pub fn target(grids: &Grids, defs: &Defs, at: Position) -> Option<Position> {
    let grid = grids.get(at.grid)?;
    let facing = grid.level(at.z)?.tile_map.heading(at.x, at.y);
    let range = i64::from(defs.mining().range_tiles);
    let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
    let (mx, my) = (middle(at.x), middle(at.y));
    let from = grid.transform.to_parent(mx, my);
    let ahead = grid.transform.to_parent(
        mx + i64::from(facing.dx()) * TILE,
        my + i64::from(facing.dy()) * TILE,
    );
    let world_level = i32::from(grid.transform.level) + i32::from(at.z);
    let mut best: Option<(i64, Position)> = None;
    for other in grids.in_sector(grid.sector) {
        let z = i16::try_from(world_level - i32::from(other.transform.level)).ok();
        let Some((z, level)) = z.and_then(|z| Some((z, other.level(z)?))) else {
            continue;
        };
        let map = &level.tile_map;
        // The module's middle and the way it faces, in the other's tiles.
        let (cx, cy) = other.transform.from_parent(from.0, from.1);
        let (ax, ay) = other.transform.from_parent(ahead.0, ahead.1);
        let (fx, fy) = (ax - cx, ay - cy);
        let span = |c: i64, size: u16| {
            let tile = c.div_euclid(TILE);
            let end = (tile + range + 1).clamp(0, i64::from(size));
            (tile - range).clamp(0, i64::from(size)) as u16..end as u16
        };
        for y in span(cy, map.height()) {
            for x in span(cx, map.width()) {
                if !map.tile(x, y).is_some_and(|k| defs.is_ore_rock(k)) {
                    continue;
                }
                let (dx, dy) = (middle(x) - cx, middle(y) - cy);
                let (forward, side) = (dx * fx + dy * fy, dx * fy - dy * fx);
                let away = dx * dx + dy * dy;
                let reached =
                    forward > 0 && side.abs() <= forward && away <= (range * TILE) * (range * TILE);
                if reached && best.is_none_or(|(b, _)| away < b) {
                    best = Some((away, Position::new(other.id, x, y, z)));
                }
            }
        }
    }
    best.map(|(_, rock)| rock)
}

/// Mining system: a tick of every module that has power, by grid, level and
/// tile, once it has switched them as `PlayerCommand::SetMining` says.
/// Runs right after `power_system`, on this tick's power.
pub fn mining_system(world: &mut World) {
    let orders = take_commands(world, |c| matches!(c, PlayerCommand::SetMining { .. }));
    with_grids(world, |world, grids| {
        for order in orders {
            let PlayerCommand::SetMining { on } = order.command else {
                continue;
            };
            let ship = world.get::<Piloting>(order.actor).map(|p| p.grid);
            notify(world, order.actor, switch(grids, ship, on));
        }
        for (at, work) in ready(world, grids) {
            drill(world, grids, at, work);
        }
    });
}

/// Switch the modules of `ship` on or off; says how it went.
fn switch(grids: &mut Grids, ship: Option<GridId>, on: bool) -> &'static str {
    let Some(grid) = ship.and_then(|id| grids.get_mut(id)) else {
        return TAKE_THE_HELM;
    };
    grid.mining_on = on;
    if on {
        "Mining on"
    } else {
        "Mining off"
    }
}

/// The powered modules that are switched on, with the work each does this tick. Work done by
/// modules that are gone is forgotten.
fn ready(world: &mut World, grids: &mut Grids) -> Vec<(Position, u32)> {
    let mut flown: Vec<_> = Vec::new();
    for piloting in world.query::<&Piloting>().iter(world) {
        flown.push(piloting.grid);
    }
    let helm_work = world.resource::<Defs>().mining().helm_pct;
    let mut modules = Vec::new();
    for grid in grids.iter_mut() {
        let id = grid.id;
        let work = if flown.contains(&id) {
            helm_work
        } else {
            PLAIN_WORK
        };
        for (z, level) in grid.levels.iter_mut() {
            let map = &level.tile_map;
            let is_module = |x, y| map.tile(x, y) == Some(TileKind::MiningModule);
            level.mining.retain(|&(x, y), _| is_module(x, y));
            if !grid.mining_on {
                continue;
            }
            let powered = level.power.powered.iter().copied();
            modules.extend(
                powered
                    .filter(|&(x, y)| is_module(x, y))
                    .map(|(x, y)| (Position::new(id, x, y, z), work)),
            );
        }
    }
    modules
}

/// `work` more by the module at `at`, if it has a rock to work on and a bay
/// for the ore; enough of it takes the rock away.
fn drill(world: &mut World, grids: &mut Grids, at: Position, work: u32) {
    let defs = world.resource::<Defs>();
    let MiningDef {
        mine_ticks,
        yield_per_cycle,
        ..
    } = *defs.mining();
    let Some(bay) = bay_of(grids, defs, at) else {
        return;
    };
    let Some(rock) = target(grids, defs, at) else {
        return;
    };
    let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) else {
        return;
    };
    let done = level.mining.entry((at.x, at.y)).or_insert(0);
    *done += work;
    if *done < mine_ticks * PLAIN_WORK {
        return;
    }
    level.mining.remove(&(at.x, at.y));
    let kind = grids.get(rock.grid).and_then(|g| {
        let map = &g.level(rock.z)?.tile_map;
        map.tile(rock.x, rock.y)
    });
    if let (Some(kind), Some(ore)) = (kind, take_rock(world, grids, rock)) {
        let grade = vein_grade(world, grids, rock.grid, kind, ore);
        let variant = graded(world, ore, grade);
        pile_up_made(world, bay, (ore, variant), yield_per_cycle);
    }
}

/// Where the module at `at` puts its ore; `None` while it isn't on a hull
/// with open floor behind.
pub fn bay_of(grids: &Grids, defs: &Defs, at: Position) -> Option<Position> {
    let map = &grids.get(at.grid)?.level(at.z)?.tile_map;
    let found = mount_facing(defs, map, (at.x, at.y), map.heading(at.x, at.y))?;
    Some(at.with_xy(found.bay.0, found.bay.1))
}

/// Take the rock at `rock` away, leaving what is under it, and roll which of
/// its ores it held.
fn take_rock(world: &mut World, grids: &mut Grids, rock: Position) -> Option<u16> {
    let map = &mut grids.get_mut(rock.grid)?.level_mut(rock.z)?.tile_map;
    let kind = map.tile(rock.x, rock.y)?;
    let bare = crate::game::construction::underlay_tile(map.underlay());
    map.set_tile(rock.x, rock.y, bare).ok()?;
    crate::game::systems::settle_changed_tile(world, map, rock);
    let ores = world.resource::<Defs>().tile(kind).ores.clone();
    let total: u32 = ores.iter().map(|&(_, share)| share).sum();
    let mut roll = world.resource_mut::<SimRng>().range(1, total.max(1));
    ores.into_iter().find_map(|(ore, share)| {
        let hit = roll <= share;
        roll = roll.saturating_sub(share);
        hit.then_some(ore)
    })
}

#[cfg(test)]
mod tests;
