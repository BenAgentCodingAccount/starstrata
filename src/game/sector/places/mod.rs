//! What is at a site, made from its seed when a ship first arrives: the
//! asteroids of a field, a derelict with what is left in it, an outpost with
//! its raiders and their stores, a beacon with whoever waits there. Never from [`SimRng`] of the world, so
//! when someone arrives changes nothing about what they find.
//!
//! [`SimRng`]: crate::game::rng::SimRng

use bevy_ecs::world::World;

use super::belt::asteroid_belt;
use super::hulks::{Hulk, BEACON, OUTPOSTS, WRECKS};
use super::sites::{SectorMap, SectorSite, SiteKind};
use super::SectorId;
use crate::game::ai::raiders::{shoddy, spawn_raider, RAIDER_FACTION};
use crate::game::crafting::gear::rated;
use crate::game::defs::{AsteroidsDef, Defs, LootDef, OutpostDef};
use crate::game::equipment::Contents;
use crate::game::grid::{GridId, GridOwner, GridTransform, Grids};
use crate::game::read;
use crate::game::rng::SimRng;
use crate::game::storage::put_in;
use crate::game::trig::rotate;
use crate::game::world::{Item, Position, TileKind};

/// How far from where ships arrive a hull lies, in tiles: clear of the ship
/// and near enough to fly to.
const OFF: (u32, u32) = (30, 40);

/// Make the place at `to`, unless it is there already.
pub(crate) fn make(world: &mut World, grids: &mut Grids, to: SectorId) {
    let mut map = world.resource_mut::<SectorMap>();
    let Some(site) = map.get_mut(to).filter(|s| !s.visited) else {
        return;
    };
    site.visited = true;
    let site = site.clone();
    let mut rng = SimRng::new(site.seed);
    match site.kind {
        SiteKind::Home | SiteKind::Orbit => {}
        SiteKind::AsteroidField => {
            let def = &world.resource::<Defs>().sectors.asteroids;
            asteroids(def, grids, &site);
        }
        SiteKind::Derelict => derelict(world, grids, &site, &mut rng),
        SiteKind::DistressBeacon => {
            let id = put(world, grids, &BEACON, &site, &mut rng);
            let (least, most) = world.resource::<Defs>().sectors.survivors.count;
            let count = rng.range(least.into(), most.into()) as usize;
            for at in BEACON.posts_on(id).take(count) {
                crate::game::survivors::leave(world, at, &mut rng);
            }
        }
        SiteKind::HostileOutpost => outpost(world, grids, &site, &mut rng),
    }
}

/// The first thing the seed of a wreck or an outpost decides: which it is.
fn one_of<'a>(hulks: &'a [Hulk], rng: &mut SimRng) -> &'a Hulk {
    &hulks[rng.range(0, hulks.len() as u32 - 1) as usize]
}

/// What a tile of rock and one of a hull weigh, in tons.
const ROCK: u32 = 40;
const HULL: u32 = 8;

/// How heavy what `seed` makes at a site of `kind` is, in tons.
pub(super) fn tons(def: &AsteroidsDef, kind: SiteKind, seed: u64, richness: u16) -> u32 {
    let of = |hulk: &Hulk| {
        let built = hulk.plan.tiles().filter(|t| t.2 != ' ').count();
        built as u32 * HULL
    };
    let mut rng = SimRng::new(seed);
    match kind {
        SiteKind::Home | SiteKind::Orbit => 0,
        SiteKind::AsteroidField => {
            let rocks = asteroid_belt(def, seed, richness);
            let solid = |map: &crate::game::world::TileMap| {
                let tiles = map.cells().0.iter();
                tiles.filter(|&&k| k != TileKind::Space).count()
            };
            rocks.iter().map(|(map, _)| solid(map) as u32).sum::<u32>() * ROCK
        }
        SiteKind::Derelict => of(one_of(&WRECKS, &mut rng)),
        SiteKind::DistressBeacon => of(&BEACON),
        SiteKind::HostileOutpost => of(one_of(&OUTPOSTS, &mut rng)),
    }
}

