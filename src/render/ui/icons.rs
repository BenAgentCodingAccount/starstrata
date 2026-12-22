//! Each kind of item's picture and what it is ([`ItemIcons`]), for windows
//! that list kinds.

use std::collections::HashMap;

use crate::game::defs::Defs;
use crate::game::view::{ResourceGroup, ThingKind};
use crate::render::snapshot::SpriteId;
use crate::render::ui::widgets::{Ink, Rich};

/// The sprite of every kind of item that has a picture, and what every
/// kind is. Looked up, never iterated.
#[derive(Debug, Clone, Default)]
pub struct ItemIcons {
    sprites: HashMap<u16, SpriteId>,
    inks: HashMap<u16, Ink>,
}

impl ItemIcons {
    pub fn of(defs: &Defs) -> Self {
        let sprites = crate::render::sprite_registry::SpriteRegistry::new(defs);
        let drawn = defs.items.iter().filter(|d| !d.sprite.is_empty());
        let icon = |id: u16| Some((id, sprites.id(ThingKind::Item(id))?));
        let ink = |id: u16| (id, Ink::of_item(defs, id));
        Self {
            sprites: drawn.filter_map(|d| icon(d.id)).collect(),
            inks: defs.items.iter().map(|d| ink(d.id)).collect(),
        }
    }

    pub fn get(&self, item: u16) -> Option<SpriteId> {
        self.sprites.get(&item).copied()
    }

    /// [`Self::named`], but plain if that is what its whole group is: in a
    /// list of one group only what differs stands out (ore, in Materials).
    pub fn named_in(&self, group: ResourceGroup, item: u16, name: &str) -> Rich {
        let usual = self.inks.get(&item) == Some(&Ink::of_group(group, false));
        match usual {
            true => name.into(),
            false => self.named(item, name),
        }
    }

    /// `name`, the name of item kind `item`, marked as what it is.
    pub fn named(&self, item: u16, name: &str) -> Rich {
        match self.inks.get(&item) {
            Some(&ink) => Rich::inked(name, ink),
            None => name.into(),
        }
    }
}
