//! Telling an active radar to ping, between ticks: with someone possessed
//! or in the free camera, from the system map.

use super::{Radar, Radars};
use crate::game::defs::Defs;
use crate::game::level::Level;
use crate::game::world::{Position, TileKind};
use crate::game::GameEngine;

/// Why a sensor does nothing.
pub const NO_POWER: &str = "No power";

/// An active radar of the player's, for the system map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadarView {
    pub at: Position,
    /// Whether it can ping now, or why not.
    pub check: Result<(), &'static str>,
    /// Ticks until it has cooled down.
    pub wait: u32,
}

/// Whether the active radar at `(x, y)` of `level` could ping now, or why
/// not. Its network must have the burst to spare, from its reactors or its
/// batteries: everything else on it stays on.
pub fn ping_check(level: &Level, defs: &Defs, (x, y): (u16, u16)) -> Result<(), &'static str> {
    if level.power.powered.binary_search(&(x, y)).is_err() {
        return Err(NO_POWER);
    }
    let radar = level.radars.get(&(x, y)).copied().unwrap_or_default();
    if radar.pinging || radar.wait > 0 {
        return Err("Cooling down");
    }
    let spike = defs.sensors.ping().map_or(0, |p| p.power_spike);
    if spare(level, defs, (x, y)) < spike {
        return Err("Not enough spare power: build battery banks");
    }
    Ok(())
}

/// What the network of tile `(x, y)` could give for a tick on top of what
/// is asked of it: what its reactors have over, and what its batteries can.
fn spare(level: &Level, defs: &Defs, (x, y): (u16, u16)) -> u32 {
    let network = level.power.tiles.network_of(x, y);
    let Some(net) = network.and_then(|n| level.power.networks.get(n)) else {
        return 0;
    };
    let battery = defs.battery();
    let banks = net.storage.checked_div(battery.capacity).unwrap_or(0);
    let stored = net.stored.min(banks * battery.max_discharge_rate);
    (net.supply + stored).saturating_sub(net.demand)
}

/// Whether what a save says of a level's radars can be.
pub(crate) fn are_valid(radars: &Radars, defs: &Defs) -> bool {
    let longest = defs.sensors.ping().map_or(0, |p| p.cooldown_ticks);
    radars.values().all(|r| r.wait <= longest)
}

impl GameEngine {
    /// Every active radar of the player's, by grid, level and tile.
    pub fn radars(&self) -> Vec<RadarView> {
        let mut found = Vec::new();
        for grid in self.grids().iter().filter(|g| g.owner.is_player()) {
            for (z, level) in grid.levels.iter() {
                let (cells, width) = (level.tile_map.cells().0, level.tile_map.width());
                for (i, _) in (0..)
                    .zip(cells)
                    .filter(|(_, &k)| k == TileKind::ActiveRadar)
                {
                    let i: usize = i;
                    let tile = (
                        (i % usize::from(width)) as u16,
                        (i / usize::from(width)) as u16,
                    );
                    found.push(RadarView {
                        at: Position::new(grid.id, tile.0, tile.1, z),
                        check: ping_check(level, self.defs(), tile),
                        wait: level.radars.get(&tile).map_or(0, |r| r.wait),
                    });
                }
            }
        }
        found
    }

    /// Have the player's active radar at `at` ping on the next tick, or why
    /// it can't.
    pub fn ping(&mut self, at: Position) -> Result<(), &'static str> {
        let grid = self.grids().get(at.grid).filter(|g| g.owner.is_player());
        let level = grid
            .and_then(|g| g.level(at.z))
            .filter(|l| l.tile_map.tile(at.x, at.y) == Some(TileKind::ActiveRadar))
            .ok_or("No radar there")?;
        ping_check(level, self.defs(), at.xy())?;
        let grid = self.grids_mut().get_mut(at.grid);
        if let Some(level) = grid.and_then(|g| g.level_mut(at.z)) {
            let pinging = Radar {
                wait: 0,
                pinging: true,
            };
            level.radars.insert(at.xy(), pinging);
        }
        Ok(())
    }
}
