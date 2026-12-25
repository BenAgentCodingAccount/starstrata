//! Telling trays what to grow, between ticks, from their windows.

use super::{Plant, Tray};
use crate::game::world::{Position, TileKind};
use crate::game::GameEngine;

impl GameEngine {
    /// The player's tray at `at` is to grow the crop `sow`, or nothing.
    /// What grows in it already is left until it is picked.
    pub fn sow(&mut self, at: Position, sow: Option<u16>) {
        let sow = sow.filter(|&c| self.defs().crops.crop(c).is_some());
        let grid = self.grids_mut().get_mut(at.grid);
        let grid = grid.filter(|g| g.owner.is_player());
        let Some(level) = grid.and_then(|g| g.level_mut(at.z)) else {
            return;
        };
        if level.tile_map.tile(at.x, at.y) != Some(TileKind::Hydroponics) {
            return;
        }
        let tray = level.trays.entry(at.xy()).or_default();
        if tray.sow != sow {
            tray.sow = sow;
            if tray.plant.is_none() {
                tray.done = 0;
            }
        }
        if *tray == Tray::default() {
            level.trays.remove(&at.xy());
        }
    }

    /// Every tray in the same row or block as the one at `at` is to grow
    /// the same.
    pub fn sow_beside(&mut self, at: Position) {
        let level = self.grids().get(at.grid).and_then(|g| g.level(at.z));
        let Some(level) = level else {
            return;
        };
        let sow = super::tray(level, at.xy()).and_then(|t| t.sow);
        let map = &level.tile_map;
        let is_tray = |(x, y)| map.tile(x, y) == Some(TileKind::Hydroponics);
        let (mut found, mut next) = (vec![at.xy()], 0);
        while let Some(&here) = found.get(next) {
            next += 1;
            for side in crate::game::heading::Heading::ALL {
                let beside = side.step(here.0, here.1).filter(|&b| is_tray(b));
                if let Some(beside) = beside.filter(|b| !found.contains(b)) {
                    found.push(beside);
                }
            }
        }
        for (x, y) in found {
            self.sow(at.with_xy(x, y), sow);
        }
    }
}

/// A plant of the kind `crop`, `permille` of the way to ripe: for scenes.
pub(crate) fn grown(def: &crate::game::defs::CropsDef, crop: u16, permille: u32) -> Option<Plant> {
    let grown = def.crop(crop)?.grow_s * permille / 10;
    Some(Plant {
        grown,
        ..Plant::new(crop)
    })
}
