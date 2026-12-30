//! How many machines ran and how many had no power, every few ticks, for
//! the graph a wall screen shows ([`crate::game::world::Shows::Machines`]).
//! Each of the player's grids keeps its own ([`crate::game::grid::Grid`]),
//! and saves keep them. Nothing in the simulation reads it back.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::game::defs::Defs;
use crate::game::grid::Grid;
use crate::game::switching::is_on;
use crate::game::world::TileKind;

/// Ticks between two entries: six minutes of the ship's time.
pub const EVERY: u64 = 60;
/// The most entries kept: seven days of them.
pub const KEPT: usize = 7 * 240;

/// The machines of a grid at one time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Machines {
    /// Switched on, with power.
    pub running: u16,
    /// Switched on, without.
    pub without: u16,
}

/// A grid's machines over time, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MachineLog(pub VecDeque<Machines>);

impl MachineLog {
    fn note(&mut self, now: Machines) {
        if self.0.len() >= KEPT {
            self.0.pop_front();
        }
        self.0.push_back(now);
    }
}

/// Whether `kind` is a machine that needs power.
fn counts(defs: &Defs, kind: TileKind) -> bool {
    kind.is_machine() && defs.tile(kind).power_draw > 0
}

/// The machines of `grid` now, by the last tick's power.
pub fn count(defs: &Defs, grid: &Grid) -> Machines {
    let mut now = Machines::default();
    for (_, level) in grid.levels.iter() {
        let map = &level.tile_map;
        let wide = usize::from(map.width()).max(1);
        for (i, &kind) in map.cells().0.iter().enumerate() {
            if !kind.is_machine() || !counts(defs, kind) {
                continue;
            }
            let (x, y) = ((i % wide) as u16, (i / wide) as u16);
            if level.power.powered.binary_search(&(x, y)).is_ok() {
                now.running += 1;
            } else if is_on(map, x, y) {
                now.without += 1;
            }
        }
    }
    now
}

/// Machine log system: runs after power, every [`EVERY`] ticks.
pub fn machine_log_system(
    defs: bevy_ecs::system::Res<Defs>,
    mut grids: bevy_ecs::system::ResMut<crate::game::grid::Grids>,
) {
    for grid in grids.iter_mut().filter(|g| g.owner.is_player()) {
        let now = count(&defs, grid);
        grid.machine_log.note(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GameEngine;

    #[test]
    fn the_demo_runs_its_machines_and_an_entry_comes_every_minute_or_so() {
        let mut engine = GameEngine::new_demo_scene();
        for _ in 0..=2 * EVERY {
            engine.tick();
        }
        let station = engine.grids().primary();
        let now = count(engine.defs(), station);
        assert!(now.running > 10 && now.without == 0, "{now:?}");
        assert!((2..=3).contains(&station.machine_log.0.len()));
        assert_eq!(station.machine_log.0.back(), Some(&now));
    }

    #[test]
    fn it_forgets_the_oldest() {
        let mut log = MachineLog::default();
        for running in 0..KEPT as u16 + 5 {
            log.note(Machines {
                running,
                without: 0,
            });
        }
        assert_eq!((log.0.len(), log.0[0].running), (KEPT, 5));
    }
}
