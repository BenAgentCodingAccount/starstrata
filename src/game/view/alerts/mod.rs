//! Alerts: what is going wrong on the player's side right now, each with
//! where to look and whom or what it is about. Worked out afresh from the
//! world when asked (`GameEngine::alerts`); [`crate::game::alert_log`] asks,
//! and keeps since when each is so. Every one of each kind, in the order found
//! (grids by id, levels upward, tiles row by row, people by `PersistId`); of
//! places near together ([`crate::game::alert_log::NEAR`]) only the first.
//!
//! - Fire: something burns on the player's grids.
//! - Reactor fault: a reactor on the player's grids that went wrong and
//!   leaks heat until repaired ([`crate::game::power::fault`]).
//! - Low fuel: a reactor on the player's grids with little left
//!   (`warn_below`, `decorations.ron`), though crew are sent to refuel it
//!   some time before (`refuel_below`).
//! - Vacuum: a tile that holds air on the player's grids, below the
//!   pressure that hurts an unsealed body (`medical.ron` `vacuum`).
//! - Low oxygen: such a tile with air, but too little oxygen for a breath
//!   (`medical.ron` `breathing.min_oxygen_pa`).
//! - High CO2: such a tile with enough carbon dioxide to hurt a breath
//!   (`medical.ron` `breathing.hypercapnia`).
//! - Low food: less food on the player's grids than their people need for
//!   a while (`medical.ron` `hunger.low_per_head`).
//! - Hunger: one of the player's people weak with hunger, or starving.
//! - Near breakdown, breakdown: one of the player's people miserable enough to
//!   break down, or who has ([`crate::game::mood::breakdown`]).
//! - Hostiles: someone hostile to the player, up and about, on a grid
//!   docked together with (the same dock tree as) one of the player's
//!   people still alive. A hostile alone on a derelict is no alert.
//! - Meteoroids: a sensor has seen some on their way to the hull.
//! - Crew down: one of the player's people down (critical or knocked
//!   down) but alive.
//! - No materials: something the player planned is to be made of what there
//!   is too little of; it waits, or is chosen anew.
//! - No room in morgue: one of the player's own dead lies about, and no
//!   drawer is free.

use bevy_ecs::entity::Entity;

use super::super::engine::GameEngine;
use crate::game::alert_log::is_near;
use crate::game::allegiance::allegiance_of;
use crate::game::atmosphere::{holds_air, Gas, GasMix};
use crate::game::blueprint::{missing, Blueprint, Need};
pub use crate::game::defs::AlertKind;
use crate::game::fabricator::{Owned, Pick};
use crate::game::grid::{Grid, GridId, GridOwner};
use crate::game::medical::{Body, Stage};
use crate::game::people::people;
use crate::game::power::fault::ReactorFault;
use crate::game::power::fuel::fuel_of;
use crate::game::read;
use crate::game::remains::holder::{room, Kind};
use crate::game::remains::{is_own, places};
use crate::game::world::{Decoration, Heading, PersistId, Position, TileKind, TileMap};

/// An alert and where to look for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub kind: AlertKind,
    pub at: Position,
    /// The person or thing it is about, by `PersistId`; `None` for a place.
    pub who: Option<u64>,
    /// Who or what that is, or which place, in words.
    pub what: String,
}

/// Where an alert is, and [`Alert::who`] and [`Alert::what`].
pub(super) type Found = (Position, Option<u64>, String);

/// The most plans short of something that are told of.
const PLANS: usize = 12;

/// Whether `(x, y)` is in a room, whole or with a hole in it, not in a doorway
/// and not out on the hull: straight lines from it to three sides at least meet something
/// that holds the air in before they come to space.
fn is_shut_in(map: &TileMap, x: u16, y: u16) -> bool {
    // A door just opened has had no air come in yet.
    if matches!(map.tile(x, y), Some(TileKind::Door | TileKind::Airlock)) {
        return false;
    }
    let from = Position::primary(x, y);
    let meets_a_wall = |way: &Heading| {
        let line = std::iter::successors(from.faced(*way), |&(x, y)| {
            Position::primary(x, y).faced(*way)
        });
        let end = line
            .map(|(x, y)| (map.tile(x, y), holds_air(map, x, y)))
            .find(|&(kind, holds)| kind.is_none_or(|k| k == TileKind::Space) || !holds);
        end.is_some_and(|(kind, _)| kind.is_some_and(|k| k != TileKind::Space))
    };
    Heading::ALL.iter().filter(|h| meets_a_wall(h)).count() >= 3
}

