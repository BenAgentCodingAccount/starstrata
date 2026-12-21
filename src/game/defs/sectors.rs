//! The definitions of sectors (`sectors.ron`): what there is to fly to and
//! what it takes ([`crate::game::sector`]).

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::sector::SectorId;

/// The sectors and the rules of transit between them (`sectors.ron`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectorsDef {
    /// Fuel one transit takes from the ship's reactors.
    pub transit_fuel: u32,
    /// Tiles an arriving ship keeps from everything.
    pub clearance: u16,
    /// Every sector, in id order.
    pub sectors: Vec<SectorDef>,
}

/// One sector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectorDef {
    pub name: String,
    /// Its middle, in tiles of its own space.
    pub origin: (i32, i32),
    /// How far from the origin, in tiles, a ship must be to leave it.
    pub exit_distance: u16,
    /// Where an arriving ship's middle goes, if it is clear there.
    pub arrival: (i32, i32),
}

/// The farthest a sector's places lie from its zero point, in tiles.
const FARTHEST: i32 = 100_000;

impl Defs {
    /// The sector `id`, if there is one.
    pub fn sector(&self, id: SectorId) -> Option<&SectorDef> {
        self.sectors.sectors.get(usize::from(id.0))
    }

    /// Every sector with its id, in id order.
    pub fn sector_ids(&self) -> impl Iterator<Item = (SectorId, &SectorDef)> {
        (0..).map(SectorId).zip(&self.sectors.sectors)
    }

    /// Check the sectors: the home sector and the belt are there, each has a
    /// name and a distance to fly, and no place is absurdly far off.
    pub(super) fn validate_sectors(&self) -> Result<(), String> {
        if self.sector(SectorId::ASTEROID_BELT).is_none() {
            return Err("sectors.ron: needs the home sector and the asteroid belt".to_string());
        }
        let near = |(x, y): (i32, i32)| x.abs().max(y.abs()) <= FARTHEST;
        for def in &self.sectors.sectors {
            let ok = !def.name.is_empty()
                && def.exit_distance > 0
                && near(def.origin)
                && near(def.arrival);
            if !ok {
                return Err(format!(
                    "sectors.ron: {:?} needs a name, an exit distance above 0, and its \
                     places within {FARTHEST} tiles",
                    def.name
                ));
            }
        }
        Ok(())
    }
}
