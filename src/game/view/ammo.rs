//! What is loaded in guns, magazines and power cells, for viewports.

use bevy_ecs::entity::Entity;

use crate::game::defs::GunFeed;
use crate::game::engine::GameEngine;
use crate::game::guns::ammo;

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
    /// The item kind that loads it (`None`: a power cell).
    pub takes: Option<u16>,
    /// Whether what loads it goes in whole (a magazine or cell in a gun).
    pub whole: bool,
}

impl GameEngine {
    /// What is loaded in `item`, when it is a gun, magazine or cell.
    pub(crate) fn ammo_of(&self, item: Entity) -> Option<AmmoView> {
        let w = &self.ecs;
        if let (Some(gun), Some(load)) = (ammo::gun_def(w, item), ammo::gun_load(w, item)) {
            return Some(AmmoView {
                gun: true,
                fed: load.fed,
                holds: ammo::feed_holds(self.defs(), gun),
                chambered: load.chambered,
                takes: Some(gun.feed.item()),
                whole: matches!(gun.feed, GunFeed::Clip { .. }),
            });
        }
        let clip = ammo::clip_def(w, item)?;
        Some(AmmoView {
            gun: false,
            fed: ammo::rounds(w, item),
            holds: clip.holds,
            chambered: false,
            takes: clip.round,
            whole: false,
        })
    }
}
