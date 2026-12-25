//! Setting what works on pipes, between ticks, from their windows.

use super::{is_fitting, Fitting, LAYERS};
use crate::game::atmosphere::Gas;
use crate::game::world::Position;
use crate::game::GameEngine;

/// One thing to set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetFitting {
    /// The layer it joins behind it (a tank: all round).
    From(Option<u8>),
    /// The layer it joins ahead.
    To(Option<u8>),
    /// What it fills to, in kilopascals.
    Kpa(u32),
    /// The one gas it moves; `None` for all.
    Gas(Option<Gas>),
}

impl GameEngine {
    /// Set the player's pump, valve or tank at `at`.
    pub fn set_fitting(&mut self, at: Position, set: SetFitting) {
        let def = self.defs().pipes.clone();
        let grid = self.grids_mut().get_mut(at.grid);
        let Some(grid) = grid.filter(|g| g.owner.is_player()) else {
            return;
        };
        let Some(level) = grid.level_mut(at.z) else {
            return;
        };
        let kind = level.tile_map.tile(at.x, at.y).filter(|&k| is_fitting(k));
        let Some(kind) = kind else {
            return;
        };
        let known = |layer: Option<u8>| layer.filter(|l| LAYERS.contains(l));
        let mut its = Fitting::at(level, &def, at.xy());
        match set {
            SetFitting::From(layer) => its.from = known(layer),
            SetFitting::To(layer) => its.to = known(layer),
            SetFitting::Kpa(kpa) => its.kpa = kpa.min(def.most_kpa),
            SetFitting::Gas(gas) => its.gas = gas,
        }
        level.fittings.insert(at.xy(), its);
        if its == Fitting::new(&def, kind) {
            level.fittings.remove(&at.xy());
        }
        grid.pipes.look_again();
    }
}
