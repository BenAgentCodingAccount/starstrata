//! The definitions of mining: the mining module's `mining` and a rock's
//! `ores` (`tiles.ron`), and the checks on them.

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::lighting::Light;
use crate::game::world::TileKind;

/// How a mining module works ([`crate::game::mining`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MiningDef {
    /// How far off, in tiles, it reaches rock.
    pub range_tiles: u16,
    /// Ticks it takes to drill one rock tile away, with nobody at the helm.
    pub mine_ticks: u32,
    /// How many of an ore a rock tile gives.
    pub yield_per_cycle: u16,
    /// Percent of its plain speed while someone flies its ship.
    pub helm_pct: u32,
    /// The hull tiles it can be mounted on.
    pub mounts_on: Vec<TileKind>,
}

impl Defs {
    /// How the mining module works.
    pub fn mining(&self) -> &MiningDef {
        self.tile(TileKind::MiningModule)
            .mining
            .as_ref()
            .expect("validate_mining: the mining module's tile has `mining`")
    }

    /// Whether a tile of `kind` holds ore.
    pub fn is_ore_rock(&self, kind: TileKind) -> bool {
        !self.tile(kind).ores.is_empty()
    }

    /// Check the mining module's numbers (on its tile and no other), every
    /// ore and what glows.
    pub(super) fn validate_mining(&self) -> Result<(), String> {
        for def in &self.tiles {
            let works = |m: &MiningDef| {
                (1..=64).contains(&m.range_tiles)
                    && (1..=1_000_000).contains(&m.mine_ticks)
                    && m.yield_per_cycle > 0
                    && (1..=10_000).contains(&m.helm_pct)
                    && !m.mounts_on.is_empty()
            };
            let ok = match &def.mining {
                Some(mining) => def.kind == TileKind::MiningModule && works(mining),
                None => def.kind != TileKind::MiningModule,
            };
            if !ok {
                return Err(format!(
                    "tiles.ron: {}: the mining module's tile, and no other, needs a \
                     mining that reaches, takes time, yields and mounts on something",
                    def.name
                ));
            }
            let bad_ore = |&(id, share): &(u16, u32)| {
                self.item(id).is_none() || !(1..=1_000_000).contains(&share)
            };
            if def.ores.iter().any(bad_ore) {
                return Err(format!(
                    "tiles.ron: {}'s ores need item kinds there are and shares above 0",
                    def.name
                ));
            }
            if def.glow > Light::MAX_LIGHT {
                return Err(format!(
                    "tiles.ron: {} has glow {}, over {}",
                    def.name,
                    def.glow,
                    Light::MAX_LIGHT
                ));
            }
        }
        Ok(())
    }
}
