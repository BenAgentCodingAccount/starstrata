//! Orders for people nobody possesses: go there, build this, fetch that.
//!
//! An order ([`PawnOrder`]) is a whole job; a
//! [`PlayerCommand`](crate::game::world::PlayerCommand) is one tick's act.
//! `crew_plan_system` turns the first of each person's [`OrderQueue`] into a
//! path, which `crew_move_system` walks, and then into commands for the
//! next tick ([`carry_out`]), so orders obey every rule the player's own
//! commands do. Orders come before the routine, bleeding included; once the
//! last is done the person stays put for a moment ([`GraceWait`]) and then
//! goes back to it. While they are possessed or down, their orders wait.
//!
//! Someone let go of while working on a site or treating someone finishes
//! that first, with the same wait after it. An order given in place of the
//! others ([`crate::game::GameEngine::order_now`]) breaks it off.
//!
//! Given by [`crate::game::GameEngine::order`] (`engine/pawn_orders.rs`).

mod attack;
mod carry_out;
pub(crate) mod item_use;
mod select;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;

use bevy_ecs::component::Component;
use serde::{Deserialize, Serialize};

use crate::game::construction::SiteAction;
use crate::game::remains::Deed;
use crate::game::world::Position;

pub(crate) use attack::target_of;
pub use carry_out::can_do;
pub(crate) use carry_out::{
    at_stand, beside, can_stand, carry_out, least_steps, path_ends, path_to, run, shortest_path,
    stands, steps_to, Holder,
};
pub use item_use::{use_of, ItemUse};
pub use select::{closest_first, pick_closest_healthy, spread};

/// How long someone stays put after their last order, in ticks (1.5 s).
pub const GRACE_TICKS: u16 = 15;

/// One job for one person. Items are named by `PersistId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PawnOrder {
    /// Go and stand at a tile.
    Move(Position),
    /// Do `action` at a tile from beside it, with materials they carry. A
    /// site already there for it is worked on.
    Build { action: SiteAction, at: Position },
    /// Take down the top thing at a tile: one layer, however many there are.
    Deconstruct(Position),
    /// Mend what is damaged at a tile, as it is when they get there.
    Repair(Position),
    /// Fetch the item `item`, lying at `from` or inside a container there.
    PickUp { item: u64, from: Position },
    /// Put the carried `item` down at `at`, or into the storage unit there.
    Drop { item: u64, at: Position },
    /// Take away the site at a tile, from beside it, getting back what was
    /// spent on it.
    CancelSite(Position),
    /// Load the fuelled object at `at` (the reactor) with the carried
    /// `item`, from beside it.
    Refuel { item: u64, at: Position },
    /// Load the refinery at `at` with the carried `item`, if any, and work
    /// at it until its ore is done, from its front.
    Refine { item: Option<u64>, at: Position },
    /// The same at the fabricator at `at`.
    Fabricate { item: Option<u64>, at: Position },
    /// Put the carried `item` into the machine at `at` that is kept stocked
    /// with it ([`crate::game::stocking`]).
    Stock { item: u64, at: Position },
    /// Work at the sensor console there.
    ManSensors(Position),
    /// See to the crops in the tray there.
    Farm(Position),
    /// Go after the enemy `who`, first seen at `at`, and shoot them until
    /// they are down.
    Attack { who: u64, at: Position },
    /// Take the item `item`, or everything, off the fallen person `who`
    /// lying at `at` ([`crate::game::looting`]).
    Loot {
        who: u64,
        item: Option<u64>,
        at: Position,
    },
    /// Do `deed` with the dead `body` lying at `at`
    /// ([`crate::game::remains`]).
    Body { body: u64, deed: Deed, at: Position },
    /// Go to a tile and stay there, shooting at what comes in sight, until
    /// ordered otherwise.
    Hold(Position),
    /// Put `count` of the `item` fetched at `from` down at `at`, from beside
    /// it, or into the storage unit there; and go back for what is left of
    /// it. When it went onto a stack of its `kind` they have, that many of
    /// those.
    Bring {
        item: u64,
        kind: u16,
        count: u16,
        from: Position,
        at: Position,
    },
    /// Eat the `item` of kind `kind` fetched at `at`, put it on, or treat
    /// themself with it ([`use_of`]).
    Use { item: u64, kind: u16, at: Position },
    /// Break through the shut tile at `at` with a charge or a cutter they
    /// carry ([`crate::game::breach`]).
    Breach { at: Position },
    /// Take the helm there and stay at it, for the player to fly by
    /// ([`crate::game::controls`]).
    Fly(Position),
}

impl PawnOrder {
    /// The tile it is about.
    pub fn at(&self) -> Position {
        match *self {
            Self::Move(at)
            | Self::Build { at, .. }
            | Self::Deconstruct(at)
            | Self::Repair(at)
            | Self::PickUp { from: at, .. }
            | Self::Drop { at, .. }
            | Self::Bring { at, .. }
            | Self::Use { at, .. }
            | Self::Breach { at }
            | Self::CancelSite(at)
            | Self::ManSensors(at)
            | Self::Farm(at)
            | Self::Hold(at)
            | Self::Fly(at)
            | Self::Attack { at, .. }
            | Self::Loot { at, .. }
            | Self::Body { at, .. }
            | Self::Refuel { at, .. }
            | Self::Refine { at, .. }
            | Self::Stock { at, .. }
            | Self::Fabricate { at, .. } => at,
        }
    }
}

/// What someone is to do, first to last. Gone once it is empty. Saved.
#[derive(Component, Debug, Clone, PartialEq, Eq, Default)]
pub struct OrderQueue {
    pub orders: VecDeque<PawnOrder>,
    /// The first order's commands were given: it is over once they no
    /// longer work on its site. Without this a finished deconstruct would
    /// look like one not begun, and take the next layer too.
    pub acted: bool,
}

impl OrderQueue {
    /// Just this one, not begun.
    pub(crate) fn of(order: PawnOrder) -> Self {
        Self {
            orders: VecDeque::from([order]),
            acted: false,
        }
    }
}

/// Ticks left to stay put after the last order, or after what they were let
/// go of in the middle of. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraceWait(pub u16);
