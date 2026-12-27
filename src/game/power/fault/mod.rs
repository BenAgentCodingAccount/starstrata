//! Reactor faults: a reactor that burns fuel for a loaded network now and
//! then goes wrong. It throws a surge of heat and burning sparks beside it and goes
//! on leaking heat, still putting out power, until someone repairs it
//! ([`SiteAction::RepairObject`]). A risk in the background, rarer the
//! better the engineer who works near it: every number is its kind's
//! `fault` in `decorations.ron` ([`FaultDef`]).
//!
//! On the player's grids a fault plans its own repair (a blueprint, `auto`
//! set), as damage to a tile does, so crew fetch the parts unasked.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::fuel::is_out;
use super::{network_at, NetworkPower};
use crate::game::allegiance::allegiance_of;
use crate::game::atmosphere::COOL_EVERY;
use crate::game::construction::SiteAction;
use crate::game::defs::{scaled, Defs, FaultDef, Skill, Stat, StatOverrides};
use crate::game::grid::{GridOwner, Grids};
use crate::game::medical::Body;
use crate::game::objects::{footprint, object_at};
use crate::game::people::people;
use crate::game::read;
use crate::game::rng::SimRng;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::skills;
use crate::game::world::{Decoration, PersistId, Position};

/// A reactor that went wrong and leaks heat until it is repaired. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactorFault;

/// A placed object that can go wrong.
struct Reactor {
    entity: Entity,
    kind: u16,
    at: Position,
    faulty: bool,
}

/// Fault system: rolls for each running reactor under load whether it goes
/// wrong, and has the faulty ones leak heat, in `PersistId` order. Runs
/// after `power_system` (this tick's load) and before the atmosphere,
/// which spreads the heat. A reactor out of fuel does neither.
pub fn fault_system(world: &mut World) {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0) + 1;
    // On most ticks no kind of reactor is due.
    let due = |every: u64| tick.is_multiple_of(every);
    let kinds = &world.resource::<Defs>().decorations;
    let mut faults = kinds.iter().filter_map(|d| d.fault.as_ref());
    if !due(COOL_EVERY) && !faults.any(|f| due(u64::from(f.every))) {
        return;
    }
    with_grids(world, |world, grids| {
        for reactor in reactors(world) {
            let Some(def) = fault_def(world.resource::<Defs>(), reactor.kind) else {
                continue;
            };
            let every = match reactor.faulty {
                true => COOL_EVERY,
                false => u64::from(def.every),
            };
            if !tick.is_multiple_of(every) || is_out(world, reactor.entity) {
                continue;
            }
            let def = def.clone();
            if reactor.faulty {
                warm(world, grids, &reactor, def.leak_heat);
            } else {
                let chance = chance_ppm(world, grids, &reactor, &def);
                if chance > 0 && world.resource_mut::<SimRng>().range(1, 1_000_000) <= chance {
                    go_wrong(world, grids, &reactor, &def);
                }
            }
        }
    });
}

/// How decoration kind `kind` goes wrong, if it does.
fn fault_def(defs: &Defs, kind: u16) -> Option<&FaultDef> {
    defs.decoration(kind)?.fault.as_ref()
}

/// Every placed object, in `PersistId` order.
fn reactors(world: &World) -> Vec<Reactor> {
    let mut all: Vec<(u64, Reactor)> = read::with::<Decoration>(world)
        .filter_map(|(e, d)| {
            let reactor = Reactor {
                entity: e.id(),
                kind: d.kind,
                at: *e.get::<Position>()?,
                faulty: e.contains::<ReactorFault>(),
            };
            Some((e.get::<PersistId>()?.0, reactor))
        })
        .collect();
    all.sort_unstable_by_key(|&(id, _)| id);
    all.into_iter().map(|(_, r)| r).collect()
}

