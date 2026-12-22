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
    /// Tiles a ship must be clear of every other grid for its drive.
    #[serde(default = "drive_gap")]
    pub drive_gap: u16,
    /// Tiles an arriving ship keeps from everything.
    pub clearance: u16,
    /// Every sector, in id order.
    pub sectors: Vec<SectorDef>,
}

/// One sector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectorDef {
    pub name: String,
    /// Where an arriving ship's middle goes, if it is clear there, in tiles
    /// of its own space.
    pub arrival: (i32, i32),
    /// How far from there, in tiles, a clear place is looked for.
    #[serde(alias = "exit_distance")]
    pub arrival_reach: u16,
}

/// The gap of a save from before there was one.
fn drive_gap() -> u16 {
    20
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
    /// name and a reach, and no place is absurdly far off.
    pub(super) fn validate_sectors(&self) -> Result<(), String> {
        if self.sector(SectorId::ASTEROID_BELT).is_none() {
            return Err("sectors.ron: needs the home sector and the asteroid belt".to_string());
        }
        let near = |(x, y): (i32, i32)| x.abs().max(y.abs()) <= FARTHEST;
        for def in &self.sectors.sectors {
            let ok = !def.name.is_empty() && def.arrival_reach > 0 && near(def.arrival);
            if !ok {
                return Err(format!(
                    "sectors.ron: {:?} needs a name, an arrival reach above 0, and its \
                     arrival within {FARTHEST} tiles",
                    def.name
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sectors_of_an_older_save_get_the_gap() {
        let old = r#"(transit_fuel: 5, clearance: 3, sectors: [(name: "Home",
            origin: (76, 90), exit_distance: 100, arrival: (138, 60))])"#;
        let read: SectorsDef = ron::from_str(old).expect("reads");
        assert_eq!(read.drive_gap, 20);
        assert_eq!(read.sectors[0].arrival_reach, 100);
        assert_eq!(read.sectors[0].arrival, (138, 60));
    }
}
