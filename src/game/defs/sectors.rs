//! The definitions of the system map (`sectors.ron`): what there is to fly
//! to and what it takes ([`crate::game::sector`]).

use serde::{Deserialize, Serialize};

use super::{AsteroidsDef, Defs};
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
    pub trip: TripDef,
    /// The sun, the planets and the moons.
    pub system: SystemDef,
    /// How far from home what counts as round it is, in map units.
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
    /// How rich a field is, and how far from home, in map units, one is
    /// richer by one.
    pub richness: Span,
    pub richer_every: u16,
    pub asteroids: AsteroidsDef,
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
    /// One more for every so many ticks of flight from home.
    pub one_more_every: u16,
    /// The most one is above or below that.
    pub spread: u8,
    /// How much better a rich vein is.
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

/// What going from one site to another takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TripDef {
    /// Ticks for the root of each map unit crossed ([`SectorMap::trip`]).
    ///
    /// [`SectorMap::trip`]: crate::game::sector::SectorMap::trip
    pub pace: u16,
    /// Fuel for any trip.
    pub fuel: u32,
    /// And for each tick of it.
    pub fuel_per_tick: u32,
}

/// The bodies of the system and how many sites are by them
/// ([`crate::game::sector::bodies`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemDef {
    pub sun_size: u16,
    pub sun_names: Vec<String>,
    pub planet_names: Vec<String>,
    pub moon_names: Vec<String>,
    /// The planets, from the sun outwards.
    pub planets: Vec<PlanetDef>,
    /// How many of the outermost a system may be without.
    pub may_lack: u16,
    /// Which of them is the home planet, counted from 0.
    pub home: u16,
    /// How far out its moons are at most planets, nearest first.
    pub moon_orbits: Vec<u16>,
    /// The least and most a moon's radius is.
    pub moon_size: Span,
    /// The home moon: its radius, and where it is.
    pub home_moon: (u16, (i32, i32)),
    /// Which of `moon_orbits` it has.
    pub home_moon_orbit: u16,
    pub belts: Vec<BeltDef>,
    /// How far in and out of its middle a belt's sites lie.
    pub belt_width: u16,
    /// How far from the ground of a body its sites lie.
    pub out: Span,
    /// How many sites are along a belt, by a planet, by a moon, and by
    /// another moon of the home planet.
    pub along_belt: Span,
    pub by_planet: Span,
    pub by_moon: Span,
    pub by_near_moon: Span,
}

/// One planet, in map units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanetDef {
    /// How far from the sun.
    pub orbit: u32,
    /// Its radius.
    pub size: u16,
    /// Whether it is of gas.
    #[serde(default)]
    pub giant: bool,
    /// How many moons it has; the home moon is one more.
    pub moons: Span,
}

/// An asteroid belt round the sun.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeltDef {
    pub name: String,
    pub orbit: u32,
}

impl SystemDef {
    /// What is wrong with it, if anything.
    fn fault(&self) -> Option<&'static str> {
        let span = |(least, most): Span| least <= most;
        let planets = self.planets.len();
        let moons: usize = self.planets.iter().map(|p| usize::from(p.moons.1)).sum();
        let home = usize::from(self.home);
        // Each planet's moons need rings, the home moon's not among them.
        let rings = self.planets.iter().enumerate().all(|(i, p)| {
            span(p.moons)
                && usize::from(p.moons.1) + usize::from(i == home) <= self.moon_orbits.len()
        });
        let counts = [
            self.along_belt,
            self.by_planet,
            self.by_moon,
            self.by_near_moon,
        ];
        if self.sun_names.is_empty() || self.planet_names.len() < planets {
            return Some("the sun and each planet need a name to pick");
        }
        if self.moon_names.len() <= moons {
            return Some("each moon needs a name to pick");
        }
        if home + usize::from(self.may_lack) >= planets {
            return Some("the home planet must always be there");
        }
        if !rings || usize::from(self.home_moon_orbit) >= self.moon_orbits.len() {
            return Some("each moon of a planet needs one of moon_orbits");
        }
        let out = self.belts.iter().all(|b| b.orbit > self.belt_width.into());
        let ok = counts
            .into_iter()
            .chain([self.out, self.moon_size])
            .all(span);
        (!out || !ok).then_some("(least, most) the wrong way round, or a belt too near the sun")
    }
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
    /// The chance that one gives off no heat or radio at all, in percent.
    #[serde(default)]
    pub silent_percent: u16,
    /// How likely a site by any other body is one of these, against the
    /// other kinds.
    pub elsewhere: u16,
    /// And one along a belt.
    pub in_belt: u16,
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
    /// How many more there are in one that is cold and silent: nobody has
    /// been there before.
    pub untouched: u16,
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
        if let Some(why) = self.system.fault() {
            return Some(why.into());
        }
        if self.trip.pace == 0 {
            return Some("a trip needs a pace above 0".into());
        }
        let all = |of: fn(&SiteKindDef) -> u16| self.kinds.iter().any(|k| of(k) > 0);
        if !all(|k| k.elsewhere) || !all(|k| k.in_belt) {
            return Some("some kind of site must be elsewhere, and in a belt".into());
        }
        let span = |(least, most): Span| least <= most;
        let seen = |s: Span| span(s) && s.1 <= 1000;
        for def in &self.kinds {
            let named = def.names.len() >= usize::from(def.count.1);
            let sees = [def.thermal, def.em, def.radar_rcs].into_iter().all(seen);
            if def.turns_up > 1000 {
                return Some(format!("{:?}: turns_up is 0 to 1000", def.kind));
            }
            if !span(def.count)
                || !named
                || !sees
                || matches!(def.kind, SiteKind::Home | SiteKind::Orbit)
            {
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
        if self.richer_every == 0 {
            return Some("richer_every is a distance above 0".into());
        }
        if let Some(why) = self.asteroids.fault(&is_item) {
            return Some(why);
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
        named(fault(&|d| d.system.moon_names.truncate(3)), "each moon");
        named(fault(&|d| d.system.home = 7), "home planet");
        named(fault(&|d| d.trip.pace = 0), "pace");
    }
}
