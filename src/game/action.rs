//! The player's current timed action, as read-only data for the HUD.
//!
//! A timed action is anything the player does over several ticks while
//! standing still: working on a construction site (build or
//! deconstruct), refining, taking clothes off the fallen, or treating (`crate::game::medical::Treating`). [`GameEngine::player_action`](crate::game::GameEngine::player_action)
//! reports the one in progress, if any. A new timed action adds a
//! [`PlayerActionKind`] variant and a branch there, and it gets the HUD
//! progress bar with no renderer change.
//!
//! This is a view computed from the simulation state each time it's asked
//! for. It isn't stored or saved, so it can never disagree with the state it
//! reports on.

use crate::game::construction::Structure;
use crate::game::defs::Host;
use crate::game::defs::MaterialId;
use crate::game::world::{FixtureKind, SubfloorKind, TileKind};

/// What the player's timed action is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerActionKind {
    /// Building `Structure` on a construction site.
    Build(Structure),
    /// Building something of this material on a construction site.
    BuildMaterial(MaterialId),
    /// Building the object (decoration) of this kind.
    BuildObject(u16),
    /// Deconstructing the top layer of a tile, currently of this kind and
    /// material.
    Deconstruct(TileKind, Option<MaterialId>),
    /// Deconstructing the object (decoration) of this kind covering the
    /// site's tile.
    DeconstructObject(u16),
    /// Repairing a thing of this kind and material.
    Repair(TileKind, Option<MaterialId>),
    /// Repairing the faulty object (decoration) of this kind.
    RepairObject(u16),
    /// Changing parts of this machine.
    Refit(Host),
    /// Hanging a wall fixture of this kind.
    Mount(FixtureKind),
    /// Taking down a wall fixture of this kind.
    Unmount(FixtureKind),
    /// Laying a thing of this kind on the subfloor.
    Lay(SubfloorKind),
    /// Taking up the thing of this kind laid on the subfloor.
    TakeUp(SubfloorKind),
    /// Treating with an item of this kind (`items.ron` id): medicine or
    /// wound care.
    Treat(u16),
    /// Taking the item of this kind off someone fallen.
    Loot(u16),
    /// Refining the ore of this kind.
    Refine(u16),
    /// Making what this recipe makes (`fabricator.ron` id).
    Fabricate(u16),
}

/// A timed action in progress: `progress` of `total` ticks done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerAction {
    /// What is being done.
    pub kind: PlayerActionKind,
    /// Ticks of work done so far (`0..=total`).
    pub progress: u16,
    /// Ticks of work the action needs in total (never 0).
    pub total: u16,
}

impl PlayerAction {
    /// Progress as a whole percentage, `0..=100`, rounded down.
    pub fn percent(&self) -> u16 {
        let total = u32::from(self.total.max(1));
        (u32::from(self.progress.min(self.total)) * 100 / total) as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_rounds_down_and_clamps() {
        let mut action = PlayerAction {
            kind: PlayerActionKind::Build(Structure::Wall),
            progress: 13,
            total: 20,
        };
        assert_eq!(action.percent(), 65);
        action.progress = 0;
        assert_eq!(action.percent(), 0);
        action.progress = 20;
        assert_eq!(action.percent(), 100);
        action.progress = 25;
        assert_eq!(action.percent(), 100, "progress past the total clamps");
        action.total = 0;
        assert_eq!(action.percent(), 0, "a zero total doesn't divide by zero");
    }
}
