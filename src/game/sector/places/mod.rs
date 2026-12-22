//! What is at a site, made from its seed when a ship first arrives: the
//! asteroids of a field, a derelict with what is left in it, the empty
//! shells of beacons and outposts. Never from [`SimRng`] of the world, so
//! when someone arrives changes nothing about what they find.
//!
//! [`SimRng`]: crate::game::rng::SimRng

use bevy_ecs::world::World;

use super::belt::asteroid_belt;
use super::hulks::{Hulk, BEACON, OUTPOST, WRECKS};
use super::sites::{SectorMap, SectorSite, SiteKind};
use super::SectorId;
use crate::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
use crate::game::defs::{Defs, DerelictDef, LootDef};
use crate::game::grid::{GridId, GridOwner, GridTransform, Grids};
use crate::game::read;
use crate::game::rng::SimRng;
use crate::game::storage::put_in;
use crate::game::trig::rotate;
use crate::game::world::Position;

/// How far from where ships arrive a hull lies, in tiles: clear of the ship
/// and near enough to fly to.
const OFF: (u32, u32) = (30, 40);

/// Make the place at `to`, unless it is there already.
pub(super) fn make(world: &mut World, grids: &mut Grids, to: SectorId) {
    let mut map = world.resource_mut::<SectorMap>();
    let Some(site) = map.get_mut(to).filter(|s| !s.visited) else {
        return;
    };
    site.visited = true;
    let site = site.clone();
    let mut rng = SimRng::new(site.seed);
    match site.kind {
        SiteKind::Home => {}
        SiteKind::AsteroidField => asteroids(grids, &site),
        SiteKind::Derelict => derelict(world, grids, &site, &mut rng),
        SiteKind::DistressBeacon => {
            put(world, grids, &BEACON, &site, &mut rng);
        }
        SiteKind::HostileOutpost => {
            put(world, grids, &OUTPOST, &site, &mut rng);
        }
    }
}

/// The asteroids of a field: rocks with ore in them, nobody's, fixed in
/// place.
fn asteroids(grids: &mut Grids, site: &SectorSite) {
    for (n, (map, transform)) in (1..).zip(asteroid_belt(site.seed, site.richness)) {
        let id = grids.spawn_grid(map, transform, true);
        if let Some(rock) = grids.get_mut(id) {
            rock.sector = site.id;
            rock.owner = GridOwner::Neutral;
            rock.name = format!("Asteroid {n}");
        }
    }
}

/// `hulk` at `site`, off to some side of where ships arrive.
fn put(
    world: &mut World,
    grids: &mut Grids,
    hulk: &Hulk,
    site: &SectorSite,
    rng: &mut SimRng,
) -> GridId {
    let off = i64::from(rng.range(OFF.0, OFF.1));
    let (x, y) = rotate(off, 0, rng.range(0, 65535) as u16);
    let rows = hulk.plan.rows;
    let (w, h) = (rows[0].len() as i64, rows.len() as i64);
    let at = GridTransform::at_tile(x - w / 2, y - h / 2, 0);
    let still = site.kind != SiteKind::Derelict;
    hulk.place(world, grids, (site.id, at), &site.name, still)
}

/// One of the wrecks, with salvage in its storage and now and then a raider.
fn derelict(world: &mut World, grids: &mut Grids, site: &SectorSite, rng: &mut SimRng) {
    let hulk = &WRECKS[rng.range(0, WRECKS.len() as u32 - 1) as usize];
    let id = put(world, grids, hulk, site, rng);
    let def = world.resource::<Defs>().sectors.derelict.clone();
    let units = units_on(world, id);
    for _ in 0..rng.range(def.stacks.0.into(), def.stacks.1.into()) {
        let at = units[rng.range(0, units.len() as u32 - 1) as usize];
        let (item, count) = loot(&def, rng);
        put_in(world, at, item, count);
    }
    if rng.range(1, 100) <= u32::from(def.raider_percent) {
        spawn_raider(world, hulk.raider_at(id), RAIDER_FACTION);
    }
}

/// The storage units on grid `id`, by place.
fn units_on(world: &World, id: GridId) -> Vec<Position> {
    let mut units: Vec<Position> = read::with::<crate::game::equipment::StorageUnit>(world)
        .filter_map(|(e, _)| e.get::<Position>().copied())
        .filter(|at| at.grid == id)
        .collect();
    units.sort_unstable_by_key(|p| (p.y, p.x));
    units
}

/// One stack of what derelicts hold: an item kind and how many.
fn loot(def: &DerelictDef, rng: &mut SimRng) -> (u16, u16) {
    let all: u32 = def.loot.iter().map(|l| u32::from(l.weight)).sum();
    let mut left = rng.range(1, all);
    let falls_on = |l: &&LootDef| {
        let here = left <= u32::from(l.weight);
        left = left.saturating_sub(l.weight.into());
        here
    };
    let found = def.loot.iter().find(falls_on).unwrap_or(&def.loot[0]);
    let (least, most) = found.count;
    (found.item, rng.range(least.into(), most.into()) as u16)
}

#[cfg(test)]
mod tests;