/// The asteroids of a field: rocks with ore in them, nobody's, fixed in
/// place.
fn asteroids(def: &AsteroidsDef, grids: &mut Grids, site: &SectorSite) {
    let rocks = asteroid_belt(def, site.seed, site.richness);
    for (n, (map, transform)) in (1..).zip(rocks) {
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
    let hulk = one_of(&WRECKS, rng);
    let id = put(world, grids, hulk, site, rng);
    let def = world.resource::<Defs>().sectors.derelict.clone();
    let more = if site.is_silent() { def.untouched } else { 0 };
    let stacks = (def.stacks.0 + more, def.stacks.1 + more);
    fill(world, id, (stacks, &def.loot), rng);
    let units = units_on(world, id);
    for (&(item, count), &at) in hulk.cargo.iter().zip(units.iter().cycle()) {
        put_in(world, at, item, count);
    }
    if rng.range(1, 100) <= u32::from(def.raider_percent) {
        for at in hulk.posts_on(id) {
            spawn_raider(world, at, RAIDER_FACTION);
        }
    }
}

/// One of the outposts: its raiders at their posts, and what they took from
/// others in its stores.
fn outpost(world: &mut World, grids: &mut Grids, site: &SectorSite, rng: &mut SimRng) {
    let hulk = one_of(&OUTPOSTS, rng);
    let id = put(world, grids, hulk, site, rng);
    if let Some(grid) = grids.get_mut(id) {
        grid.owner = RAIDER_FACTION;
    }
    let threats = world.resource::<Defs>().threats.clone();
    let def = threats.outpost;
    fill(world, id, (def.stacks, &def.loot), rng);
    grade(world, id, &def, rng);
    let guards = rng.range(def.guards.0.into(), def.guards.1.into()) as usize;
    for at in hulk.posts_on(id).take(guards) {
        let guard = spawn_raider(world, at, RAIDER_FACTION);
        shoddy(world, guard, threats.raid.gear, rng);
    }
}

/// The guns and armour in the stores of grid `id` are as good as `def` has
/// them: middling, with a good find among them now and then.
fn grade(world: &mut World, id: GridId, def: &OutpostDef, rng: &mut SimRng) {
    for at in units_on(world, id) {
        let inside = crate::game::storage::unit_at(world, at)
            .and_then(|unit| world.get::<Contents>(unit))
            .map_or(Vec::new(), |c| c.0.clone());
        for stack in inside {
            let kind = world.get::<Item>(stack).map_or(0, |i| i.item_type_id);
            if world.resource::<Defs>().crafting.gear(kind).is_none() {
                continue;
            }
            let fine = rng.range(1, 100) <= def.fine_percent.into();
            let (least, most) = if fine { def.fine_gear } else { def.gear };
            let good = rng.range(least.into(), most.into()) as u16;
            let variant = rated(world, kind, good);
            if let Some(mut item) = world.get_mut::<Item>(stack) {
                item.variant = variant;
            }
        }
    }
}

/// Put some stacks (least, most) of the loot there may be into the storage
/// units of grid `id`.
fn fill(world: &mut World, id: GridId, (stacks, of): ((u16, u16), &[LootDef]), rng: &mut SimRng) {
    let units = units_on(world, id);
    for _ in 0..rng.range(stacks.0.into(), stacks.1.into()) {
        let at = units[rng.range(0, units.len() as u32 - 1) as usize];
        let (item, count) = loot(of, rng);
        put_in(world, at, item, count);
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

/// One stack of the loot there may be: an item kind and how many.
pub(crate) fn loot(of: &[LootDef], rng: &mut SimRng) -> (u16, u16) {
    let all: u32 = of.iter().map(|l| u32::from(l.weight)).sum();
    let mut left = rng.range(1, all);
    let falls_on = |l: &&LootDef| {
        let here = left <= u32::from(l.weight);
        left = left.saturating_sub(l.weight.into());
        here
    };
    let found = of.iter().find(falls_on).unwrap_or(&of[0]);
    let (least, most) = found.count;
    (found.item, rng.range(least.into(), most.into()) as u16)
}

#[cfg(test)]
mod tests;
