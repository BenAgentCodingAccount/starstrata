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
//! They mine the tiles the player has marked and, with auto-mining on,
//! whatever else is in reach, veins before plain rock ([`target`],
//! `orders.rs`).
//!
//! While it is on and has power, such a tile and room for the ore, it
//! drills; each `mine_ticks` of work takes one tile away and leaves what it
//! held ([`holds`]) in the storage unit in the bay, an ore bin mostly, or on
//! the floor. Someone at the helm of its ship speeds it up. Without any of
//! those it waits, keeping the work it has done
//! ([`crate::game::level::Level::mining`], saved). Its numbers are its
//! tile's `mining` in `tiles.ron` ([`MiningDef`]), those of rock and veins
//! `asteroids` in `sectors.ron`.

use std::collections::BTreeMap;

use bevy_ecs::world::World;

use crate::game::crafting::grade::graded;
use crate::game::crafting::Ware;
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::heading::Heading;
use crate::game::rng::SimRng;
use crate::game::schedule::with_grids;
use crate::game::storage::stow;
use crate::game::world::{Piloting, Position, TileKind, TileMap};

mod haul;
mod orders;
mod reach;
mod status;
mod vein;

pub use haul::{Lot, RecentLots, Trip, LOT_SHOWS};
pub use reach::target;
pub use status::{modules, status, Status};
pub use vein::{holds, pieces_in, vein_grade, vein_grades, Holds};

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

/// [`mount`] for one way of facing: the hull tile is flat on both sides.
fn mount_facing(defs: &Defs, map: &TileMap, at: (u16, u16), facing: Heading) -> Option<Mount> {
    let front = facing
        .step(at.0, at.1)
        .and_then(|(x, y)| map.tile(x, y))
        .unwrap_or(TileKind::Space);
    let hull = facing.opposite().step(at.0, at.1)?;
    let bay = facing.opposite().step(hull.0, hull.1)?;
    let on_hull = defs.mining().mounts_on.contains(&map.tile(hull.0, hull.1)?);
    let open = map.in_bounds(bay.0, bay.1) && !map.is_blocked(bay.0, bay.1);
    let flat = map.is_flush(hull, facing) && map.is_flush(hull, facing.opposite());
    (front == TileKind::Space && on_hull && flat && open).then_some(Mount { facing, hull, bay })
}

/// The hull tile the module at `at` is fixed to, whatever is there now.
pub fn hull_behind(map: &TileMap, at: (u16, u16)) -> Option<(u16, u16)> {
    map.heading(at.0, at.1).opposite().step(at.0, at.1)
}

/// Mining system: a tick of every module that has power, by grid, level and
/// tile, once the orders from the helms are carried out.
/// Runs right after `power_system`, on this tick's power.
pub fn mining_system(world: &mut World) {
    haul::forget_old(world);
    let orders = orders::take(world);
    with_grids(world, |world, grids| {
        for order in orders {
            orders::obey(world, grids, order);
        }
        for (at, work) in ready(world, grids) {
            drill(world, grids, at, work);
        }
    });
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
    let mine_ticks = defs.mining().mine_ticks;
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
    let Some((ore, held)) = take_rock(world, grids, rock) else {
        return;
    };
    let grade = vein_grade(world, grids, rock.grid, ore, held.is_rich());
    let variant = graded(world, ore, grade);
    stow(world, bay, Ware { item: ore, variant }, held.count);
    if let Some(ship) = grids.get_mut(at.grid) {
        ship.mined.add(ore, held.count);
    }
    haul::note(world, at, ore, held.count);
}

/// Where the module at `at` puts its ore; `None` while it isn't on a hull
/// with open floor behind.
pub fn bay_of(grids: &Grids, defs: &Defs, at: Position) -> Option<Position> {
    let map = &grids.get(at.grid)?.level(at.z)?.tile_map;
    let found = mount_facing(defs, map, (at.x, at.y), map.heading(at.x, at.y))?;
    Some(at.with_xy(found.bay.0, found.bay.1))
}

/// Take the rock at `rock` away, leaving what is under it: which ore it
/// held (rolled, for one that holds some of several) and what it was.
fn take_rock(world: &mut World, grids: &mut Grids, rock: Position) -> Option<(u16, Holds)> {
    let map = &mut grids.get_mut(rock.grid)?.level_mut(rock.z)?.tile_map;
    let held = holds(world.resource(), map, rock.x, rock.y)?;
    let bare = crate::game::construction::underlay_tile(map.underlay());
    map.set_tile(rock.x, rock.y, bare).ok()?;
    crate::game::systems::settle_changed_tile(world, map, rock);
    let total: u32 = held.ores.iter().map(|&(_, share)| share).sum();
    let mut roll = world.resource_mut::<SimRng>().range(1, total.max(1));
    let ore = held.ores.iter().find_map(|&(ore, share)| {
        let hit = roll <= share;
        roll = roll.saturating_sub(share);
        hit.then_some(ore)
    })?;
    Some((ore, held))
}

#[cfg(test)]
mod tests;
