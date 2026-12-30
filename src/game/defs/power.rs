//! The definitions of what stores power and of how what makes it goes
//! wrong: a tile's `battery` (`tiles.ron`) and a decoration's `fault`
//! (`decorations.ron`), and the checks on them and on its `fuel`.

use serde::{Deserialize, Serialize};

use super::{DecorationDef, Defs};
use crate::game::world::TileKind;

/// What a battery bank stores ([`crate::game::power::battery`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryDef {
    /// The most it holds: power times ticks.
    pub capacity: u32,
    /// The most it takes in a tick.
    pub max_charge_rate: u32,
    /// The most it gives in a tick.
    pub max_discharge_rate: u32,
}

/// How a running reactor goes wrong ([`crate::game::power::fault`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaultDef {
    /// Ticks between two rolls.
    pub every: u32,
    /// The chance of a fault at each roll, in millionths, at full load
    /// with nobody by who knows engineering.
    pub chance_ppm: u32,
    /// How many tiles off someone looks after it, making a fault rarer.
    pub crew_reach: u16,
    /// Heat each tile beside it gets when it goes wrong
    /// ([`crate::game::atmosphere::Atmosphere::add_heat`]).
    pub surge_heat: u32,
    /// Heat each tile beside it gets from then on, each time the hull
    /// cools ([`crate::game::atmosphere::COOL_EVERY`]), until it is
    /// repaired.
    pub leak_heat: u32,
    /// `(item id, count)` a repair takes.
    pub repair: Vec<(u16, u16)>,
}

impl Defs {
    /// What a battery bank holds and passes.
    pub fn battery(&self) -> BatteryDef {
        self.tile(TileKind::Battery).battery.unwrap_or_default()
    }

    /// Check batteries (one on the battery tile and no other, that holds,
    /// takes and gives something) and each decoration's fuel and fault.
    pub(super) fn validate_power(&self) -> Result<(), String> {
        for def in &self.tiles {
            let works =
                |b: BatteryDef| b.capacity > 0 && b.max_charge_rate > 0 && b.max_discharge_rate > 0;
            let ok = match def.battery {
                Some(battery) => def.kind == TileKind::Battery && works(battery),
                None => def.kind != TileKind::Battery,
            };
            if !ok {
                return Err(format!(
                    "tiles.ron: {}: the battery tile, and no other, needs a battery \
                     that holds, takes and gives something",
                    def.name
                ));
            }
        }
        self.decorations
            .iter()
            .try_for_each(|def| self.validate_reactor(def))
    }

    fn validate_reactor(&self, def: &DecorationDef) -> Result<(), String> {
        if let Some(fuel) = def.fuel {
            let bad = self.item(fuel.item).is_none()
                || fuel.per_item == 0
                || fuel.capacity < fuel.per_item
                || fuel.idle_pct > 100
                || fuel.refuel_below == 0
                || fuel.urgent_below > fuel.refuel_below;
            if bad {
                return Err(format!(
                    "decorations.ron: {}'s fuel needs an item kind there is, room for \
                     one, an idle_pct up to 100, a refuel_below above 0 and a \
                     urgent_below no higher",
                    def.name
                ));
            }
        }
        if let Some(fault) = &def.fault {
            let bad = fault.every == 0
                || fault.repair.is_empty()
                || fault.repair.iter().any(|&(id, _)| self.item(id).is_none());
            if bad {
                return Err(format!(
                    "decorations.ron: {}'s fault needs a time between rolls and a \
                     repair of item kinds there are",
                    def.name
                ));
            }
        }
        Ok(())
    }
}
