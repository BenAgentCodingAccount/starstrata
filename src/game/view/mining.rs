//! A ship's mining as its helm shows it: what each drill works on and what
//! has come in this trip; and the lots that came in just now.

use crate::game::engine::GameEngine;
use crate::game::grid::Grid;
use crate::game::mining::{holds, modules, status, Lot, RecentLots, Status};
use crate::game::world::Position;

/// The mining of the ship the player flies.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MiningView {
    /// Whether it is in mining mode.
    pub on: bool,
    /// Whether it mines more than what is marked.
    pub auto: bool,
    /// What each drill does, while they are on.
    pub drills: Vec<DrillView>,
    /// How much of each ore came in since it undocked, the last kind first.
    pub trip: Vec<(String, u32)>,
}

/// One drill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrillView {
    /// What it works on ("Rich iron vein"), or why it does not.
    pub says: String,
    /// How far through that it is, in percent, while it works.
    pub done: Option<u32>,
}

impl GameEngine {
    /// How the mining of the ship the player is piloting stands; `None` away
    /// from a helm or without any mining module.
    pub fn mining_view(&self) -> Option<MiningView> {
        let on = self.mining_switch()?;
        let ship = self.grids().get(self.piloting()?.grid)?;
        let name = |&(ore, n): &(u16, u32)| (self.defs().item_name(ore).to_string(), n);
        Some(MiningView {
            on,
            auto: ship.auto_mine,
            drills: if on { self.drills(ship) } else { Vec::new() },
            trip: ship.mined.0.iter().map(name).collect(),
        })
    }

    fn drills(&self, ship: &Grid) -> Vec<DrillView> {
        let doing = |at: Position| status(self.grids(), self.defs(), at);
        let drills = modules(ship).into_iter().filter_map(doing);
        drills.map(|status| self.drill(status)).collect()
    }

    fn drill(&self, status: Status) -> DrillView {
        let waits = |says: &str| (says.to_string(), None);
        let (says, done) = match status {
            Status::Off => waits("Switched off"),
            Status::Unpowered => waits("No power"),
            Status::NoBay => waits("Its outlet is blocked"),
            Status::NoRock => waits("No rock in reach"),
            Status::NoneMarked => waits("No marked rock in reach"),
            Status::Drilling { rock, pct, .. } => {
                let level = self.grids().get(rock.grid).and_then(|g| g.level(rock.z));
                let held = level.and_then(|l| holds(self.defs(), &l.tile_map, rock.x, rock.y));
                let name = held.map_or(String::new(), |h| self.rock_name(&h));
                (name, Some(pct.min(100)))
            }
        };
        DrillView { says, done }
    }

    /// The ore that came in just now, oldest first.
    pub fn recent_lots(&self) -> &[Lot] {
        let lots = self.ecs.get_resource::<RecentLots>();
        lots.map_or(&[], |l| &l.0)
    }
}
