//! Transit: a ship going from one sector to another.
//!
//! A flown ship of the player's that is clear of every other grid, wherever
//! in its sector it is, can engage its drive (`PlayerCommand::Transit`) for any site known
//! at least by its kind. It and everything docked
//! to it are on their way for a while ([`super::trip`]), for fuel from their
//! reactors, and then there. Only grids move: people, items and objects are at tiles of their grid
//! (`Position`), so all aboard come along untouched, whoever is at the helm
//! included. Shots in flight stay in the sector they were fired in.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::gap::is_clear;
use super::sites::{IntelLevel, SectorMap};
use super::SectorId;
use crate::game::activity::other as news;
use crate::game::collision::{collides_by_kind, overlap_at, solid_levels, Collides};
use crate::game::defs::Defs;
use crate::game::grid::{
    Grid, GridId, GridOwner, GridTransform, GridVelocity, Grids, TRANSFORM_UNITS_PER_TILE as TILE,
};
use crate::game::guns::flight::Projectile;
use crate::game::orders::take_commands;
use crate::game::power::fuel::{fuel_of, ReactorFuel};
use crate::game::read;
use crate::game::remains::flung::Flung;
use crate::game::schedule::with_grids;
use crate::game::shipyard::NOT_LAUNCHED;
use crate::game::spacewalk::drift::Drifting;
use crate::game::spacewalk::is_outside;
use crate::game::systems::{notify, TAKE_THE_HELM};
use crate::game::thrust::push;
use crate::game::world::{Decoration, PersistId, Piloting, PlayerCommand, Position};

/// Tiles between the places tried when a ship's arrival is not clear.
const TRY_EVERY: i64 = 4;

/// Why a ship can't go yet with something within `drive_gap` of it.
pub const TOO_CLOSE: &str = "Too close to something: fly clear of it";

/// Told to someone who tries to leave a ship under way, or let others in.
pub const UNDER_WAY: &str = "Not while under way";

/// Transit system: runs `PlayerCommand::Transit` for the grid its actor
/// flies, then takes every ship under way a tick further ([`super::trip`]).
/// Runs right after `flight_system`, so a ship arrives still.
pub fn transit_system(world: &mut World) {
    let orders = take_commands(world, |c| matches!(c, PlayerCommand::Transit { .. }));
    if orders.is_empty() && world.resource::<SectorMap>().trips.is_empty() {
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
                .and_then(|ship| engage(world, grids, order.actor, ship, to));
            notify(world, order.actor, done.unwrap_or_else(|why| why));
        }
        let trips = world.resource::<SectorMap>().trips.iter();
        for sector in trips.map(|t| t.sector).collect::<Vec<_>>() {
            go_on(world, grids, sector);
        }
    });
}

/// Why a ship can't go to a site nobody knows the kind of.
pub const NOT_SCANNED: &str = "Not scanned well enough to fly there";

/// Why a ship can't go anywhere without an engine that works.
pub const NO_ENGINE: &str = "No working engine";

/// Whether `ship` could go to sector `to` now, or why not; for one under
/// way, whether it could turn round to it.
pub fn transit_check(
    world: &World,
    grids: &Grids,
    ship: GridId,
    to: SectorId,
) -> Result<(), &'static str> {
    Drive::of(world, grids, ship)?.check(world, to)
}

/// What a ship's drive can do now, found once for all the sites it could go
/// to ([`Drive::check`]).
#[derive(Debug, Clone, Copy)]
pub struct Drive {
    /// Where the ship is.
    from: SectorId,
    /// Whether it could go anywhere, or why not.
    ready: Result<(), &'static str>,
    fuel: u64,
}

