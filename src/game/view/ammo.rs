//! Guns for viewports: what is loaded in guns, magazines and power cells,
//! and how the one in the active hand is held.

use bevy_ecs::entity::Entity;

use crate::game::defs::GunFeed;
use crate::game::engine::GameEngine;
use crate::game::guns::ammo;
use crate::game::guns::stance::{gun_in_hand, spread, Stance};
use crate::game::guns::trace::{ShotTrace, ShotTraces};

/// A gun, magazine or power cell as a viewport sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmmoView {
    /// Whether it is a gun (else a magazine or a cell).
    pub gun: bool,
    /// The rounds (or shots) in it, the chamber's not counted; `None` for
    /// a gun with no magazine or cell in it.
    pub fed: Option<u32>,
    /// The most it holds.
    pub holds: u32,
    /// Whether a gun has a round in its chamber.
    pub chambered: bool,
    /// The item kind that loads it (`None`: a power cell, or a gun that
    /// charges itself).
    pub takes: Option<u16>,
    /// Whether what loads it goes in whole (a magazine or cell in a gun).
    pub whole: bool,
}

/// The gun in someone's active hand as a viewport sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StanceView {
    /// The gun's `PersistId`.
    pub gun: u64,
    /// Held in both hands.
    pub wielded: bool,
    /// Nothing holds it up now (being raised, just fired).
    pub ready: bool,
    /// There is something in it to shoot.
    pub loaded: bool,
    /// It is a cutter: it goes on for as long as the button is held.
    pub cutter: bool,
    /// How far off the aim a shot may go to either side, in hundredths of
    /// a degree.
    pub spread: u32,
}

impl GameEngine {
    /// How `who` holds the gun in their active hand, if there is one.
    pub fn stance_of(&self, who: Entity) -> Option<StanceView> {
        let stance = self.ecs.get::<Stance>(who)?;
        let gun = gun_in_hand(&self.ecs, who)?;
        Some(StanceView {
            gun: stance.gun,
            wielded: stance.wielded,
            ready: stance.wait == 0,
            loaded: ammo::can_shoot(&self.ecs, gun),
            cutter: crate::game::breach::cut::is_cutter(&self.ecs, gun),
            spread: spread(&self.ecs, who)?,
        })
    }

    /// What every shot did in the last tick.
    pub fn shot_traces(&self) -> &[ShotTrace] {
        let traces = self.ecs.get_resource::<ShotTraces>();
        traces.map_or(&[], |t| &t.0)
    }

    /// What is loaded in `item`, when it is a gun, magazine or cell.
    pub(crate) fn ammo_of(&self, item: Entity) -> Option<AmmoView> {
        let w = &self.ecs;
        if let (Some(gun), Some(load)) = (ammo::gun_def(w, item), ammo::gun_load(w, item)) {
            return Some(AmmoView {
                gun: true,
                fed: load.fed,
                holds: ammo::gun_holds(w, item)?,
                chambered: load.chambered,
                takes: gun.feed.item(),
                whole: matches!(gun.feed, GunFeed::Clip { .. }),
            });
        }
        let clip = ammo::clip_def(w, item)?;
        Some(AmmoView {
            gun: false,
            fed: ammo::rounds(w, item),
            holds: ammo::clip_holds(w, item)?,
            chambered: false,
            takes: clip.round,
            whole: false,
        })
    }
}
