//! Materials (`materials.ron`): other makes of a tile kind that can be
//! built, such as a reinforced window. A tile's material is kept by its
//! `TileMap` ([`crate::game::world::TileMap::material`]); a tile with none
//! is the plain one. See `docs/design/damage-and-materials.md`.
//!
//! What a material changes is read through the `*_of` functions here,
//! which fall back to the kind's own numbers.

use serde::{Deserialize, Serialize};

use super::{Defs, GlassDef, Toughness};
use crate::game::world::TileKind;

/// A material's number (`id` in `materials.ron`), as saves store it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MaterialId(pub u16);

/// One make of a tile kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaterialDef {
    /// Its number.
    pub id: MaterialId,
    /// The tile kind it is a make of, built where that kind's structure is.
    pub of: TileKind,
    /// Shown in the build menu, on sites and in tooltips.
    pub name: String,
    /// `(item id, count)` taken when a site is placed, refunded when it is
    /// cancelled or deconstructed.
    pub cost: Vec<(u16, u16)>,
    /// How hard it is to break. Default: none, it never breaks.
    #[serde(default)]
    pub toughness: Option<Toughness>,
    /// The colour its kind's picture (the frame) is multiplied by. Only
    /// viewports read it. Default: white, unchanged.
    #[serde(default = "white")]
    pub frame: (u8, u8, u8),
    /// Its glass, in place of its kind's. Only viewports read it. Default:
    /// its kind's.
    #[serde(default)]
    pub glass: Option<GlassDef>,
}

fn white() -> (u8, u8, u8) {
    (255, 255, 255)
}

impl Defs {
    /// The material `id`, if defined.
    pub fn material(&self, id: MaterialId) -> Option<&MaterialDef> {
        self.materials.iter().find(|d| d.id == id)
    }

    /// The materials `kind` can be built of, besides the plain one, in
    /// file order.
    pub fn materials_for(&self, kind: TileKind) -> impl Iterator<Item = &MaterialDef> {
        self.materials.iter().filter(move |d| d.of == kind)
    }

    /// The material `id` when it is a make of `kind`: a broken window keeps
    /// the material of the whole one, whose numbers are not its own.
    fn make_of(&self, kind: TileKind, id: Option<MaterialId>) -> Option<&MaterialDef> {
        id.and_then(|id| self.material(id)).filter(|d| d.of == kind)
    }

    /// The name of a `kind` tile made of `material`.
    pub fn tile_name_of(&self, kind: TileKind, material: Option<MaterialId>) -> &str {
        match self.make_of(kind, material) {
            Some(def) => &def.name,
            None => self.tile_name(kind),
        }
    }

    /// The toughness of a `kind` tile made of `material`.
    pub fn toughness_of(&self, kind: TileKind, material: Option<MaterialId>) -> Option<&Toughness> {
        match self.make_of(kind, material) {
            Some(def) => def.toughness.as_ref(),
            None => self.tile(kind).toughness.as_ref(),
        }
    }

    /// The glass of a `kind` tile made of `material`, if it has any.
    pub fn glass_of(&self, kind: TileKind, material: Option<MaterialId>) -> Option<GlassDef> {
        let made = self.make_of(kind, material).and_then(|def| def.glass);
        made.or(self.tile(kind).glass)
    }

    /// What a `kind` tile made of `material` cost to build; nothing for a
    /// kind no structure builds.
    pub fn tile_cost_of(&self, kind: TileKind, material: Option<MaterialId>) -> &[(u16, u16)] {
        match self.make_of(kind, material) {
            Some(def) => &def.cost,
            None => self
                .structure_becoming(kind)
                .map_or(&[], |s| self.structure_cost(s)),
        }
    }

    /// Check `materials.ron`: each number used once, each a make of a kind
    /// some structure builds, costs naming known items, toughness as in
    /// `tiles.ron`.
    pub(super) fn validate_materials(&self) -> Result<(), String> {
        for (i, def) in self.materials.iter().enumerate() {
            let what = format!("materials.ron: {}", def.name);
            if self.materials[..i].iter().any(|d| d.id == def.id) {
                return Err(format!("{what}: id {} is used twice", def.id.0));
            }
            if self.structure_becoming(def.of).is_none() {
                return Err(format!("{what}: no structure builds {:?}", def.of));
            }
            if let Some((id, _)) = def.cost.iter().find(|(id, _)| self.item(*id).is_none()) {
                return Err(format!("{what} costs unknown item {id}"));
            }
            if let Some(toughness) = &def.toughness {
                self.check_toughness(toughness, &what)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The built-in defs with the first material changed by `change`.
    fn check(change: impl FnOnce(&mut MaterialDef)) -> Result<(), String> {
        let mut defs = Defs::builtin().clone();
        change(&mut defs.materials[0]);
        defs.validate_materials()
    }

    #[test]
    fn bad_materials_are_refused() {
        assert!(check(|_| ()).is_ok());
        assert!(check(|m| m.of = TileKind::Space).is_err());
        assert!(check(|m| m.cost = vec![(9999, 1)]).is_err());
        assert!(check(|m| m.toughness.as_mut().unwrap().integrity = 0).is_err());
        let mut defs = Defs::builtin().clone();
        defs.materials.push(defs.materials[0].clone());
        assert!(defs.validate_materials().is_err(), "an id used twice");
    }

    #[test]
    fn a_material_replaces_its_kinds_numbers_and_none_keeps_them() {
        let defs = Defs::builtin();
        let window = TileKind::Window;
        let id = defs.materials_for(window).next().unwrap().id;
        assert_eq!(defs.tile_name_of(window, None), "Window");
        assert_eq!(defs.tile_name_of(window, Some(id)), "Reinforced window");
        assert_eq!(defs.tile_cost_of(window, None), &[(4, 2)]);
        assert_eq!(defs.tile_cost_of(window, Some(id)), &[(4, 4)]);
        let threshold = |m| defs.toughness_of(window, m).unwrap().threshold;
        assert!(threshold(Some(id)) > threshold(None));
        assert_eq!(defs.materials_for(TileKind::Floor).count(), 0);
    }
}
