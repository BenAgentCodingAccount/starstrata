//! Transit: a ship going from one sector to another.
//!
//! A flown ship of the player's that is far enough from its sector's origin
//! can engage its drive (`PlayerCommand::Transit`). It and everything docked
//! to it change sector in one tick, for fuel from their reactors. Only grids
//! move: people, items and objects are at tiles of their grid
//! (`Position`), so all aboard come along untouched, whoever is at the helm
//! included. Shots in flight stay in the sector they were fired in.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::SectorId;
use crate::game::collision::{collides_by_kind, overlap_at, solid_levels, Collides};
use crate::game::defs::{Defs, SectorDef};
use crate::game::grid::{
    Grid, GridId, GridTransform, GridVelocity, Grids, TRANSFORM_UNITS_PER_TILE as TILE,
};
use crate::game::orders::take_commands;
use crate::game::power::fuel::{fuel_of, ReactorFuel};
use crate::game::read;
use crate::game::schedule::with_grids;
use crate::game::systems::{notify, TAKE_THE_HELM};
use crate::game::world::{Decoration, PersistId, Piloting, PlayerCommand, Position};

/// Tiles between the places tried when a ship's arrival is not clear.
const TRY_EVERY: i64 = 4;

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
                let sector = world.resource::<Defs>().sector(to);
                let name = sector.map_or("another sector".to_string(), |s| s.name.clone());
                crate::game::activity::other::arrived(world, grids, order.actor, ship, &name);
            }
            notify(world, order.actor, done.err().unwrap_or("Transit complete"));
        }
    });
}

/// Whether `ship` could go to sector `to` now, or why not. The helm menu
/// asks when it opens; [`transit_system`] asks again.
pub fn transit_check(
    world: &World,
    grids: &Grids,
    ship: GridId,
    to: SectorId,
) -> Result<(), &'static str> {
    let defs = world.resource::<Defs>();
    let grid = grids.get(ship).ok_or("No such grid")?;
    if defs.sector(to).is_none() || to == grid.sector {
        return Err("Already there");
    }
    if !grid.owner.is_player() {
        return Err("Not your ship");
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
    if !past_exit(defs, grid) {
        return Err("Too close in: fly farther out");
    }
    let left: u64 = reactors(world, &tree).iter().map(|r| u64::from(r.2)).sum();
    if left < u64::from(defs.sectors.transit_fuel) {
        return Err("Not enough reactor fuel");
    }
    Ok(())
}

/// Whether the middle of `ship` is past its sector's exit distance.
fn past_exit(defs: &Defs, ship: &Grid) -> bool {
    let Some(sector) = defs.sector(ship.sector) else {
        return false;
    };
    let (hx, hy) = half(ship);
    let (x, y) = ship.transform.to_parent(hx, hy);
    let off = |v: i64, o: i32| i128::from(v) - i128::from(i64::from(o) * TILE);
    let (dx, dy) = (off(x, sector.origin.0), off(y, sector.origin.1));
    let exit = i128::from(i64::from(sector.exit_distance) * TILE);
    dx * dx + dy * dy > exit * exit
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

/// Take `ship` and all docked to it to sector `to`.
fn engage(
    world: &mut World,
    grids: &mut Grids,
    ship: GridId,
    to: SectorId,
) -> Result<(), &'static str> {
    transit_check(world, grids, ship, to)?;
    let defs = world.resource::<Defs>();
    let arrival = arrival(defs, grids, ship, to).ok_or("No clear space to arrive in")?;
    let cost = defs.sectors.transit_fuel;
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
/// is clear. `None` when nowhere within its exit distance is.
fn arrival(defs: &Defs, grids: &Grids, ship: GridId, to: SectorId) -> Option<GridTransform> {
    let sector: &SectorDef = defs.sector(to)?;
    let (hx, hy) = half(grids.get(ship)?);
    let collides = collides_by_kind(defs);
    let tree = grids.docks.tree(ship);
    let solids = solid_levels(grids, &tree, &collides);
    let clear = |pose: &GridTransform| clear_at(defs, grids, &tree, &solids, pose, to, &collides);
    let rings = i64::from(sector.exit_distance) / TRY_EVERY;
    (0..=rings).find_map(|ring| {
        let across = move |v: i64| (-v..=v).map(move |n| (n, v));
        across(ring)
            .flat_map(|(dy, r)| across(r).map(move |(dx, _)| (dx, dy)))
            .filter(|(dx, dy)| dx.abs().max(dy.abs()) == ring)
            .map(|(dx, dy)| GridTransform {
                x: (i64::from(sector.arrival.0) + dx * TRY_EVERY) * TILE - hx,
                y: (i64::from(sector.arrival.1) + dy * TRY_EVERY) * TILE - hy,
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
