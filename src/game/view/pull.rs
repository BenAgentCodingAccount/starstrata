//! Read-only view of what a person pulls ([`crate::game::pull`]).

use bevy_ecs::entity::Entity;

use crate::game::engine::GameEngine;
use crate::game::read;
use crate::game::world::{Item, PersistId};

impl GameEngine {
    /// What `who` pulls: its `PersistId` and its name (an item's name, a
    /// crew member's role, else "Someone").
    pub fn pulled_by(&self, who: Entity) -> Option<(u64, String)> {
        let id = crate::game::pull::pulling(&self.ecs, who)?;
        let (thing, _) = read::with::<PersistId>(&self.ecs).find(|(_, p)| p.0 == id)?;
        let name = if let Some(item) = thing.get::<Item>() {
            self.defs().item_name(item.item_type_id).to_string()
        } else {
            use crate::game::routine::CrewRole;
            match thing.get::<crate::game::world::CrewRole>().map(|r| r.0) {
                Some(CrewRole::Engineer) => "Engineer",
                Some(CrewRole::Quartermaster) => "Quartermaster",
                None => "Someone",
            }
            .to_string()
        };
        Some((id, name))
    }
}