/// The chance, in millionths, that `reactor` goes wrong at a roll: its
/// kind's, times its network's load, divided by one more than the best
/// Engineering level near it.
fn chance_ppm(world: &World, grids: &Grids, reactor: &Reactor, def: &FaultDef) -> u32 {
    let at = reactor.at;
    let load = network_at(grids, at).map_or(0, NetworkPower::load_permille);
    let minded = u64::from(engineering_near(world, grids, at, def.crew_reach));
    let own = StatOverrides::mult(world.get(reactor.entity), Stat::FaultChanceMult);
    let base = scaled(def.chance_ppm, own);
    let chance = u64::from(base) * u64::from(load) / 1000 / (1 + minded);
    u32::try_from(chance).unwrap_or(u32::MAX)
}

/// The best Engineering level among those on `at`'s grid owner's side who
/// are up within `reach` tiles of `at`, on its level; 0 with nobody.
fn engineering_near(world: &World, grids: &Grids, at: Position, reach: u16) -> u8 {
    let Some(owner) = grids.get(at.grid).map(|g| g.owner) else {
        return 0;
    };
    let medical = &world.resource::<Defs>().medical;
    people(world)
        .filter(|e| {
            e.get::<Position>().is_some_and(|p| {
                (p.grid, p.z) == (at.grid, at.z)
                    && p.x.abs_diff(at.x).max(p.y.abs_diff(at.y)) <= reach
            })
        })
        .filter(|e| !e.get::<Body>().is_some_and(|b| b.dead || b.downed(medical)))
        .filter(|e| allegiance_of(world, e.id()) == owner)
        .map(|e| skills::level(world, e.id(), Skill::Engineering))
        .max()
        .unwrap_or(0)
}

/// `reactor` goes wrong: its surge of heat, and on the player's grids the
/// repair planned.
fn go_wrong(world: &mut World, grids: &mut Grids, reactor: &Reactor, def: &FaultDef) {
    world.entity_mut(reactor.entity).insert(ReactorFault);
    crate::game::activity::other::fault(world, reactor.at, reactor.kind);
    warm(world, grids, reactor, def.surge_heat);
    let beside: Vec<Position> = tiles_beside(world.resource::<Defs>(), reactor.kind, reactor.at)
        .into_iter()
        .map(|(x, y)| reactor.at.with_xy(x, y))
        .collect();
    crate::game::fire::spread::throw_sparks(world, grids, &beside);
    let owner = grids.get(reactor.at.grid).map(|g| g.owner);
    if owner == Some(GridOwner::Player) {
        let repair = SiteAction::RepairObject(reactor.kind);
        crate::game::blueprint::place_blueprint(world, grids, reactor.at, repair, true);
    }
}

/// Warm the air on every tile beside `reactor` by `heat`, less where its
/// chassis soaks some up.
fn warm(world: &World, grids: &mut Grids, reactor: &Reactor, heat: u32) {
    let heat = StatOverrides::scaled(world.get(reactor.entity), Stat::WasteOutputMult, heat);
    let tiles = tiles_beside(world.resource::<Defs>(), reactor.kind, reactor.at);
    let level = grids
        .get_mut(reactor.at.grid)
        .and_then(|g| g.level_mut(reactor.at.z));
    if let Some(level) = level {
        for (x, y) in tiles {
            level.atmos.add_heat(x, y, heat);
        }
    }
}

/// The tiles sharing a side with an object of `kind` at `at`, each once.
fn tiles_beside(defs: &Defs, kind: u16, at: Position) -> Vec<(u16, u16)> {
    let own = footprint(defs, kind, at);
    let mut out: Vec<(u16, u16)> = Vec::new();
    for (tile, _) in own
        .iter()
        .flat_map(|&t| crate::game::pawn_orders::beside(t))
    {
        if !own.contains(&tile) && !out.contains(&tile.xy()) {
            out.push(tile.xy());
        }
    }
    out
}

/// The repair the object covering `at` needs, if it went wrong.
pub fn repair_at(world: &World, at: Position) -> Option<SiteAction> {
    let object = object_at(world, at)?;
    world.get::<ReactorFault>(object.entity)?;
    Some(SiteAction::RepairObject(object.kind))
}

/// The object covering `at` is repaired.
pub(crate) fn mend_at(world: &mut World, at: Position) {
    if let Some(object) = object_at(world, at) {
        world.entity_mut(object.entity).remove::<ReactorFault>();
    }
}

#[cfg(test)]
mod tests;
