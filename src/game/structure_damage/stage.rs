//! How badly damaged a tile looks, for viewports: three stages over the
//! integrity it has lost.

use serde::{Deserialize, Serialize};

use crate::game::defs::Defs;
use crate::game::world::TileMap;

/// A damaged tile's stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DamageStage {
    /// Any damage at all.
    Light,
    /// At least [`MEDIUM_PCT`] percent of its integrity lost.
    Medium,
    /// At least [`HEAVY_PCT`] percent lost.
    Heavy,
}

/// Percent of integrity lost from which damage is medium.
pub const MEDIUM_PCT: u64 = 40;
/// Percent of integrity lost from which damage is heavy.
pub const HEAVY_PCT: u64 = 70;

impl DamageStage {
    /// Every stage, lightest first.
    pub const ALL: [DamageStage; 3] = [Self::Light, Self::Medium, Self::Heavy];

    /// The stage of a tile that lost `lost` of `integrity`; `None` whole.
    pub fn of(lost: u32, integrity: u32) -> Option<Self> {
        let pct = u64::from(lost) * 100 / u64::from(integrity.max(1));
        match (lost, pct) {
            (0, _) => None,
            (_, HEAVY_PCT..) => Some(Self::Heavy),
            (_, MEDIUM_PCT..) => Some(Self::Medium),
            _ => Some(Self::Light),
        }
    }

    /// The stage of the tile at `(x, y)`; `None` when whole or unbreakable.
    pub fn at(defs: &Defs, map: &TileMap, x: u16, y: u16) -> Option<Self> {
        let lost = map.damage(x, y);
        if lost == 0 {
            return None;
        }
        let toughness = defs.toughness_of(map.tile(x, y)?, map.material(x, y))?;
        Self::of(lost, toughness.integrity)
    }

    /// In words, after a thing's name: "Window (badly damaged)".
    pub fn words(self) -> &'static str {
        match self {
            Self::Light => "lightly damaged",
            Self::Medium => "damaged",
            Self::Heavy => "badly damaged",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_pistol_shots_on_a_window_go_light_medium_medium_heavy() {
        use DamageStage::*;
        let stages = [0, 20, 40, 60, 80].map(|lost| DamageStage::of(lost, 100));
        let want = [None, Some(Light), Some(Medium), Some(Medium), Some(Heavy)];
        assert_eq!(stages, want);
        assert_eq!(DamageStage::of(1, 600), Some(Light), "any damage shows");
    }
}
