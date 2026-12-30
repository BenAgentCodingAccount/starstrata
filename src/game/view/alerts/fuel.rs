//! Low fuel: how long what is in a network's reactors lasts, all together.

use std::collections::BTreeMap;

use super::Found;
use crate::game::defs::StatOverrides;
use crate::game::engine::GameEngine;
use crate::game::fabricator::Owned;
use crate::game::grid::GridId;
use crate::game::power::fuel::{burn_permille, fuel_of, lasts};
use crate::game::power::network_of_producer;
use crate::game::read;
use crate::game::world::{Decoration, PersistId, Position};

/// Ticks in a minute at normal speed.
const MINUTE: u64 = 600;
/// Units of fuel, to tell how fast they burn by.
const MILLION: u32 = 1_000_000;

/// What burns the same item on one network, all together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::game::view) struct Tank {
    /// The item they burn.
    pub item: u16,
    /// The one with the least left: how much, and where.
    lowest: (u32, Position),
    /// The first of them by `PersistId`: the alert is about it, so that it
    /// stays one alert whichever is lowest.
    first: u64,
    pub reactors: usize,
    pub left: u64,
    /// The most they hold.
    pub holds: u64,
    /// What all with fuel in them burn in a million ticks.
    burn: u64,
    warn_ticks: u32,
}

impl Tank {
    /// How many ticks it lasts as it is used now.
    pub fn ticks(&self) -> u64 {
        (self.left * 1_000_000).checked_div(self.burn).unwrap_or(0)
    }

    /// Whether that is little enough to warn of.
    pub fn is_low(&self) -> bool {
        self.ticks() < u64::from(self.warn_ticks)
    }

    /// The same in words.
    pub fn how_long(&self) -> String {
        match self.ticks() {
            0 => "out of fuel".to_string(),
            left if left < MINUTE => "under a minute left".to_string(),
            left => format!("{} min left", left / MINUTE),
        }
    }
}

impl GameEngine {
    /// The fuel of the player's networks, each and each item burned on it
    /// by itself.
    pub(in crate::game::view) fn fuel_tanks(&self) -> Vec<Tank> {
        let mut reactors: Vec<(u64, _, u16, Position)> = read::with::<Decoration>(&self.ecs)
            .filter_map(|(e, d)| {
                Some((
                    e.get::<PersistId>()?.0,
                    e.id(),
                    d.kind,
                    *e.get::<Position>()?,
                ))
            })
            .filter(|&(_, _, _, at)| self.players(at.grid))
            .collect();
        reactors.sort_unstable_by_key(|r| r.0);
        // One on no network is one of its own.
        let mut tanks: BTreeMap<(Option<usize>, u64, u16), Tank> = BTreeMap::new();
        for (id, reactor, kind, at) in reactors {
            let Some((left, def)) = fuel_of(&self.ecs, reactor) else {
                continue;
            };
            let group = network_of_producer(self.defs(), self.grids(), kind, at).map(|n| n.group);
            let own = if group.is_none() { id } else { 0 };
            let tank = tanks.entry((group, own, def.item)).or_insert(Tank {
                item: def.item,
                lowest: (left, at),
                first: id,
                reactors: 0,
                left: 0,
                holds: 0,
                burn: 0,
                warn_ticks: def.warn_ticks,
            });
            if left < tank.lowest.0 {
                tank.lowest = (left, at);
            }
            tank.reactors += 1;
            tank.left += u64::from(left);
            tank.holds += u64::from(def.capacity);
            let its = self.ecs.get::<StatOverrides>(reactor);
            let rate = burn_permille(self.grids(), at, &def);
            // How long a million units last says how fast it burns them.
            let lasts = lasts(MILLION, &def, rate, its).filter(|_| left > 0);
            tank.burn += lasts.map_or(0, |t| u64::from(MILLION) * 1_000_000 / u64::from(t.max(1)));
        }
        tanks.into_values().collect()
    }

    /// The player's networks whose reactors run low, one alert for each and
    /// each item they burn.
    pub(super) fn low_fuel(&self) -> Vec<Found> {
        let low = self.fuel_tanks().into_iter().filter(Tank::is_low);
        low.map(|tank| {
            let (_, at) = tank.lowest;
            let of = match tank.reactors {
                1 => "1 reactor".to_string(),
                n => format!("{n} reactors"),
            };
            let what = format!(
                "{}: {} in {of}, {} in stock",
                self.place_of(at),
                tank.how_long(),
                Owned::now(&self.ecs, self.grids()).of(tank.item)
            );
            (at, Some(tank.first), what)
        })
        .collect()
    }

    /// Whether what burns in `tank` is on `grid`.
    pub(in crate::game::view) fn is_tank_on(&self, tank: &Tank, grid: GridId) -> bool {
        tank.lowest.1.grid == grid
    }
}
