//! Read-only view of what a person pulls ([`crate::game::pull`]).

use bevy_ecs::entity::Entity;

use crate::game::crafting::name_of;
use crate::game::engine::GameEngine;
use crate::game::read;
use crate::game::world::{Item, PersistId};

impl GameEngine {
    /// What `who` pulls: its `PersistId` and its name (an item's or a
    /// person's).
    pub fn pulled_by(&self, who: Entity) -> Option<(u64, String)> {
        let id = crate::game::pull::pulling(&self.ecs, who)?;
        let (thing, _) = read::with::<PersistId>(&self.ecs).find(|(_, p)| p.0 == id)?;
        let name = if let Some(item) = thing.get::<Item>() {
            name_of(&self.ecs, *item)
        } else {
            self.person_name(thing.id())
        };
        Some((id, name))
    }
}
