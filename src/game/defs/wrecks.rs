//! Wrecks: the kinds a broken window or machine stays on its tile as
//! (`wreck` in `tiles.ron`), and what is read of one through the thing it
//! was ([`crate::game::world::Wreck`]). See
//! `docs/design/damage-and-materials.md`.

use super::Defs;
use crate::game::world::{TileKind, TileMap};

impl Defs {
    /// Whether `kind` is what some other kind leaves when it breaks.
    pub fn is_wreck(&self, kind: TileKind) -> bool {
        self.tiles.iter().any(|d| d.wreck == Some(kind))
    }

    /// The name of the tile at `(x, y)`: its kind's, its material's, or
    /// "Broken " and the name of what a wreck was. `None` off the map.
    pub fn tile_name_at(&self, map: &TileMap, x: u16, y: u16) -> Option<String> {
        let kind = map.tile(x, y)?;
        let material = map.material(x, y);
        Some(match map.wreck(x, y) {
            Some(wreck) => {
                let name = self.tile_name_of(wreck.was, material);
                format!("Broken {}", name.to_lowercase())
            }
            None => self.tile_name_of(kind, material).to_string(),
        })
    }

    /// Whether the kind at `(x, y)` stops shots (a door's does even when
    /// it is open). A wreck that does stops only those the whole thing
    /// stopped.
    pub fn stops_shots_at(&self, map: &TileMap, x: u16, y: u16) -> bool {
        let stops = |kind| self.tile(kind).stops_shots;
        map.tile(x, y).is_some_and(stops) && map.wreck(x, y).is_none_or(|w| stops(w.was))
    }

    /// What taking the wreck at `(x, y)` away gives back: the `salvage` of
    /// what it was.
    pub fn salvage_at(&self, map: &TileMap, x: u16, y: u16) -> &[(u16, u16)] {
        map.wreck(x, y)
            .and_then(|w| self.toughness_of(w.was, map.material(x, y)))
            .map_or(&[], |t| &t.salvage)
    }

    /// Check every wreck kind: it belongs to a kind that breaks, and no
    /// structure builds it.
    pub(super) fn validate_wrecks(&self) -> Result<(), String> {
        for def in &self.tiles {
            let Some(wreck) = def.wreck else { continue };
            if def.toughness.is_none() {
                return Err(format!(
                    "tiles.ron: {:?} has a wreck but no toughness",
                    def.kind
                ));
            }
            if self.structure_becoming(wreck).is_some() || self.tile(wreck).toughness.is_some() {
                return Err(format!(
                    "tiles.ron: {wreck:?} is a wreck: nothing builds or breaks it"
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::defs::MaterialId;

    #[test]
    fn a_wreck_is_read_through_what_it_was() {
        let defs = Defs::builtin();
        let mut map = TileMap::new(4, 1);
        let things = [
            (0, TileKind::Window, TileKind::BrokenWindow),
            (1, TileKind::Machine, TileKind::BrokenMachine),
            (2, TileKind::Helm, TileKind::BrokenMachine),
        ];
        for (x, was, wreck) in things {
            assert_eq!(defs.tile(was).wreck, Some(wreck));
            map.set_tile(x, 0, was).unwrap();
            if x == 0 {
                map.set_material(0, 0, Some(MaterialId(1))).unwrap();
            }
            map.wreck_tile(x, 0, wreck).unwrap();
        }
        let name = |x| defs.tile_name_at(&map, x, 0).unwrap();
        let names = [name(0), name(1), name(2), name(3)];
        let want = [
            "Broken reinforced window",
            "Broken machine",
            "Broken helm",
            "Floor",
        ];
        assert_eq!(names, want);
        // A console lets shots by, whole or broken; a broken pane always.
        let stops = [0, 1, 2, 3].map(|x| defs.stops_shots_at(&map, x, 0));
        assert_eq!(stops, [false, true, false, false]);
        assert_eq!(defs.salvage_at(&map, 0, 0), &[(4, 2)]);
        assert!(defs.salvage_at(&map, 3, 0).is_empty());
    }

    #[test]
    fn bad_wrecks_are_refused() {
        let with = |kind, wreck| {
            let mut defs = Defs::builtin().clone();
            let def = defs.tiles.iter_mut().find(|d| d.kind == kind).unwrap();
            def.wreck = Some(wreck);
            defs.validate_wrecks()
        };
        assert!(Defs::builtin().validate_wrecks().is_ok());
        assert!(with(TileKind::Floor, TileKind::BrokenMachine).is_err());
        assert!(with(TileKind::Wall, TileKind::Floor).is_err());
    }
}
