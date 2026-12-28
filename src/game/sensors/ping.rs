//! Telling an active radar to ping, between ticks: with someone possessed
//! or in the free camera, from the system map. A ping goes one way, as wide
//! or narrow as it is told ([`PingAim`]).

use serde::{Deserialize, Serialize};

use super::{Radar, Radars};
use crate::game::defs::Defs;
use crate::game::level::Level;
use crate::game::trig::{cos_q30, rotate, sin_q30};
use crate::game::world::{Position, TileKind};
use crate::game::GameEngine;

/// Why a sensor does nothing.
pub const NO_POWER: &str = "No power";

/// Where a ping goes: a cone on the system map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PingAim {
    /// The way its middle points: a binary angle, clockwise from up.
    pub angle: u16,
    /// How wide it is, in degrees.
    pub width: u16,
}

impl PingAim {
    /// Whether what is `(x, y)` map units off (y down) is in it, however far.
    pub fn covers(&self, (x, y): (i32, i32)) -> bool {
        if (x, y) == (0, 0) {
            return true;
        }
        let units = |v: i32| i64::from(v) << 8;
        let (side, down) = rotate(units(x), units(y), self.angle.wrapping_neg());
        let half = (u32::from(self.width.min(180)) * 65536 / 720) as u16;
        let ahead = -down;
        ahead > 0 && side.abs() * i64::from(cos_q30(half)) <= ahead * i64::from(sin_q30(half))
    }
}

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
    if radar.pinging.is_some() || radar.wait > 0 {
        return Err("Cooling down");
    }
    let spike = defs.sensors.ping().map_or(0, |p| p.power_spike);
    if spare(level, (x, y)) < spike {
        return Err("Not enough spare power: build battery banks");
    }
    Ok(())
}

/// What the network of tile `(x, y)` could give for a tick on top of what
/// is asked of it: what its reactors have over, and what its batteries can.
fn spare(level: &Level, (x, y): (u16, u16)) -> u32 {
    let network = level.power.tiles.network_of(x, y);
    let Some(net) = network.and_then(|n| level.power.networks.get(n)) else {
        return 0;
    };
    (net.supply + net.ready).saturating_sub(net.demand)
}

fn is_wide_enough((least, most): (u16, u16), width: u16) -> bool {
    (least..=most).contains(&width)
}

/// Whether what a save says of a level's radars can be.
pub(crate) fn are_valid(radars: &Radars, defs: &Defs) -> bool {
    let def = defs.sensors.ping();
    radars.values().all(|r| {
        let fits = |a: PingAim| def.is_some_and(|p| is_wide_enough(p.widths, a.width));
        r.wait <= def.map_or(0, |p| p.cooldown_ticks) && r.pinging.is_none_or(fits)
    })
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

    /// Have the player's active radar at `at` ping where `aim` points on the
    /// next tick, or why it can't.
    pub fn ping(&mut self, at: Position, aim: PingAim) -> Result<(), &'static str> {
        let grid = self.grids().get(at.grid).filter(|g| g.owner.is_player());
        let level = grid
            .and_then(|g| g.level(at.z))
            .filter(|l| l.tile_map.tile(at.x, at.y) == Some(TileKind::ActiveRadar))
            .ok_or("No radar there")?;
        ping_check(level, self.defs(), at.xy())?;
        let widths = self.defs().sensors.ping().map_or((0, 0), |p| p.widths);
        if !is_wide_enough(widths, aim.width) {
            return Err("No radar can do that");
        }
        let grid = self.grids_mut().get_mut(at.grid);
        if let Some(level) = grid.and_then(|g| g.level_mut(at.z)) {
            let pinging = Radar {
                wait: 0,
                pinging: Some(aim),
            };
            level.radars.insert(at.xy(), pinging);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cone_covers_what_is_the_way_it_points() {
        let up = PingAim {
            angle: 0,
            width: 20,
        };
        assert!(up.covers((0, -100)) && up.covers((17, -100)) && up.covers((-17, -100)));
        assert!(!up.covers((19, -100)) && !up.covers((0, 100)) && !up.covers((100, 0)));
        // A quarter turn clockwise: to the right.
        let right = PingAim {
            angle: 16384,
            width: 20,
        };
        assert!(right.covers((100, 5)) && !right.covers((-100, 0)) && !right.covers((0, -100)));
        let half = PingAim {
            angle: 0,
            width: 180,
        };
        assert!(half.covers((1000, -1)) && !half.covers((1000, 1)));
    }
}
