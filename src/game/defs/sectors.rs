//! The definitions of the system map (`sectors.ron`): what there is to fly
//! to and what it takes ([`crate::game::sector`]).

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::sector::{SectorId, SiteKind, SiteSignature};

/// The least and the most of something, both included.
pub type Span = (u16, u16);

/// The system map and the rules of transit (`sectors.ron`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectorsDef {
    /// Tiles a ship must be clear of every other grid for its drive.
    pub drive_gap: u16,
    /// Tiles an arriving ship keeps from everything.
    pub clearance: u16,
    pub fuel: TransitFuel,
    /// How far from home the map goes, in its units.
    pub radius: u16,
    /// The least between two sites, in map units.
    pub apart: u16,
    /// Percent chance that a second asteroid field is known at the start.
    pub known_percent: u16,
    /// Percent chance that any other site starts as a blip.
    pub blip_percent: u16,
    pub home: HomeDef,
    pub away: ArrivalDef,
    pub first_field: FirstFieldDef,
    /// Ore veins in each asteroid of a field.
    pub richness: Span,
    pub veins: VeinsDef,
    /// What else there is, in the order it is put on the map.
    pub kinds: Vec<SiteKindDef>,
    pub derelict: DerelictDef,
    /// Who waits at a distress beacon.
    pub survivors: SurvivorsDef,
}

/// How good ore is ([`crate::game::mining::vein_grade`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VeinsDef {
    /// The middling grade near home.
    pub grade: u8,
    /// One more for every so many map units away.
    pub one_more_every: u16,
    /// The most one is above or below that.
    pub spread: u8,
    /// How much better a rare ore vein is.
    pub rich: u8,
}

/// The people at a distress beacon ([`crate::game::survivors`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurvivorsDef {
    /// How many.
    pub count: Span,
    /// How hungry they are (`medical.ron` `hunger`).
    pub hunger: u32,
    /// The brute damage one part of each has.
    pub hurt: u32,
    /// How near one of the player's must come, in tiles, seeing them.
    pub reach: u16,
}

/// The fuel of one transit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransitFuel {
    pub base: u32,
    /// For each unit of the map crossed.
    pub per_unit: u32,
}

/// The home site.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomeDef {
    pub name: String,
    pub arrival: (i32, i32),
    pub reach: u16,
}

/// Where ships arrive: their middle, in tiles of the sector's own space,
/// and how far from there a clear place is looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrivalDef {
    pub arrival: (i32, i32),
    pub reach: u16,
}

/// The asteroid field every game has, known from the start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstFieldDef {
    pub name: String,
    pub coords: (i32, i32),
    pub signature: SiteSignature,
    pub richness: u16,
}

/// How the sites of a kind are made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteKindDef {
    pub kind: SiteKind,
    pub count: Span,
    pub names: Vec<String>,
    pub thermal: Span,
    pub em: Span,
    pub radar_rcs: Span,
    /// The chance of one more each minute of a game, in thousandths.
    pub turns_up: u16,
    /// With this many still unexplored, no more turn up.
    pub open: u16,
}

/// What derelicts hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DerelictDef {
    pub raider_percent: u16,
    pub stacks: Span,
    pub loot: Vec<LootDef>,
}

/// One thing a derelict may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootDef {
    pub item: u16,
    pub count: Span,
    pub weight: u16,
}

/// The farthest an arrival lies from a sector's zero point, in tiles.
const FARTHEST: i32 = 100_000;

impl SectorsDef {
    /// Where ships arrive in sector `id`.
    pub fn arrival(&self, id: SectorId) -> ArrivalDef {
        if id == SectorId::HOME {
            ArrivalDef {
                arrival: self.home.arrival,
                reach: self.home.reach,
            }
        } else {
            self.away
        }
    }

    /// What is wrong with it, if anything; `is_item` says which items exist.
    fn fault(&self, is_item: impl Fn(u16) -> bool) -> Option<String> {
        let near = |(x, y): (i32, i32)| x.abs().max(y.abs()) <= FARTHEST;
        if self.home.name.is_empty() || self.first_field.name.is_empty() {
            return Some("home and the first field need names".into());
        }
        if !near(self.home.arrival) || !near(self.away.arrival) {
            return Some(format!("arrivals must be within {FARTHEST} tiles"));
        }
        if self.home.reach == 0 || self.away.reach == 0 {
            return Some("arrivals need a reach above 0".into());
        }
        if self.veins.one_more_every == 0 || self.veins.grade == 0 {
            return Some("veins need a grade and a distance above 0".into());
        }
        let span = |(least, most): Span| least <= most;
        let seen = |s: Span| span(s) && s.1 <= 1000;
        for def in &self.kinds {
            let named = def.names.len() >= usize::from(def.count.1);
            let sees = [def.thermal, def.em, def.radar_rcs].into_iter().all(seen);
            if def.turns_up > 1000 {
                return Some(format!("{:?}: turns_up is 0 to 1000", def.kind));
            }
            if !span(def.count) || !named || !sees || def.kind == SiteKind::Home {
                return Some(format!(
                    "{:?} needs a count, a name for each, and signatures of 0 to 1000",
                    def.kind
                ));
            }
        }
        if self.survivors.count.0 == 0 || !span(self.survivors.count) || self.survivors.reach == 0 {
            return Some("survivors need a count from 1 and a reach".into());
        }
        let loot = &self.derelict.loot;
        let ok = |l: &LootDef| is_item(l.item) && l.count.0 > 0 && span(l.count) && l.weight > 0;
        if !span(self.richness) || !span(self.derelict.stacks) || loot.is_empty() {
            return Some("richness and the derelicts' stacks are (least, most)".into());
        }
        let bad = loot.iter().find(|l| !ok(l))?;
        Some(format!("bad loot: {bad:?}"))
    }
}

impl Defs {
    /// Check the system map's numbers.
    pub(super) fn validate_sectors(&self) -> Result<(), String> {
        let is_item = |id| self.items.iter().any(|i| i.id == id);
        match self.sectors.fault(is_item) {
            Some(why) => Err(format!("sectors.ron: {why}")),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mistakes_in_the_map_are_named() {
        let good = &Defs::builtin().sectors;
        let fault = |edit: &dyn Fn(&mut SectorsDef)| {
            let mut def = good.clone();
            edit(&mut def);
            def.fault(|id| id < 200)
        };
        assert_eq!(fault(&|_| ()), None);
        let named = |f: Option<String>, what: &str| assert!(f.unwrap().contains(what));
        named(fault(&|d| d.kinds[0].names.clear()), "AsteroidField");
        named(fault(&|d| d.kinds[1].em = (5, 2000)), "Derelict");
        named(fault(&|d| d.derelict.loot[0].item = 999), "bad loot");
        named(fault(&|d| d.away.reach = 0), "reach");
    }
}
