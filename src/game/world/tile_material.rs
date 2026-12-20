//! What a tile is made of, when it is not the plain make of its kind
//! (`materials.ron`, [`crate::game::defs::MaterialDef`]): a sparse map,
//! since most tiles are plain. A tile that changes kind is plain again.

use super::TileMap;
use crate::game::defs::MaterialId;

impl TileMap {
    /// The material of the tile at `(x, y)`; `None` when it is plain.
    pub fn material(&self, x: u16, y: u16) -> Option<MaterialId> {
        self.materials.get(&(x, y)).copied()
    }

    /// Make the tile at `(x, y)` of `material`, or plain (`None`). Checks
    /// no rules: a material fits only the kind it is `of`.
    pub fn set_material(
        &mut self,
        x: u16,
        y: u16,
        material: Option<MaterialId>,
    ) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_material out of bounds");
        }
        let old = match material {
            Some(id) => self.materials.insert((x, y), id),
            None => self.materials.remove(&(x, y)),
        };
        if old != material {
            self.changed();
        }
        Ok(())
    }

    /// Every tile that is not plain, by `(x, y)`.
    pub fn materials(&self) -> &std::collections::BTreeMap<(u16, u16), MaterialId> {
        &self.materials
    }
}

#[cfg(test)]
mod tests {
    use crate::game::defs::MaterialId;
    use crate::game::world::{TileKind, TileMap};

    #[test]
    fn a_material_stays_with_the_tile_until_it_changes_kind() {
        let mut map = TileMap::filled(4, 4, TileKind::Window);
        let before = map.generation();
        map.set_material(1, 1, Some(MaterialId(1))).unwrap();
        assert!(map.generation() > before, "consumers see the change");
        assert_eq!(map.material(1, 1), Some(MaterialId(1)));
        assert_eq!(map.material(2, 1), None);
        map.set_tile(1, 1, TileKind::Window).unwrap();
        assert_eq!(map.material(1, 1), Some(MaterialId(1)));
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        assert!(map.materials().is_empty());
        assert!(map.set_material(9, 9, None).is_err());
    }
}
