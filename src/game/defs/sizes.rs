//! Size classes (`sizes.ron`): how big an item is in hand, from tiny to
//! huge, worked out from its mass and volume so the class never disagrees
//! with them. An item may name its class outright (`items.ron` `size`).
//! Handling (how a gun is held, `docs/design/projectiles.md`) defaults
//! from it.

use serde::{Deserialize, Serialize};

use super::Defs;

/// How big an item is, smallest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SizeClass {
    /// Pills, syringes, cards, single rounds.
    Tiny,
    /// Hand tools, bottles, pistols: fits a pocket.
    Small,
    /// Kits, boxes, tanks.
    Normal,
    /// Backpacks, suits, long guns.
    Bulky,
    /// Anything bigger.
    Huge,
}

impl SizeClass {
    /// Every class, smallest first.
    pub const ALL: [SizeClass; 5] = [
        SizeClass::Tiny,
        SizeClass::Small,
        SizeClass::Normal,
        SizeClass::Bulky,
        SizeClass::Huge,
    ];

    /// Its name in lower case, as the inventory shows it.
    pub fn name(self) -> &'static str {
        match self {
            SizeClass::Tiny => "tiny",
            SizeClass::Small => "small",
            SizeClass::Normal => "normal",
            SizeClass::Bulky => "bulky",
            SizeClass::Huge => "huge",
        }
    }
}

/// The largest item of one class.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SizeBand {
    /// The class.
    pub class: SizeClass,
    /// Heaviest one, in grams.
    pub max_mass_g: u32,
    /// Largest one, in millilitres.
    pub max_volume_ml: u32,
}

/// The bands, smallest class first; anything past the last is
/// [`SizeClass::Huge`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SizesDef {
    /// One band per class below `Huge`, in class order.
    pub bands: Vec<SizeBand>,
}

impl SizesDef {
    /// The class of one item of `mass_g` grams and `volume_ml`
    /// millilitres: the smallest band both fit.
    pub fn class_of(&self, mass_g: u32, volume_ml: u32) -> SizeClass {
        self.bands
            .iter()
            .find(|b| mass_g <= b.max_mass_g && volume_ml <= b.max_volume_ml)
            .map_or(SizeClass::Huge, |b| b.class)
    }
}

impl Defs {
    /// How big one item of kind `item` is: its own `size`, or its band by
    /// mass and volume. `None` for an unknown kind.
    pub fn size_class(&self, item: u16) -> Option<SizeClass> {
        let def = self.item(item)?;
        Some(
            def.size
                .unwrap_or_else(|| self.sizes.class_of(def.mass_g, def.volume_ml)),
        )
    }

    /// Check `sizes.ron`: one band per class below `Huge`, in class order,
    /// each larger than the last in both mass and volume.
    pub(super) fn validate_sizes(&self) -> Result<(), String> {
        let classes: Vec<SizeClass> = self.sizes.bands.iter().map(|b| b.class).collect();
        if classes != SizeClass::ALL[..SizeClass::ALL.len() - 1] {
            return Err("sizes.ron: one band per class, Tiny to Bulky, in order".to_string());
        }
        let rising =
            self.sizes.bands.windows(2).all(|w| {
                w[0].max_mass_g < w[1].max_mass_g && w[0].max_volume_ml < w[1].max_volume_ml
            });
        if !rising {
            return Err("sizes.ron: each band must be larger in mass and volume".to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_takes_the_smallest_band_both_its_mass_and_volume_fit() {
        let sizes = &Defs::builtin().sizes;
        assert_eq!(sizes.class_of(5, 2), SizeClass::Tiny);
        // Light but long: its volume decides.
        assert_eq!(sizes.class_of(50, 2_000), SizeClass::Normal);
        // Small but dense: its mass decides.
        assert_eq!(sizes.class_of(3_000, 300), SizeClass::Normal);
        assert_eq!(sizes.class_of(u32::MAX, 1), SizeClass::Huge);
    }

    #[test]
    fn the_game_items_fall_where_expected() {
        let defs = Defs::builtin();
        let class = |name: &str| {
            let id = defs.items.iter().find(|d| d.name == name).unwrap().id;
            defs.size_class(id).unwrap()
        };
        assert_eq!(class("Syringe"), SizeClass::Tiny);
        assert_eq!(class("Welding Tool"), SizeClass::Small);
        assert_eq!(class("First-Aid Kit"), SizeClass::Normal);
        assert_eq!(class("Backpack"), SizeClass::Bulky);
    }

    #[test]
    fn an_item_may_name_its_class() {
        let mut defs = Defs::builtin().clone();
        let id = defs.items[0].id;
        defs.items[0].size = Some(SizeClass::Huge);
        assert_eq!(defs.size_class(id), Some(SizeClass::Huge));
    }

    #[test]
    fn bands_out_of_order_are_refused() {
        let mut defs = Defs::builtin().clone();
        defs.sizes.bands.swap(0, 1);
        assert!(defs.validate_sizes().is_err());
        let mut defs = Defs::builtin().clone();
        defs.sizes.bands[1].max_mass_g = 1;
        assert!(defs.validate_sizes().is_err());
    }
}
