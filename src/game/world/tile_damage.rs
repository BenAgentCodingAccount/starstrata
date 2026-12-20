//! Damage a tile has taken: integrity it has lost, kept per tile while
//! the tile stays its kind (a sparse map: most tiles are whole). The rule
//! that adds to it is [`crate::game::structure_damage`].

use super::TileMap;

impl TileMap {
    /// Integrity the tile at `(x, y)` has lost (0 when whole).
    pub fn damage(&self, x: u16, y: u16) -> u32 {
        self.damage.get(&(x, y)).copied().unwrap_or(0)
    }

    /// Set the integrity the tile at `(x, y)` has lost; 0 clears it.
    pub fn set_damage(&mut self, x: u16, y: u16, lost: u32) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_damage out of bounds");
        }
        if lost == 0 {
            self.damage.remove(&(x, y));
        } else {
            self.damage.insert((x, y), lost);
        }
        Ok(())
    }

    /// Every damaged tile, by `(x, y)`.
    pub fn damaged(&self) -> &std::collections::BTreeMap<(u16, u16), u32> {
        &self.damage
    }
}

#[cfg(test)]
mod tests {
    use crate::game::world::{TileKind, TileMap};

    #[test]
    fn damage_stays_with_the_tile_until_it_changes_kind() {
        let mut map = TileMap::filled(4, 4, TileKind::Wall);
        map.set_damage(1, 1, 30).unwrap();
        assert_eq!(map.damage(1, 1), 30);
        assert_eq!(map.damage(2, 1), 0);
        // The same kind again keeps it; a new kind starts whole.
        map.set_tile(1, 1, TileKind::Wall).unwrap();
        assert_eq!(map.damage(1, 1), 30);
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        assert_eq!(map.damage(1, 1), 0);
        assert!(map.damaged().is_empty());
        assert!(map.set_damage(9, 9, 1).is_err());
    }
}
