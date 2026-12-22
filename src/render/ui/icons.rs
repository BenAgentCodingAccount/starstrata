//! Each kind of item's picture ([`ItemIcons`]), for windows that list
//! kinds.

use std::collections::HashMap;

use crate::game::defs::Defs;
use crate::game::view::ThingKind;
use crate::render::snapshot::SpriteId;

/// The sprite of every kind of item that has a picture. Looked up, never
/// iterated.
#[derive(Debug, Clone, Default)]
pub struct ItemIcons(HashMap<u16, SpriteId>);

impl ItemIcons {
    pub fn of(defs: &Defs) -> Self {
        let sprites = crate::render::sprite_registry::SpriteRegistry::new(defs);
        let drawn = defs.items.iter().filter(|d| !d.sprite.is_empty());
        let icon = |id: u16| Some((id, sprites.id(ThingKind::Item(id))?));
        Self(drawn.filter_map(|d| icon(d.id)).collect())
    }

    pub fn get(&self, item: u16) -> Option<SpriteId> {
        self.0.get(&item).copied()
    }
}