impl Drive {
    pub fn of(world: &World, grids: &Grids, ship: GridId) -> Result<Self, &'static str> {
        Ok(Self {
            from: grids.get(ship).ok_or("No such grid")?.sector,
            ready: ready(world, grids, ship),
            fuel: drive_fuel(world, grids, ship),
        })
    }

    pub fn check(&self, world: &World, to: SectorId) -> Result<(), &'static str> {
        if to == self.from {
            return Err("Already there");
        }
        let map = world.resource::<SectorMap>();
        let site = map.get(to).ok_or("No such place")?;
        if let Some(trip) = map.trip_in(self.from) {
            return match to {
                _ if to == trip.behind() => Ok(()),
                _ if to == trip.bound_for() => Err("On the way there"),
                _ => Err("Under way: it can only turn back"),
            };
        }
        if site.intel < IntelLevel::RoughType {
            return Err(NOT_SCANNED);
        }
        self.ready?;
        let cost = map.fuel(&world.resource::<Defs>().sectors, self.from, to);
        if self.fuel < u64::from(cost.ok_or("No such place")?) {
            return Err("Not enough reactor fuel");
        }
        Ok(())
    }
}

/// Whether `ship` could go anywhere now, whatever the way and the fuel.
fn ready(world: &World, grids: &Grids, ship: GridId) -> Result<(), &'static str> {
    let defs = world.resource::<Defs>();
    let grid = grids.get(ship).ok_or("No such grid")?;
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
    let mut along = tree.iter().map(|&g| grids.get(g));
    if along.any(|g| g.is_none_or(|g| g.anchored)) {
        return Err("Docked to something fixed");
    }
    // Traders and raiders have ways of their own.
    let mut along = tree.iter().filter_map(|&g| grids.get(g));
    if along.any(|g| matches!(g.owner, GridOwner::Faction(_))) {
        return Err("Someone else's ship is docked to it");
    }
    if !is_clear(grids, &tree, defs.sectors.drive_gap) {
        return Err(TOO_CLOSE);
    }
    let out = |at: &Position| {
        tree.contains(&at.grid)
            && (is_outside(grids, *at) || super::trip::opens_on_space(grids, *at))
    };
    let mut people = crate::game::people::people(world);
    if people.any(|p| p.get::<Position>().is_some_and(out)) {
        return Err("Someone is outside: get them in first");
    }
    if push(grids, defs, ship).thrust == 0 {
        return Err(NO_ENGINE);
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

/// Send `ship` and all docked to it to sector `to`, for all the fuel the way
/// takes; one under way turns round. What the pilot is told.
fn engage(
    world: &mut World,
    grids: &mut Grids,
    pilot: Entity,
    ship: GridId,
    to: SectorId,
) -> Result<&'static str, &'static str> {
    transit_check(world, grids, ship, to)?;
    let from = grids.sector_of(ship);
    let mut map = world.resource_mut::<SectorMap>();
    if let Some(trip) = map.trips.iter_mut().find(|t| t.sector == from) {
        trip.turn();
        let left = trip.left();
        news::turned_round(world, grids, pilot, ship, (to, left));
        return Ok("Turned round");
    }
    let def = &world.resource::<Defs>().sectors;
    let map = world.resource::<SectorMap>();
    let cost = map.fuel(def, from, to).ok_or("No such place")?;
    let long = map.trip(def, from, to).ok_or("No such place")?;
    let tree = grids.docks.tree(ship);
    burn(world, &tree, cost);
    super::trip::shut_outside(world, grids, &tree);
    let mut map = world.resource_mut::<SectorMap>();
    let sector = map.set_off(ship, (from, to), long);
    put(grids, &tree, sector, GridTransform::IDENTITY);
    news::set_off(world, grids, pilot, ship, (to, long));
    Ok("Under way")
}

/// Put the dock tree `tree`, its root first, in `sector` at `pose`, still.
fn put(grids: &mut Grids, tree: &[GridId], sector: SectorId, pose: GridTransform) {
    for &id in tree {
        if let Some(grid) = grids.get_mut(id) {
            grid.sector = sector;
            grid.velocity = GridVelocity::default();
        }
    }
    let root = tree.first().map(|&id| grids.docks.root(id));
    if let Some(root) = root.and_then(|id| grids.get_mut(id)) {
        root.transform = pose;
    }
    crate::game::dock::update_transforms(grids);
    // Drawn where it is now, not sliding there from its old place.
    for &id in tree {
        if let Some(grid) = grids.get_mut(id) {
            grid.previous_transform = grid.transform;
        }
    }
}

/// A tick more for the ship under way in `sector`; there, it arrives.
fn go_on(world: &mut World, grids: &mut Grids, sector: SectorId) {
    let ships: Vec<GridId> = grids.in_sector(sector).map(|g| g.id).collect();
    super::trip::shut_outside(world, grids, &ships);
    let mut map = world.resource_mut::<SectorMap>();
    let trip = map.trips.iter_mut().find(|t| t.sector == sector);
    let Some((ship, to)) = trip.and_then(|t| t.go_on().then(|| (t.ship, t.bound_for()))) else {
        return;
    };
    // The ship may have come apart on the way: whatever is left arrives.
    let whole = ships.contains(&ship).then_some(ship);
    if let Some(ship) = whole.or(ships.first().copied()) {
        arrive(world, grids, ship, to);
    }
    let map = &mut world.resource_mut::<SectorMap>();
    map.trips.retain(|t| t.sector != sector);
}

/// `ship`, and all that is with it, comes out of its trip in `to`, which is
/// made if nobody has been there, and known for what it is from now on.
fn arrive(world: &mut World, grids: &mut Grids, ship: GridId, to: SectorId) {
    super::places::make(world, grids, to);
    if let Some(site) = world.resource_mut::<SectorMap>().get_mut(to) {
        site.resolve();
    }
    let root = grids.docks.root(ship);
    let left = grids.sector_of(root);
    let pose = arrival(world.resource::<Defs>(), grids, root, to);
    let was = grids.get(root).map_or(pose, |g| g.transform);
    let (dx, dy) = (pose.x - was.x, pose.y - was.y);
    let tree = grids.docks.tree(root);
    put(grids, &tree, to, pose);
    // What came off it on the way, and whoever did, still beside it.
    let others = grids.in_sector(left).map(|g| g.id).collect::<Vec<_>>();
    for id in others {
        if let Some(grid) = grids.get_mut(id) {
            grid.sector = to;
            grid.transform.x += dx;
            grid.transform.y += dy;
            grid.previous_transform = grid.transform;
        }
    }
    for mut body in world.query::<&mut Drifting>().iter_mut(world) {
        if body.sector == left {
            (body.sector, body.x, body.y) = (to, body.x + dx, body.y + dy);
        }
    }
    for mut thing in world.query::<&mut Flung>().iter_mut(world) {
        if thing.sector == left {
            (thing.sector, thing.x, thing.y) = (to, thing.x + dx, thing.y + dy);
        }
    }
    let mut shots = world.query::<(Entity, &Projectile)>();
    let shots = shots.iter(world).filter(|(_, s)| s.sector == left);
    for shot in shots.map(|(e, _)| e).collect::<Vec<_>>() {
        world.despawn(shot);
    }
    news::arrived(world, grids, ship, to);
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
/// is clear. With nowhere within its reach clear, the last of them.
fn arrival(defs: &Defs, grids: &Grids, ship: GridId, to: SectorId) -> GridTransform {
    let place = defs.sectors.arrival(to);
    let (hx, hy) = grids.get(ship).map_or((0, 0), half);
    let collides = collides_by_kind(defs);
    let tree = grids.docks.tree(ship);
    let solids = solid_levels(grids, &tree, &collides);
    let clear = |pose: &GridTransform| clear_at(defs, grids, &tree, &solids, pose, to, &collides);
    let rings = i64::from(place.reach) / TRY_EVERY;
    let pose = |(dx, dy): (i64, i64)| GridTransform {
        x: (i64::from(place.arrival.0) + dx * TRY_EVERY) * TILE - hx,
        y: (i64::from(place.arrival.1) + dy * TRY_EVERY) * TILE - hy,
        ..GridTransform::IDENTITY
    };
    let found = (0..=rings).find_map(|ring| {
        let across = move |v: i64| (-v..=v).map(move |n| (n, v));
        across(ring)
            .flat_map(|(dy, r)| across(r).map(move |(dx, _)| (dx, dy)))
            .filter(|(dx, dy)| dx.abs().max(dy.abs()) == ring)
            .map(pose)
            .find(&clear)
    });
    found.unwrap_or_else(|| pose((rings, rings)))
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
