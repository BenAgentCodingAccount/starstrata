//! The system map: the sites there are, where each is, what the player's
//! side knows of it, and what it takes to fly there. Made from a seed when
//! a game starts ([`SectorMap::generate`], `generate.rs`) and saved with it; the place
//! behind a site is made when a ship first arrives
//! ([`super::places`]).

use bevy_ecs::system::Resource;
use serde::{Deserialize, Serialize};

use super::bodies::{Body, BodyId, BodyKind};
use super::trip::Trip;
use super::SectorId;
use crate::game::defs::SectorsDef;

/// The map seed of the demo in tests and benchmarks; a new game brings its
/// own.
pub const DEFAULT_MAP_SEED: u64 = 0x5EC7_0002;

/// A site is fully scanned at this much [`SectorSite::scan_progress`].
pub const SCANNED: u32 = 1000;

/// What a site is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SiteKind {
    Home,
    AsteroidField,
    Derelict,
    /// Someone calling for help.
    DistressBeacon,
    /// An enemy's base.
    HostileOutpost,
    /// Empty space by a planet or a moon.
    Orbit,
}

impl SiteKind {
    /// In words, as in "a derelict".
    pub fn words(self) -> &'static str {
        match self {
            SiteKind::Home => "home",
            SiteKind::AsteroidField => "asteroid field",
            SiteKind::Derelict => "derelict",
            SiteKind::DistressBeacon => "distress beacon",
            SiteKind::HostileOutpost => "hostile outpost",
            SiteKind::Orbit => "orbit",
        }
    }
}

/// How a site shows on each kind of sensor, each 0 to 1000.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SiteSignature {
    /// Heat and light.
    pub thermal: u16,
    /// Radio.
    pub em: u16,
    /// Radar echo.
    pub radar_rcs: u16,
}

/// How much the player's side knows of a site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum IntelLevel {
    /// Nothing: not even that it is there.
    Unknown,
    /// Something is there.
    Blip,
    /// What kind of thing it is: enough to fly there.
    RoughType,
    /// All there is to know.
    Resolved,
}

/// One place on the map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectorSite {
    /// Its id: its index in the map, and the sector its grids are in.
    pub id: SectorId,
    pub name: String,
    /// Where on the map, in map units; home is (0, 0).
    pub coords: (i32, i32),
    /// The planet, moon or belt it is by.
    pub by: BodyId,
    pub kind: SiteKind,
    pub signature: SiteSignature,
    pub intel: IntelLevel,
    /// How far it is scanned, up to [`SCANNED`].
    pub scan_progress: u32,
    /// Thousandths of a point on top of that.
    pub scan_part: u32,
    /// How much whoever is there has heard of the player's pings
    /// ([`crate::game::sensors`]): only a hostile outpost listens, and
    /// sends raids for it ([`crate::game::raid`]).
    pub hostile_exposure: u32,
    /// What the place is made from.
    pub seed: u64,
    /// Ore veins in each asteroid, for a field; 0 for the rest.
    pub richness: u16,
    /// How heavy what is there is, in tons.
    pub tons: u32,
    /// Whether the place has been made: a ship arrived there.
    pub visited: bool,
    /// An outpost whose raiders are all gone: it sends no more raids. A
    /// beacon whose people have all been taken in.
    pub cleared: bool,
}

impl SectorSite {
    /// What the player's side calls it: its name once it is resolved, what
    /// it is before.
    pub fn label(&self) -> String {
        match self.intel {
            IntelLevel::Resolved => self.name.clone(),
            IntelLevel::RoughType => format!("Unidentified {}", self.kind.words()),
            IntelLevel::Blip | IntelLevel::Unknown => "Unknown contact".to_string(),
        }
    }

    /// Everything is known of it.
    pub fn resolve(&mut self) {
        self.intel = IntelLevel::Resolved;
        self.scan_progress = SCANNED;
        self.scan_part = 0;
    }

    /// Whether it gives off nothing to hear: only a ping finds it.
    pub fn is_silent(&self) -> bool {
        (self.signature.thermal, self.signature.em) == (0, 0)
    }

    /// Scan it `parts` thousandths of a point further, but no more than to
    /// know `most` of it. What is known of it now, if that is more than
    /// before.
    pub fn scan(&mut self, parts: u32, most: IntelLevel) -> Option<IntelLevel> {
        if self.intel >= most && self.scan_progress >= top_of(most) {
            return None;
        }
        let parts = self.scan_part.saturating_add(parts);
        self.scan_progress += parts / 1000;
        self.scan_part = parts % 1000;
        if self.scan_progress >= top_of(most) {
            (self.scan_progress, self.scan_part) = (top_of(most), 0);
        }
        let intel = match self.scan_progress {
            SCANNED.. => IntelLevel::Resolved,
            ROUGH_AT.. => IntelLevel::RoughType,
            BLIP_AT.. => IntelLevel::Blip,
            _ => IntelLevel::Unknown,
        };
        if intel <= self.intel {
            return None;
        }
        self.intel = intel;
        if intel == IntelLevel::Resolved {
            self.resolve();
        }
        Some(intel)
    }
}

/// Every site, by id, and the bodies they are by.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SectorMap {
    /// The sun first, each after what it goes round.
    pub bodies: Vec<Body>,
    pub sites: Vec<SectorSite>,
    /// The ships between two of them.
    pub trips: Vec<Trip>,
}

impl SectorMap {
    pub fn get(&self, id: SectorId) -> Option<&SectorSite> {
        self.sites.get(usize::from(id.0))
    }

