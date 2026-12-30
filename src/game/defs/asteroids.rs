//! What asteroids are like: their size and shape, their veins and how much
//! ore those give (`asteroids` in `sectors.ron`). Made by
//! [`crate::game::sector::belt`], mined by [`crate::game::mining`].

use serde::{Deserialize, Serialize};

use super::Span;
use crate::game::world::Richness;

/// The numbers: see `sectors.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AsteroidsDef {
    pub count: u16,
    pub ring: Span,
    pub tiles: Span,
    pub body: Span,
    pub lumps: u16,
    pub lump: Span,
    pub bites: u16,
    pub bite: Span,
    pub main: Span,
    pub main_veins: u16,
    pub rock_gives: u16,
    pub gives: GivesDef,
    pub poor_percent: u16,
    pub rich_percent: u16,
    pub richer_percent: u16,
    pub pieces: Span,
    pub more_pieces: u16,
    pub veins: Vec<VeinDef>,
}

/// How many pieces a tile of a vein gives, by how rich it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GivesDef {
    pub poor: u16,
    pub normal: u16,
    pub rich: u16,
}

/// The veins of one ore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VeinDef {
    pub ore: u16,
    /// What a vein of it is called: "iron".
    pub name: String,
    pub main_weight: u16,
    #[serde(default)]
    pub far_weight: u16,
    pub tiles: Span,
    pub color: (u8, u8, u8),
    pub grain: Grain,
}

/// The picture laid over a vein's rock, in its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grain {
    Nuggets,
    Streaks,
    Crystals,
    Flakes,
}

impl Grain {
    pub const ALL: [Grain; 4] = [
        Grain::Nuggets,
        Grain::Streaks,
        Grain::Crystals,
        Grain::Flakes,
    ];
}

impl GivesDef {
    /// Pieces a tile as `rich` gives.
    pub fn of(self, rich: Richness) -> u16 {
        match rich {
            Richness::Poor => self.poor,
            Richness::Normal => self.normal,
            Richness::Rich => self.rich,
        }
    }
}

impl AsteroidsDef {
    /// The vein of `ore`, if there are any.
    pub fn vein(&self, ore: u16) -> Option<&VeinDef> {
        self.veins.iter().find(|v| v.ore == ore)
    }

    /// The most pieces an asteroid of a field this `rich` holds.
    pub fn most(&self, rich: u16) -> u32 {
        u32::from(self.pieces.1) + u32::from(self.more_pieces) * u32::from(rich)
    }

    /// What is wrong with it, if anything.
    pub(super) fn fault(&self, is_item: impl Fn(u16) -> bool) -> Option<String> {
        let span = |(least, most): Span| 0 < least && least <= most;
        let spans = [self.ring, self.tiles, self.body, self.lump, self.bite];
        let spans = spans.into_iter().chain([self.main, self.pieces]);
        if self.count == 0 || self.main_veins == 0 || !spans.into_iter().all(span) {
            return Some("asteroids need a count and sizes (least, most) above 0".into());
        }
        let GivesDef { poor, normal, rich } = self.gives;
        if self.rock_gives == 0 || poor == 0 || poor > normal || normal > rich {
            return Some("a richer vein gives more, and rock something".into());
        }
        let bad = |v: &&VeinDef| !is_item(v.ore) || !span(v.tiles) || v.name.is_empty();
        if let Some(bad) = self.veins.iter().find(bad) {
            return Some(format!("bad vein: {bad:?}"));
        }
        if self.veins.iter().all(|v| v.main_weight == 0) {
            return Some("some vein needs a main_weight".into());
        }
        let most: u32 = self.veins.iter().map(|v| u32::from(v.tiles.1)).sum();
        (most + u32::from(self.main.1) > u32::from(self.tiles.0))
            .then(|| "the veins may need more tiles than an asteroid has".into())
    }
}
