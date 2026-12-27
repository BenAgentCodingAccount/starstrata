//! Alerts for the free camera's bar: what is going wrong on the player's
//! side right now, each with where to look. Worked out afresh from the
//! world when asked (`GameEngine::alerts`), never kept; one of each kind at
//! most, the first found (grids by id, levels upward, tiles row by row,
//! people by `PersistId`).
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
//! - Crew down: one of the player's people down (critical or knocked
//!   down) but alive.
//! - No materials: something the player planned is to be made of what there
//!   is too little of; it waits, or is chosen anew.

use bevy_ecs::entity::Entity;

use super::super::engine::GameEngine;
use crate::game::allegiance::allegiance_of;
use crate::game::atmosphere::{holds_air, Gas};
use crate::game::blueprint::{missing, Blueprint, Need};
use crate::game::fabricator::{Owned, Pick};
use crate::game::grid::{Grid, GridId, GridOwner};
use crate::game::medical::{Body, Stage};
use crate::game::people::people;
use crate::game::power::fault::ReactorFault;
use crate::game::power::fuel::fuel_of;
use crate::game::read;
use crate::game::world::{Decoration, Heading, PersistId, Position, TileKind, TileMap};

/// What an alert is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertKind {
    Fire,
    ReactorFault,
    LowFuel,
    Vacuum,
    LowOxygen,
    HighCo2,
    LowFood,
    Hunger,
    /// Someone may break down soon.
    NearBreakdown,
    Breakdown,
    Hostiles,
    RaidComing,
    CrewDown,
    /// Something planned is to be of what there is too little of.
    NoMaterials,
}