impl GameEngine {
    /// What is going wrong on the player's side now, in [`AlertKind`]
    /// order (see the module docs).
    pub fn alerts(&self) -> Vec<Alert> {
        let [vacuum, low_oxygen, high_co2] = self.bad_air();
        let found = [
            (AlertKind::Fire, self.fire_on_ours()),
            (AlertKind::ReactorFault, self.reactor_fault()),
            (AlertKind::LowFuel, self.low_fuel()),
            (AlertKind::Vacuum, vacuum),
            (AlertKind::LowOxygen, low_oxygen),
            (AlertKind::HighCo2, high_co2),
            (AlertKind::LowFood, self.low_food()),
            (AlertKind::Hunger, self.weak_with_hunger()),
            (AlertKind::NearBreakdown, self.breaking(false)),
            (AlertKind::Breakdown, self.breaking(true)),
            (AlertKind::Hostiles, self.hostile_near()),
            (AlertKind::RaidComing, self.raid_coming()),
            (AlertKind::Meteoroids, self.stones_coming()),
            (AlertKind::CrewDown, self.crew_down()),
            (AlertKind::NoMaterials, self.plan_short()),
            (AlertKind::MorgueFull, self.without_drawer()),
        ];
        let each = |(kind, all): (AlertKind, Vec<Found>)| {
            all.into_iter().map(move |(at, who, what)| Alert {
                kind,
                at,
                who,
                what,
            })
        };
        found.into_iter().flat_map(each).collect()
    }

    /// Which place `at` is, in words: its grid, and its level but for 0.
    pub(super) fn place_of(&self, at: Position) -> String {
        let grid = self.grids().get(at.grid);
        let grid = grid.map_or(String::new(), |g| self.where_is(g));
        match at.z {
            0 => grid,
            z => format!("{grid}, level {z}"),
        }
    }

    /// The first of `all` for each lot near together.
    fn places(&self, all: impl IntoIterator<Item = Position>) -> Vec<Found> {
        let mut first: Vec<Position> = Vec::new();
        for at in all {
            if !first.iter().any(|&f| is_near(f, at)) {
                first.push(at);
            }
        }
        let found = first.into_iter();
        found.map(|at| (at, None, self.place_of(at))).collect()
    }

    /// `who`, at `at`, as an alert is about them.
    pub(super) fn about(&self, who: Entity, at: Position) -> Found {
        (at, self.persist_id(who), self.person_name(who))
    }

    fn players(&self, grid: GridId) -> bool {
        self.grids().get(grid).is_some_and(|g| g.owner.is_player())
    }

