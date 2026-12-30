//! The veins in an asteroid's rock: which ore each tile of
//! [`TileKind::OreVein`] holds and how much of it. A sparse map, since only
//! asteroids have any; it goes with the tile.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{TileKind, TileMap};

/// How much ore a vein gives a tile ([`crate::game::defs::AsteroidsDef`]).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
pub enum Richness {
    Poor,
    #[default]
    Normal,
    Rich,
}

/// The ore in one tile of a vein.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Vein {
    /// The ore's item kind.
    pub ore: u16,
    pub rich: Richness,
}

/// Every vein of one map.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Veins {
    /// The ore the asteroid is mainly of, which its plain rock is coloured
    /// like.
    pub main: Option<u16>,
    /// The vein on each tile, by `(x, y)`.
    pub tiles: BTreeMap<(u16, u16), Vein>,
    /// The rock the player wants mined, by `(x, y)`.
    pub marked: BTreeSet<(u16, u16)>,
}

impl TileMap {
    /// The vein on `(x, y)`, if there is one.
    pub fn vein(&self, x: u16, y: u16) -> Option<Vein> {
        self.veins.tiles.get(&(x, y)).copied()
    }

    /// Every vein, and what the rock is mainly of.
    pub fn veins(&self) -> &Veins {
        &self.veins
    }

    /// Whether the player wants `(x, y)` mined.
    pub fn is_marked(&self, x: u16, y: u16) -> bool {
        self.veins.marked.contains(&(x, y))
    }

    /// Mark `(x, y)` to be mined, or no longer. That it is rock is the
    /// caller's to check.
    pub fn mark(&mut self, x: u16, y: u16, on: bool) {
        match on {
            true => self.veins.marked.insert((x, y)),
            false => self.veins.marked.remove(&(x, y)),
        };
    }

    /// Take over the veins and marks of a save. An error where one is on
    /// no rock.
    pub fn restore_veins(&mut self, veins: &Veins) -> Result<(), &'static str> {
        let vein = |x, y| self.tile(x, y) == Some(TileKind::OreVein);
        let rock = |x, y| vein(x, y) || self.tile(x, y) == Some(TileKind::AsteroidRock);
        let ok = veins.tiles.keys().all(|&(x, y)| vein(x, y));
        if !ok || !veins.marked.iter().all(|&(x, y)| rock(x, y)) {
            return Err("a vein or a mark is on no rock");
        }
        self.veins.clone_from(veins);
        Ok(())
    }

    /// Say what the rock is mainly of.
    pub fn set_main_ore(&mut self, ore: Option<u16>) {
        self.veins.main = ore;
        self.changed();
    }

    /// Make `(x, y)` a tile of `vein`. An error off the map.
    pub fn set_vein(&mut self, x: u16, y: u16, vein: Vein) -> Result<(), &'static str> {
        self.set_tile(x, y, TileKind::OreVein)?;
        self.veins.tiles.insert((x, y), vein);
        self.changed();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vein_goes_with_its_tile() {
        let mut map = TileMap::filled(2, 1, TileKind::AsteroidRock);
        let vein = Vein {
            ore: 105,
            rich: Richness::Rich,
        };
        map.set_vein(1, 0, vein).unwrap();
        assert_eq!(map.tile(1, 0), Some(TileKind::OreVein));
        assert_eq!((map.vein(0, 0), map.vein(1, 0)), (None, Some(vein)));
        map.mark(1, 0, true);
        map.set_tile(1, 0, TileKind::Space).unwrap();
        assert!(map.veins().tiles.is_empty() && !map.is_marked(1, 0));
        assert!(map.set_vein(5, 5, vein).is_err());
    }
}