/// An alert and where to look for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alert {
    pub kind: AlertKind,
    pub at: Position,
}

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
        let found = [
            (AlertKind::Fire, self.fire_on_ours()),
            (AlertKind::ReactorFault, self.reactor_fault()),
            (AlertKind::LowFuel, self.low_fuel()),
            (AlertKind::Vacuum, self.bad_air(AlertKind::Vacuum)),
            (AlertKind::LowOxygen, self.bad_air(AlertKind::LowOxygen)),
            (AlertKind::HighCo2, self.bad_air(AlertKind::HighCo2)),
            (AlertKind::LowFood, self.low_food()),
            (AlertKind::Hunger, self.weak_with_hunger()),
            (AlertKind::NearBreakdown, self.breaking(false)),
            (AlertKind::Breakdown, self.breaking(true)),
            (AlertKind::Hostiles, self.hostile_near()),
            (AlertKind::RaidComing, self.raid_coming()),
            (AlertKind::CrewDown, self.crew_down()),
            (AlertKind::NoMaterials, self.plan_short()),
        ];
        let found = found.into_iter();
        found
            .filter_map(|(kind, at)| Some(Alert { kind, at: at? }))
            .collect()
    }

    fn players(&self, grid: GridId) -> bool {
        self.grids().get(grid).is_some_and(|g| g.owner.is_player())
    }

    /// The first plan of the player's that waits for what is gone, though
    /// it was chosen for it.
    fn plan_short(&self) -> Option<Position> {
        let plans = read::with::<Blueprint>(&self.ecs);
        let plans = plans.filter(|(_, b)| !b.auto);
        let mut plans: Vec<(u64, Entity, Position)> = plans
            .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id(), *e.get::<Position>()?)))
            .filter(|&(_, _, at)| self.players(at.grid))
            .collect();
        if plans.is_empty() {
            return None;
        }
        plans.sort_unstable_by_key(|p| p.0);
        let owned = Owned::now(&self.ecs, self.grids());
        let short = |bp: Entity, need: &Need| match need.pick {
            _ if need.coming => self.order_for(bp, need.of).is_none(),
            Pick::This(ware) => owned.of_ware(ware) < u32::from(need.count),
            Pick::Any(_) => false,
        };
        let waits = |bp| missing(&self.ecs, bp).iter().any(|need| short(bp, need));
        plans.into_iter().find(|p| waits(p.1)).map(|p| p.2)
    }

    fn low_fuel(&self) -> Option<Position> {
        self.first_object(|e| fuel_of(&self.ecs, e).is_some_and(|(left, d)| left < d.warn_below))
    }

    fn fire_on_ours(&self) -> Option<Position> {
        let mut fires = self.fires().into_iter();
        fires.find(|at| self.players(at.grid))
    }

    fn reactor_fault(&self) -> Option<Position> {
        self.first_object(|e| self.ecs.get::<ReactorFault>(e).is_some())
    }

    /// The first placed object on the player's grids that `is` so.
    fn first_object(&self, is: impl Fn(Entity) -> bool) -> Option<Position> {
        let mut found: Vec<(u64, Position)> = read::with::<Decoration>(&self.ecs)
            .filter_map(|(e, _)| Some((e.id(), e.get::<PersistId>()?.0, *e.get::<Position>()?)))
            .filter(|&(_, _, at)| self.players(at.grid))
            .filter(|&(e, ..)| is(e))
            .map(|(_, id, at)| (id, at))
            .collect();
        found.sort_unstable_by_key(|&(id, _)| id);
        found.first().map(|&(_, at)| at)
    }

    /// The first tile that holds air on the player's grids whose air is
    /// `kind` (vacuum or too much carbon dioxide), but for plates out on the
    /// hull ([`is_shut_in`]), and a ship still being built.
    fn bad_air(&self, kind: AlertKind) -> Option<Position> {
        let medical = &self.defs().medical;
        let bad = |air: crate::game::atmosphere::GasMix| match kind {
            AlertKind::Vacuum => air.pressure_pa() < medical.vacuum.below_pa,
            AlertKind::LowOxygen => {
                air.pressure_pa() >= medical.vacuum.below_pa
                    && air.partial_pa(Gas::O2) < u64::from(medical.breathing.min_oxygen_pa)
            }
            _ => {
                medical
                    .breathing
                    .hypercapnia_per_tick(air.partial_pa(Gas::CO2))
                    > 0
            }
        };
        let ours = |g: &&Grid| g.owner.is_player() && !g.unfinished;
        for grid in self.grids().iter().filter(ours) {
            for (z, level) in grid.levels.iter() {
                let map = &level.tile_map;
                for y in 0..map.height() {
                    for x in 0..map.width() {
                        if holds_air(map, x, y)
                            && bad(level.atmos.mix(x, y))
                            && is_shut_in(map, x, y)
                        {
                            return Some(Position::new(grid.id, x, y, z));
                        }
                    }
                }
            }
        }
        None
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
    fn low_food(&self) -> Option<Position> {
        let (mut heads, mut first) = (0, None);
        for b in self.bodies() {
            if b.2.is_player() && b.3 != Stage::Dead {
                heads += 1;
                first = first.or(Some(b.1));
            }
        }
        let need = u64::from(self.defs().medical.hunger.low_per_head) * heads;
        (self.food_worth() < need).then_some(first).flatten()
    }

    fn weak_with_hunger(&self) -> Option<Position> {
        let weak = |who| {
            let hungry = crate::game::medical::hunger::appetite(&self.ecs, who);
            hungry >= crate::game::medical::hunger::Appetite::Weak
        };
        let mut found = self.bodies().into_iter();
        found.find(|b| b.2.is_player() && weak(b.0)).map(|b| b.1)
    }

    fn hostile_near(&self) -> Option<Position> {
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
        bodies
            .iter()
            .filter(|b| b.2.is_hostile_to(GridOwner::Player) && !b.4)
            .find(|b| ours.contains(&docks.root(b.1.grid)) || coming(b.1.grid))
            .map(|b| b.1)
            // All of them adrift, on no tile: where they are heading.
            .or_else(|| crate::game::raid::crossing_to(&self.ecs))
    }

    /// Somebody of the player's, while raiders are known to be on their way.
    fn raid_coming(&self) -> Option<Position> {
        crate::game::raid::expected(&self.ecs)?;
        let who = self.first_person()?;
        self.ecs.get::<Position>(who).copied()
    }

    fn crew_down(&self) -> Option<Position> {
        let bodies = self.bodies().into_iter();
        let mut down = bodies.filter(|b| b.2.is_player() && b.4 && b.3 != Stage::Dead);
        down.next().map(|b| b.1)
    }
}

#[cfg(test)]
mod tests;
