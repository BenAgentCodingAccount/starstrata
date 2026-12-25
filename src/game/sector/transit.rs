//! Transit: a ship going from one sector to another.
//!
//! A flown ship of the player's that is clear of every other grid, wherever
//! in its sector it is, can engage its drive (`PlayerCommand::Transit`) for any site known
//! at least by its kind. It and everything docked
//! to it change sector in one tick, for fuel from their reactors. Only grids
//! move: people, items and objects are at tiles of their grid
//! (`Position`), so all aboard come along untouched, whoever is at the helm
//! included. Shots in flight stay in the sector they were fired in.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::gap::is_clear;
use super::sites::{IntelLevel, SectorMap};
use super::SectorId;
use crate::game::collision::{collides_by_kind, overlap_at, solid_levels, Collides};
use crate::game::defs::Defs;
use crate::game::grid::{
    Grid, GridId, GridTransform, GridVelocity, Grids, TRANSFORM_UNITS_PER_TILE as TILE,
};
use crate::game::orders::take_commands;
use crate::game::power::fuel::{fuel_of, ReactorFuel};
use crate::game::read;
use crate::game::schedule::with_grids;
use crate::game::shipyard::NOT_LAUNCHED;
use crate::game::systems::{notify, TAKE_THE_HELM};
use crate::game::thrust::push;
use crate::game::world::{Decoration, PersistId, Piloting, PlayerCommand, Position};

/// Tiles between the places tried when a ship's arrival is not clear.
const TRY_EVERY: i64 = 4;

/// Why a ship can't go yet with something within `drive_gap` of it.
pub const TOO_CLOSE: &str = "Too close to something: fly clear of it";

/// Transit system: runs `PlayerCommand::Transit` for the grid its actor
/// flies. Runs right after `flight_system`, so a ship arrives still.
pub fn transit_system(world: &mut World) {
    let orders = take_commands(world, |c| matches!(c, PlayerCommand::Transit { .. }));
    if orders.is_empty() {
        return;
    }
    with_grids(world, |world, grids| {
        for order in orders {
            let PlayerCommand::Transit { to } = order.command else {
                continue;
            };
            let ship = world.get::<Piloting>(order.actor).map(|p| p.grid);
            let done = ship
                .ok_or(TAKE_THE_HELM)
                .and_then(|ship| engage(world, grids, ship, to));
            if let (Some(ship), Ok(())) = (ship, done) {
                let site = world.resource::<SectorMap>().get(to);
                let name = site.map_or("another sector".to_string(), |s| s.name.clone());
                crate::game::activity::other::arrived(world, grids, order.actor, ship, &name);
            }
            notify(world, order.actor, done.err().unwrap_or("Transit complete"));
        }
    });
}

/// Why a ship can't go to a site nobody knows the kind of.
pub const NOT_SCANNED: &str = "Not scanned well enough to fly there";

/// Why a ship can't go anywhere without an engine that works.
pub const NO_ENGINE: &str = "No working engine";

/// Whether `ship` could go to sector `to` now, or why not. The system map
/// asks; [`transit_system`] asks again.
pub fn transit_check(
    world: &World,
    grids: &Grids,
    ship: GridId,
    to: SectorId,
) -> Result<(), &'static str> {
    let defs = world.resource::<Defs>();
    let grid = grids.get(ship).ok_or("No such grid")?;
    if to == grid.sector {
        return Err("Already there");
    }
    let map = world.resource::<SectorMap>();
    let site = map.get(to).ok_or("No such place")?;
    if site.intel < IntelLevel::RoughType {
        return Err(NOT_SCANNED);
    }
    if !grid.owner.is_player() {
        return Err("Not your ship");
    }
    if grid.unfinished {
        return Err(NOT_LAUNCHED);
    }
    if grids.docks.parent_link(ship).is_some() {
        return Err("Undock first");
    }
    let tree = grids.docks.tree(ship);
    if tree
        .iter()
        .any(|&g| grids.get(g).is_none_or(|g| g.anchored))
    {
        return Err("Docked to something fixed");
    }
    if !is_clear(grids, &tree, defs.sectors.drive_gap) {
        return Err(TOO_CLOSE);
    }
    if push(grids, &defs.flight, ship).thrust == 0 {
        return Err(NO_ENGINE);
    }
    let cost = map.fuel(&defs.sectors, grid.sector, to);
    if drive_fuel(world, grids, ship) < u64::from(cost.ok_or("No such place")?) {
        return Err("Not enough reactor fuel");
    }
    Ok(())
}

/// The fuel `ship`'s drive could use: what is in the reactors of it and of
/// everything that would come along; not of what it is docked to itself.
pub fn drive_fuel(world: &World, grids: &Grids, ship: GridId) -> u64 {
    drive_tank(world, grids, ship).0
}

/// [`drive_fuel`], and the most those reactors hold.
pub fn drive_tank(world: &World, grids: &Grids, ship: GridId) -> (u64, u64) {
    let tree = match grids.docks.parent_link(ship) {
        Some(_) => vec![ship],
        None => grids.docks.tree(ship),
    };
    let mut tank = (0, 0);
    for (_, reactor, left) in reactors(world, &tree) {
        let most = fuel_of(world, reactor).map_or(0, |(_, def)| def.capacity);
        tank = (tank.0 + u64::from(left), tank.1 + u64::from(most));
    }
    tank
}