    pub fn get_mut(&mut self, id: SectorId) -> Option<&mut SectorSite> {
        self.sites.get_mut(usize::from(id.0))
    }

    /// The ticks a ship takes from `a` to `b`: it speeds up half the way and
    /// slows down the other half, so four times as far takes twice as long.
    pub fn trip(&self, def: &SectorsDef, a: SectorId, b: SectorId) -> Option<u32> {
        let far = u64::from(self.distance(a, b)?);
        let pace = u64::from(def.trip.pace);
        Some((far * pace * pace).isqrt() as u32)
    }

    /// The fuel a transit from `a` to `b` takes.
    pub fn fuel(&self, def: &SectorsDef, a: SectorId, b: SectorId) -> Option<u32> {
        Some(def.trip.fuel + def.trip.fuel_per_tick * self.trip(def, a, b)?)
    }

    pub fn body(&self, id: BodyId) -> Option<&Body> {
        self.bodies.get(usize::from(id.0))
    }

    /// The planet `id` is or goes round; the belt, or the sun, itself.
    pub fn planet_of(&self, id: BodyId) -> BodyId {
        match self.body(id) {
            Some(b) if b.kind == BodyKind::Moon => b.parent.unwrap_or(id),
            _ => id,
        }
    }

    /// Whether site `id` is by the home planet or one of its moons.
    pub fn is_near_home(&self, site: &SectorSite) -> bool {
        self.planet_of(site.by) == BodyId::HOME_PLANET
    }

    /// What is wrong with a loaded map, if anything.
    pub fn fault(&self) -> Option<String> {
        if self.get(SectorId::HOME).map(|s| s.kind) != Some(SiteKind::Home) {
            return Some("the system map has no home".to_string());
        }
        let lost = |(i, b): (usize, &Body)| match b.parent {
            None => i != 0,
            Some(p) => usize::from(p.0) >= i,
        };
        if self.bodies.len() <= usize::from(BodyId::HOME_MOON.0)
            || self.bodies.iter().enumerate().any(lost)
        {
            return Some("the system map's sun and planets are wrong".to_string());
        }
        if let Some(wrong) = self.trip_fault() {
            return Some(wrong);
        }
        let ids = (0..).map(SectorId);
        let far = |s: &SectorSite| s.coords.0.abs().max(s.coords.1.abs()) > 100_000;
        self.sites
            .iter()
            .zip(ids)
            .find(|(s, id)| {
                s.id != *id
                    || self.body(s.by).is_none()
                    || s.scan_progress > SCANNED
                    || s.scan_part >= 1000
                    || far(s)
            })
            .map(|(s, _)| format!("site {} of the system map is wrong", s.id.0))
    }
}

/// How large what is at a site of `kind` is, `tons` heavy.
pub fn size_in_words(kind: SiteKind, tons: u32) -> String {
    let (small, large) = match kind {
        SiteKind::AsteroidField => (40_000, 60_000),
        _ => (1_200, 2_000),
    };
    let how = match tons {
        t if t < small => "small",
        t if t < large => "medium",
        _ => "large",
    };
    // As good as a radar can tell.
    let about = if tons < 10_000 { 50 } else { 1000 };
    format!("{how}, about {} t", (tons + about / 2) / about * about)
}

/// The scan progress a site is a blip from, and its kind known from.
pub fn scan_steps() -> (u32, u32) {
    (BLIP_AT, ROUGH_AT)
}

/// The most scan progress there is with no more than `intel` known.
fn top_of(intel: IntelLevel) -> u32 {
    match intel {
        IntelLevel::Unknown => BLIP_AT - 1,
        IntelLevel::Blip => ROUGH_AT - 1,
        IntelLevel::RoughType => SCANNED - 1,
        IntelLevel::Resolved => SCANNED,
    }
}

/// The scan progress from which a site is a blip.
pub const BLIP_AT: u32 = 200;

/// The scan progress from which a site's kind is known.
pub const ROUGH_AT: u32 = 550;

/// How far apart two places on the map are, in map units, rounded down.
pub fn apart(a: (i32, i32), b: (i32, i32)) -> u32 {
    let (dx, dy) = (i64::from(a.0 - b.0), i64::from(a.1 - b.1));
    (dx * dx + dy * dy).isqrt() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::defs::Defs;

    fn map(seed: u64) -> SectorMap {
        SectorMap::generate(&Defs::builtin().sectors, seed)
    }

    #[test]
    fn fuel_grows_with_the_distance_both_ways() {
        let def = &Defs::builtin().sectors;
        let mut map = map(7);
        let belt = SectorId::ASTEROID_BELT;
        assert_eq!(map.distance(SectorId::HOME, belt), Some(30));
        assert_eq!(map.trip(def, SectorId::HOME, belt), Some(301));
        assert_eq!(map.fuel(def, SectorId::HOME, belt), Some(1203));
        assert_eq!(map.fuel(def, belt, SectorId::HOME), Some(1203));
        map.sites[1].coords = (120, 0);
        assert_eq!(map.trip(def, SectorId::HOME, belt), Some(602));
        assert_eq!(map.fuel(def, SectorId::HOME, SectorId(99)), None);
    }

    #[test]
    fn a_site_is_named_only_once_it_is_resolved() {
        let mut site = map(7).sites.pop().unwrap();
        site.kind = SiteKind::HostileOutpost;
        site.intel = IntelLevel::Blip;
        assert_eq!(site.label(), "Unknown contact");
        site.intel = IntelLevel::RoughType;
        assert_eq!(site.label(), "Unidentified hostile outpost");
        site.resolve();
        assert_eq!(site.label(), site.name);
    }
}
