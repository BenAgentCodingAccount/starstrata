//! What each thing built on a tile was made of
//! ([`crate::game::building::MadeOf`]), by place and layer: a sparse map,
//! since most is plain. It goes with the thing.

use std::collections::BTreeMap;

use super::{TileKind, TileMap};
use crate::game::building::{Layer, MadeOf};

/// `(x, y, layer)`.
pub type MadeAt = (u16, u16, Layer);

impl TileMap {
    /// What the `layer` at `(x, y)` is made of; `None` when it is plain.
    pub fn made(&self, x: u16, y: u16, layer: Layer) -> Option<&MadeOf> {
        self.made.get(&(x, y, layer))
    }

    /// What the top of the tile at `(x, y)` is made of.
    pub fn made_top(&self, x: u16, y: u16) -> Option<&MadeOf> {
        // Most maps have none at all.
        if self.made.is_empty() {
            return None;
        }
        self.made(x, y, Layer::of(self.tile(x, y)?)?)
    }

    /// Say what the `layer` at `(x, y)` is made of. Checks no rules: it
    /// should be there.
    pub fn set_made(&mut self, (x, y, layer): MadeAt, made: MadeOf) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_made out of bounds");
        }
        let old = match made.is_plain() {
            true => self.made.remove(&(x, y, layer)),
            false => self.made.insert((x, y, layer), made),
        };
        if old.as_ref() != self.made.get(&(x, y, layer)) {
            self.changed();
        }
        Ok(())
    }

    /// All that is not plain.
    pub fn all_made(&self) -> &BTreeMap<MadeAt, MadeOf> {
        &self.made
    }

    /// The tile at `(x, y)` became `kind`: what is no longer there is
    /// forgotten.
    pub(super) fn forget_made(&mut self, x: u16, y: u16, kind: TileKind) {
        if self.made.is_empty() {
            return;
        }
        let gone: &[Layer] = match Layer::of(kind) {
            None => &[Layer::Subfloor, Layer::Floor, Layer::Top],
            Some(Layer::Subfloor) => &[Layer::Floor, Layer::Top],
            _ => &[Layer::Top],
        };
        for &layer in gone {
            self.made.remove(&(x, y, layer));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::crafting::ItemVariants;
    use crate::game::defs::Defs;

    fn titanium() -> MadeOf {
        MadeOf::new(Defs::builtin(), &ItemVariants::default(), [(4, 99.into())])
    }

    #[test]
    fn what_is_built_on_leaves_what_is_under_it_as_it_was() {
        let mut map = TileMap::filled(4, 4, TileKind::Floor);
        map.set_made((1, 1, Layer::Floor), titanium()).unwrap();
        map.set_tile(1, 1, TileKind::Wall).unwrap();
        assert_eq!(map.made_top(1, 1), None);
        map.set_made((1, 1, Layer::Top), titanium()).unwrap();
        assert_eq!(map.made_top(1, 1), Some(&titanium()));
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        assert_eq!(map.all_made().len(), 1, "the wall is gone");
        assert_eq!(map.made_top(1, 1), Some(&titanium()));
        map.set_tile(1, 1, TileKind::Space).unwrap();
        assert!(map.all_made().is_empty());
    }

    #[test]
    fn plain_things_take_no_room() {
        let mut map = TileMap::filled(4, 4, TileKind::Wall);
        let plain = MadeOf::new(Defs::builtin(), &ItemVariants::default(), [(4, 4.into())]);
        map.set_made((1, 1, Layer::Top), titanium()).unwrap();
        let before = map.generation();
        map.set_made((1, 1, Layer::Top), plain).unwrap();
        assert!(map.all_made().is_empty() && map.generation() > before);
        assert!(map.set_made((9, 9, Layer::Top), titanium()).is_err());
    }
}
