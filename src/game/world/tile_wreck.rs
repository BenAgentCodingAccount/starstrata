//! What a broken thing left on its tile was: a broken window or machine
//! stays where it stood ([`crate::game::defs::TileDef::wreck`]) and
//! remembers what to be repaired to. Sparse; forgotten when the tile
//! changes kind.

use serde::{Deserialize, Serialize};

use super::{Heading, TileKind, TileMap};
use crate::game::building::Layer;

/// What a wreck was before it broke. Its material stays the tile's own
/// ([`TileMap::material`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wreck {
    /// The kind that broke.
    pub was: TileKind,
    /// The way it faced.
    pub heading: Heading,
}

impl TileMap {
    /// What the wreck at `(x, y)` was; `None` when the tile is no wreck.
    pub fn wreck(&self, x: u16, y: u16) -> Option<Wreck> {
        self.wrecks.get(&(x, y)).copied()
    }

    /// Say what the wreck at `(x, y)` was. Checks no rules: the tile should
    /// be of the kind that one leaves.
    pub fn set_wreck(&mut self, x: u16, y: u16, wreck: Wreck) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_wreck out of bounds");
        }
        if self.wrecks.insert((x, y), wreck) != Some(wreck) {
            self.changed();
        }
        Ok(())
    }

    /// Turn the tile at `(x, y)` into `kind`, the wreck of what it is,
    /// which keeps its material.
    pub fn wreck_tile(&mut self, x: u16, y: u16, kind: TileKind) -> Result<(), &'static str> {
        let was = self.tile(x, y).ok_or("wreck_tile out of bounds")?;
        let heading = self.heading(x, y);
        let material = self.material(x, y);
        let made = self.made_top(x, y).cloned();
        let shape = self.shape(x, y);
        self.set_tile(x, y, kind)?;
        self.set_shape(x, y, shape)?;
        self.set_material(x, y, material)?;
        self.set_made((x, y, Layer::Top), made.unwrap_or_default())?;
        self.set_wreck(x, y, Wreck { was, heading })
    }

    /// Every wreck, by `(x, y)`.
    pub fn wrecks(&self) -> &std::collections::BTreeMap<(u16, u16), Wreck> {
        &self.wrecks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::defs::MaterialId;

    #[test]
    fn a_wreck_remembers_what_it_was_until_the_tile_changes() {
        let mut map = TileMap::filled(4, 4, TileKind::Window);
        map.set_material(1, 1, Some(MaterialId(1))).unwrap();
        map.set_heading(1, 1, Heading::E).unwrap();
        map.set_damage(1, 1, 5).unwrap();
        map.wreck_tile(1, 1, TileKind::BrokenWindow).unwrap();
        let was = Wreck {
            was: TileKind::Window,
            heading: Heading::E,
        };
        assert_eq!(map.wreck(1, 1), Some(was));
        assert_eq!(map.material(1, 1), Some(MaterialId(1)));
        assert_eq!((map.damage(1, 1), map.heading(1, 1)), (0, Heading::S));
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        assert!(map.wrecks().is_empty() && map.materials().is_empty());
        assert!(map.wreck_tile(9, 9, TileKind::BrokenWindow).is_err());
    }
}