/// The middle of `grid`, in its own tile space.
fn half(grid: &Grid) -> (i64, i64) {
    let map = grid.level(grid.levels.lowest()).map(|l| &l.tile_map);
    map.map_or((0, 0), |m| {
        (
            i64::from(m.width()) * TILE / 2,
            i64::from(m.height()) * TILE / 2,
        )
    })
}

/// The fuelled reactors on the grids of `tree`, by `PersistId`, with what
/// each has left.
fn reactors(world: &World, tree: &[GridId]) -> Vec<(u64, Entity, u32)> {
    let mut found: Vec<_> = read::with::<Decoration>(world)
        .filter(|(e, _)| e.get::<Position>().is_some_and(|p| tree.contains(&p.grid)))
        .filter_map(|(e, _)| {
            let (left, _) = fuel_of(world, e.id())?;
            Some((e.get::<PersistId>()?.0, e.id(), left))
        })
        .collect();
    found.sort_unstable();
    found
}

/// Take `ship` and all docked to it to sector `to`, which is made if nobody
/// has been there, and known for what it is from now on.
fn engage(
    world: &mut World,
    grids: &mut Grids,
    ship: GridId,
    to: SectorId,
) -> Result<(), &'static str> {
    transit_check(world, grids, ship, to)?;
    super::places::make(world, grids, to);
    let defs = world.resource::<Defs>();
    let arrival = arrival(defs, grids, ship, to).ok_or("No clear space to arrive in")?;
    let mut map = world.resource_mut::<SectorMap>();
    if let Some(site) = map.get_mut(to) {
        site.resolve();
    }
    let map = world.resource::<SectorMap>();
    let cost = map
        .fuel(&world.resource::<Defs>().sectors, grids.sector_of(ship), to)
        .ok_or("No such place")?;
    let tree = grids.docks.tree(ship);
    burn(world, &tree, cost);
    for &id in &tree {
        if let Some(grid) = grids.get_mut(id) {
            grid.sector = to;
            grid.velocity = GridVelocity::default();
        }
    }
    if let Some(root) = grids.get_mut(ship) {
        root.transform = arrival;
    }
    crate::game::dock::update_transforms(grids);
    // Drawn where it is now, not sliding there from its old place.
    for &id in &tree {
        if let Some(grid) = grids.get_mut(id) {
            grid.previous_transform = grid.transform;
        }
    }
    Ok(())
}

/// Take `cost` fuel from the reactors of `tree`, the lowest `PersistId`
/// first.
fn burn(world: &mut World, tree: &[GridId], cost: u32) {
    let mut owed = cost;
    for (_, reactor, left) in reactors(world, tree) {
        let taken = owed.min(left);
        owed -= taken;
        world.entity_mut(reactor).insert(ReactorFuel(left - taken));
    }
}

/// Where `ship` arrives in `to`, square and at world level 0: the sector's
/// arrival, or the nearest of the places round it (in growing squares) that
/// is clear. `None` when nowhere within its reach is.
fn arrival(defs: &Defs, grids: &Grids, ship: GridId, to: SectorId) -> Option<GridTransform> {
    let place = defs.sectors.arrival(to);
    let (hx, hy) = half(grids.get(ship)?);
    let collides = collides_by_kind(defs);
    let tree = grids.docks.tree(ship);
    let solids = solid_levels(grids, &tree, &collides);
    let clear = |pose: &GridTransform| clear_at(defs, grids, &tree, &solids, pose, to, &collides);
    let rings = i64::from(place.reach) / TRY_EVERY;
    (0..=rings).find_map(|ring| {
        let across = move |v: i64| (-v..=v).map(move |n| (n, v));
        across(ring)
            .flat_map(|(dy, r)| across(r).map(move |(dx, _)| (dx, dy)))
            .filter(|(dx, dy)| dx.abs().max(dy.abs()) == ring)
            .map(|(dx, dy)| GridTransform {
                x: (i64::from(place.arrival.0) + dx * TRY_EVERY) * TILE - hx,
                y: (i64::from(place.arrival.1) + dy * TRY_EVERY) * TILE - hy,
                ..GridTransform::IDENTITY
            })
            .find(&clear)
    })
}

/// Whether the ship's tree at `pose` in sector `to` touches nothing, nor
/// would moved by the clearance any of the eight ways.
fn clear_at(
    defs: &Defs,
    grids: &Grids,
    tree: &[GridId],
    solids: &[crate::game::collision::SolidLevel],
    pose: &GridTransform,
    to: SectorId,
    collides: &Collides,
) -> bool {
    let gap = i64::from(defs.sectors.clearance) * TILE;
    let nudges = [-gap, 0, gap];
    nudges.iter().all(|dy| {
        nudges.iter().all(|dx| {
            let pose = GridTransform {
                x: pose.x + dx,
                y: pose.y + dy,
                ..*pose
            };
            overlap_at(grids, to, tree, solids, &pose, collides, None) == 0
        })
    })
}