    /// Plans of the player's that wait for what is gone, though it was chosen
    /// for them: the first [`PLANS`].
    fn plan_short(&self) -> Vec<Found> {
        let plans = read::with::<Blueprint>(&self.ecs);
        let plans = plans.filter(|(_, b)| !b.auto);
        let mut plans: Vec<(u64, Entity, Position)> = plans
            .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id(), *e.get::<Position>()?)))
            .filter(|&(_, _, at)| self.players(at.grid))
            .collect();
        if plans.is_empty() {
            return Vec::new();
        }
        plans.sort_unstable_by_key(|p| p.0);
        let owned = Owned::now(&self.ecs, self.grids());
        let short = |bp: Entity, need: &Need| match need.pick {
            _ if need.coming => self.order_for(bp, need.of).is_none(),
            Pick::This(ware) => owned.of_ware(ware) < u32::from(need.count),
            Pick::Any(_) => false,
        };
        let waits = |bp| missing(&self.ecs, bp).iter().any(|need| short(bp, need));
        let short = plans.into_iter().filter(|p| waits(p.1)).take(PLANS);
        let named = |bp| {
            let action = self.ecs.get::<Blueprint>(bp).map(|b| b.action);
            action.map_or(String::new(), |a| a.label(self.defs()))
        };
        short
            .map(|(id, bp, at)| (at, Some(id), named(bp)))
            .collect()
    }

    /// The crew's dead who lie about, while no drawer is free.
    fn without_drawer(&self) -> Vec<Found> {
        let (world, grids) = (&self.ecs, self.grids());
        let dead = people(world).filter(|e| e.get::<Body>().is_some_and(|b| b.dead));
        let mut dead: Vec<(u64, Entity, Position)> = dead
            .filter_map(|e| Some((e.get::<PersistId>()?.0, e.id(), *e.get::<Position>()?)))
            .filter(|&(_, who, at)| self.players(at.grid) && is_own(world, who))
            .collect();
        if dead.is_empty() {
            return Vec::new();
        }
        let drawers = places::units(grids, Kind::Drawers).into_iter();
        let free: usize = drawers.map(|(at, _)| room(world, Kind::Drawers, at)).sum();
        dead.sort_unstable_by_key(|d| d.0);
        // Those there is a drawer for are on their way there.
        let without = dead.into_iter().skip(free);
        without.map(|(_, who, at)| self.about(who, at)).collect()
    }

    fn low_fuel(&self) -> Vec<Found> {
        self.objects_that(|e| fuel_of(&self.ecs, e).is_some_and(|(left, d)| left < d.warn_below))
    }

    fn fire_on_ours(&self) -> Vec<Found> {
        let fires = self.fires().into_iter();
        self.places(fires.filter(|at| self.players(at.grid)))
    }

    fn reactor_fault(&self) -> Vec<Found> {
        self.objects_that(|e| self.ecs.get::<ReactorFault>(e).is_some())
    }

    /// The placed objects on the player's grids that are so.
    fn objects_that(&self, are: impl Fn(Entity) -> bool) -> Vec<Found> {
        let mut found: Vec<(u64, Position, u16)> = read::with::<Decoration>(&self.ecs)
            .filter_map(|(e, d)| {
                let at = *e.get::<Position>()?;
                let is = self.players(at.grid) && are(e.id());
                is.then_some((e.get::<PersistId>()?.0, at, d.kind))
            })
            .collect();
        found.sort_unstable_by_key(|&(id, ..)| id);
        let name = |kind| self.defs().decoration(kind).map_or("", |d| &d.name);
        let told = found.into_iter();
        told.map(|(id, at, kind)| {
            let what = format!("{}, {}", name(kind), self.place_of(at));
            (at, Some(id), what)
        })
        .collect()
    }

    /// Where the air on the player's grids is gone, too short of oxygen, and
    /// too full of carbon dioxide, but for plates out on the hull
    /// ([`is_shut_in`]) and a ship still being built.
    fn bad_air(&self) -> [Vec<Found>; 3] {
        let medical = &self.defs().medical;
        let wrong = |air: GasMix| {
            let gone = air.pressure_pa() < medical.vacuum.below_pa;
            let least = u64::from(medical.breathing.min_oxygen_pa);
            let foul = &medical.breathing;
            [
                gone,
                !gone && air.partial_pa(Gas::O2) < least,
                foul.hypercapnia_per_tick(air.partial_pa(Gas::CO2)) > 0,
            ]
        };
        let mut found: [Vec<Position>; 3] = Default::default();
        let ours = |g: &&Grid| g.owner.is_player() && !g.unfinished;
        for grid in self.grids().iter().filter(ours) {
            for (z, level) in grid.levels.iter() {
                let map = &level.tile_map;
                for y in 0..map.height() {
                    for x in 0..map.width() {
                        if !holds_air(map, x, y) {
                            continue;
                        }
                        let wrong = wrong(level.atmos.mix(x, y));
                        let at = Position::new(grid.id, x, y, z);
                        for (is, all) in wrong.into_iter().zip(&mut found) {
                            let told = || all.iter().any(|&a| is_near(a, at));
                            if is && !told() && is_shut_in(map, x, y) {
                                all.push(at);
                            }
                        }
                    }
                }
            }
        }
        found.map(|all| self.places(all))
    }

    /// Everyone with a body, by `PersistId`: `(entity, where, side, stage,
    /// down)`.
    fn bodies(&self) -> Vec<(Entity, Position, GridOwner, Stage, bool)> {
        let def = &self.defs().medical;
        let mut all: Vec<(u64, Entity, Position, GridOwner, Stage, bool)> = people(&self.ecs)
            .filter_map(|e| {
                let body = e.get::<Body>()?;
                let side = allegiance_of(&self.ecs, e.id());
                let at = *e.get::<Position>()?;
                let id = e.get::<PersistId>()?.0;
                Some((id, e.id(), at, side, body.stage(def), body.downed(def)))
            })
            .collect();
        all.sort_unstable_by_key(|&(id, ..)| id);
        all.into_iter()
            .map(|(_, e, at, side, stage, down)| (e, at, side, stage, down))
            .collect()
    }

    /// The seconds of hunger all the food the player owns would take off.
    fn food_worth(&self) -> u64 {
        let rows = self.resources().into_iter().flat_map(|c| c.rows);
        rows.filter_map(|row| {
            let food = self.defs().item(row.item)?.food.as_ref()?;
            Some(u64::from(row.owned.total) * u64::from(food.feeds))
        })
        .sum()
    }

    /// Where the first of the player's people is, when there is less food
    /// about than they all need.
    fn low_food(&self) -> Vec<Found> {
        let (mut heads, mut first) = (0, None);
        for b in self.bodies() {
            if b.2.is_player() && b.3 != Stage::Dead {
                heads += 1;
                first = first.or(Some(b.1));
            }
        }
        let need = u64::from(self.defs().medical.hunger.low_per_head) * heads;
        let first = first.filter(|_| self.food_worth() < need);
        // Whoever is first: there is one larder.
        let what = format!("{heads} to feed");
        first.map(|at| (at, Some(0), what)).into_iter().collect()
    }

    fn weak_with_hunger(&self) -> Vec<Found> {
        let weak = |who| {
            let hungry = crate::game::medical::hunger::appetite(&self.ecs, who);
            hungry >= crate::game::medical::hunger::Appetite::Weak
        };
        let found = self.bodies().into_iter();
        let found = found.filter(|b| b.2.is_player() && weak(b.0));
        found.map(|b| self.about(b.0, b.1)).collect()
    }

    fn hostile_near(&self) -> Vec<Found> {
        let docks = &self.grids().docks;
        let coming = |grid| {
            let raids = crate::game::raid::raids(&self.ecs);
            raids.iter().any(|r| r.ship == grid)
        };
        let bodies = self.bodies();
        let ours: Vec<GridId> = bodies
            .iter()
            .filter(|b| b.2.is_player() && b.3 != Stage::Dead)
            .map(|b| docks.root(b.1.grid))
            .collect();
        let found: Vec<Found> = bodies
            .iter()
            .filter(|b| b.2.is_hostile_to(GridOwner::Player) && !b.4)
            .filter(|b| ours.contains(&docks.root(b.1.grid)) || coming(b.1.grid))
            .map(|b| self.about(b.0, b.1))
            .collect();
        if !found.is_empty() {
            return found;
        }
        // All of them adrift, on no tile: where they are heading.
        let heading = crate::game::raid::crossing_to(&self.ecs).into_iter();
        let what = |at| format!("Drifting over to {}", self.place_of(at));
        heading.map(|at| (at, Some(0), what(at))).collect()
    }

    /// Somebody of the player's, while raiders are known to be on their way.
    fn raid_coming(&self) -> Vec<Found> {
        let coming = crate::game::raid::expected(&self.ecs);
        let who = coming.and_then(|_| self.first_person());
        let at = who.and_then(|who| self.ecs.get::<Position>(who));
        let told = at.map(|&at| (at, Some(0), "Raiders are on their way".to_string()));
        told.into_iter().collect()
    }

    /// Where the first of the stones on their way will hit.
    fn stones_coming(&self) -> Vec<Found> {
        use crate::game::meteoroids::{expected, targets};
        let coming = expected(&self.ecs).into_iter();
        let at = coming.flat_map(|s| targets(self.defs(), self.grids(), s).into_iter().take(1));
        at.map(|at| (at, None, self.place_of(at))).collect()
    }

    fn crew_down(&self) -> Vec<Found> {
        let bodies = self.bodies().into_iter();
        let down = bodies.filter(|b| b.2.is_player() && b.4 && b.3 != Stage::Dead);
        down.map(|b| self.about(b.0, b.1)).collect()
    }
}

#[cfg(test)]
mod tests;
