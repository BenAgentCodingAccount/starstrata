//! Setting what is on signal wires, between ticks, from its window.

use super::wired::AFRESH;
use super::{obeys, press, Op, Sense, Wired, LAYERS, SENDERS};
use crate::game::world::{Position, TileKind};
use crate::game::GameEngine;

/// One thing to set, or to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetWired {
    /// The layer it goes by; 0 for none.
    Reads(Option<u8>),
    /// The layer it sends on.
    Sends(Option<u8>),
    /// What it compares with.
    Number(i32),
    /// What it sends: a logic box, for yes.
    Gives(i32),
    /// The layer a logic box takes its second number from; `None` for its
    /// own number.
    Second(Option<u8>),
    Sense(Sense),
    Op(Op),
    /// Press a button.
    Press,
}

impl GameEngine {
    /// Set what is on a signal wire at `at`, of the player's.
    pub fn set_wired(&mut self, at: Position, set: SetWired) {
        let defs = self.defs().clone();
        let grid = self.grids_mut().get_mut(at.grid);
        let level = grid
            .filter(|g| g.owner.is_player())
            .and_then(|g| g.level_mut(at.z));
        let Some(level) = level else {
            return;
        };
        let Some(kind) = level.tile_map.tile(at.x, at.y) else {
            return;
        };
        let its = Wired::at(level, at.xy());
        if !SENDERS.contains(&kind) && !obeys(&defs, &level.tile_map, at.xy()) {
            return;
        }
        let most = defs.signals.most;
        match set {
            SetWired::Press => press(&defs, level, at.xy()),
            _ => changed(its, set, kind, most).keep(level, at.xy()),
        }
    }
}

/// `its` with `set` set. A new rule is gone by at once.
fn changed(its: Wired, set: SetWired, kind: TileKind, most: i32) -> Wired {
    let known = |layer: Option<u8>| layer.filter(|&l| l <= LAYERS);
    let mut new = its;
    match set {
        SetWired::Reads(layer) => new.reads = known(layer),
        SetWired::Sends(layer) => new.sends = known(layer),
        SetWired::Number(number) => new.number = number.clamp(-most, most),
        SetWired::Gives(number) => new.more = number.clamp(-most, most) - 1,
        SetWired::Second(layer) => new.second = known(layer).filter(|&l| l > 0),
        SetWired::Sense(sense) => new.sense = sense,
        SetWired::Op(op) => {
            new.op = op;
            new.memory = 0;
        }
        SetWired::Press => {}
    }
    let rule = !SENDERS.contains(&kind);
    if rule && !Op::RULES.contains(&new.op) {
        new.op = its.op;
    }
    if rule {
        new.memory = AFRESH;
    }
    new
}
