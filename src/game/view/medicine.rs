//! Medicine items for viewports: what kind each is and what it holds.

use bevy_ecs::entity::Entity;

use crate::game::defs::MedicineKind;
use crate::game::medical::medicine::{contents, medicine_def};
use crate::game::medical::Reagents;
use crate::game::GameEngine;

/// A medicine item as a viewport sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MedicineView {
    pub kind: MedicineKind,
    /// What it holds now (one pill of a stack).
    pub contents: Reagents,
    /// The most it holds (bottles and syringes; 0 for the others).
    pub capacity: u32,
}

impl MedicineView {
    /// Room left in it (bottles and syringes).
    pub fn room(&self) -> u32 {
        self.capacity.saturating_sub(self.contents.total())
    }
}

impl GameEngine {
    /// Item entity `item` as medicine, if it is.
    pub(crate) fn medicine_of(&self, item: Entity) -> Option<MedicineView> {
        let def = medicine_def(&self.ecs, item)?;
        Some(MedicineView {
            kind: def.kind,
            contents: contents(&self.ecs, item)?,
            capacity: def.capacity,
        })
    }
}
