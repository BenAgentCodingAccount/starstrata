//! The system map: the sites there are, where each is, what the player's
//! side knows of it, and what it takes to fly there. Made from a seed when
//! a game starts ([`SectorMap::generate`]) and saved with it; the place
//! behind a site is made when a ship first arrives
//! ([`super::places`]).

use bevy_ecs::system::Resource;
use serde::{Deserialize, Serialize};

use super::SectorId;
use crate::game::defs::{SectorsDef, SiteKindDef, Span};
use crate::game::rng::SimRng;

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
    /// Someone calling for help: an empty shell for now.
    DistressBeacon,
    /// An enemy's base: an empty shell for now.
    HostileOutpost,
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

    /// Scan it `parts` thousandths of a point further. What is known of it
    /// now, if that is more than before.
    pub fn scan(&mut self, parts: u32) -> Option<IntelLevel> {
        if self.intel == IntelLevel::Resolved {
            return None;
        }
        let parts = self.scan_part.saturating_add(parts);
        self.scan_progress += parts / 1000;
        self.scan_part = parts % 1000;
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

/// Every site, by id.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SectorMap {
    pub sites: Vec<SectorSite>,
}

impl SectorMap {
    pub fn get(&self, id: SectorId) -> Option<&SectorSite> {
        self.sites.get(usize::from(id.0))
    }

    pub fn get_mut(&mut self, id: SectorId) -> Option<&mut SectorSite> {
        self.sites.get_mut(usize::from(id.0))
    }

    /// How far apart two sites are, in map units, rounded down.
    pub fn distance(&self, a: SectorId, b: SectorId) -> Option<u32> {
        Some(apart(self.get(a)?.coords, self.get(b)?.coords))
    }

    /// The fuel a transit from `a` to `b` takes.
    pub fn fuel(&self, def: &SectorsDef, a: SectorId, b: SectorId) -> Option<u32> {
        let distance = self.distance(a, b)?;
        Some(def.fuel.base + def.fuel.per_unit * distance)
    }

    /// What is wrong with a loaded map, if anything.
    pub fn fault(&self) -> Option<String> {
        if self.get(SectorId::HOME).map(|s| s.kind) != Some(SiteKind::Home) {
            return Some("the system map has no home".to_string());
        }
        let ids = (0..).map(SectorId);
        let far = |s: &SectorSite| s.coords.0.abs().max(s.coords.1.abs()) > 100_000;
        self.sites
            .iter()
            .zip(ids)
            .find(|(s, id)| {
                s.id != *id || s.scan_progress > SCANNED || s.scan_part >= 1000 || far(s)
            })
            .map(|(s, _)| format!("site {} of the system map is wrong", s.id.0))
    }

    /// The map `seed` makes: home, the first asteroid field, then the sites
    /// of each kind of `def`, each somewhere of its own.
    pub fn generate(def: &SectorsDef, seed: u64) -> Self {
        let mut rng = SimRng::new(seed);
        let mut map = Self {
            sites: vec![home(def), first_field(def)],
        };
        for kind in &def.kinds {
            let count = pick(&mut rng, kind.count);
            let mut names: Vec<&String> = kind.names.iter().collect();
            for n in 0..count {
                let at = rng.range(0, names.len() as u32 - 1) as usize;
                let name = names.swap_remove(at).clone();
                let site = map.site(def, kind, name, n == 0, &mut rng);
                map.sites.push(site);
            }
        }
        map
    }

    /// One more site of `kind`, the `first` of its kind or not.
    fn site(
        &self,
        def: &SectorsDef,
        kind: &SiteKindDef,
        name: String,
        first: bool,
        rng: &mut SimRng,
    ) -> SectorSite {
        let field = kind.kind == SiteKind::AsteroidField;
        let mut chance = |percent: u16| rng.range(1, 100) <= u32::from(percent);
        let (known, blip) = (chance(def.known_percent), chance(def.blip_percent));
        let mut site = SectorSite {
            id: SectorId(self.sites.len() as u16),
            name,
            coords: self.free_place(def, rng),
            kind: kind.kind,
            signature: SiteSignature {
                thermal: pick(rng, kind.thermal),
                em: pick(rng, kind.em),
                radar_rcs: pick(rng, kind.radar_rcs),
            },
            intel: IntelLevel::Unknown,
            scan_progress: 0,
            scan_part: 0,
            hostile_exposure: 0,
            seed: rng.next_u64(),
            richness: if field { pick(rng, def.richness) } else { 0 },
            visited: false,
            cleared: false,
        };
        if field && first && known {
            site.resolve();
        } else if blip {
            site.intel = IntelLevel::Blip;
            site.scan_progress = BLIP_AT;
        }
        site
    }

    /// Somewhere on the map well apart from every other site; after many
    /// tries, the best of them.
    fn free_place(&self, def: &SectorsDef, rng: &mut SimRng) -> (i32, i32) {
        let radius = i32::from(def.radius);
        let mut best = ((radius, 0), 0);
        for _ in 0..TRIES {
            let mut along = || rng.range(0, 2 * u32::from(def.radius)) as i32 - radius;
            let at = (along(), along());
            if apart(at, (0, 0)) > u32::from(def.radius) {
                continue;
            }
            let near = self.sites.iter().map(|s| apart(at, s.coords)).min();
            let near = near.unwrap_or(u32::MAX);
            if near >= u32::from(def.apart) {
                return at;
            }
            if near > best.1 {
                best = (at, near);
            }
        }
        best.0
    }
}

/// The scan progress from which a site is a blip.
pub const BLIP_AT: u32 = 200;

/// The scan progress from which a site's kind is known.
pub const ROUGH_AT: u32 = 550;

/// Places tried for a site before the best of them will do.
const TRIES: usize = 200;

fn home(def: &SectorsDef) -> SectorSite {
    SectorSite {
        id: SectorId::HOME,
        name: def.home.name.clone(),
        coords: (0, 0),
        kind: SiteKind::Home,
        signature: SiteSignature::default(),
        intel: IntelLevel::Resolved,
        scan_progress: SCANNED,
        scan_part: 0,
        hostile_exposure: 0,
        seed: 0,
        richness: 0,
        visited: true,
        cleared: false,
    }
}

fn first_field(def: &SectorsDef) -> SectorSite {
    let field = &def.first_field;
    SectorSite {
        id: SectorId::ASTEROID_BELT,
        name: field.name.clone(),
        coords: field.coords,
        kind: SiteKind::AsteroidField,
        signature: field.signature,
        intel: IntelLevel::Resolved,
        scan_progress: SCANNED,
        scan_part: 0,
        hostile_exposure: 0,
        seed: super::belt::BELT_SEED,
        richness: field.richness,
        visited: false,
        cleared: false,
    }
}

fn pick(rng: &mut SimRng, (least, most): Span) -> u16 {
    rng.range(u32::from(least), u32::from(most)) as u16
}

fn apart(a: (i32, i32), b: (i32, i32)) -> u32 {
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
    fn the_same_seed_makes_the_same_map() {
        assert_eq!(map(7), map(7));
        assert_ne!(map(7), map(8));
        // Home and the first field are the same whatever the seed.
        assert_eq!(map(7).sites[..2], map(8).sites[..2]);
    }

    #[test]
    fn every_map_starts_with_one_or_two_known_fields_and_the_rest_to_find() {
        let def = &Defs::builtin().sectors;
        let mut known = std::collections::BTreeSet::new();
        for seed in 0..60 {
            let map = map(seed);
            assert_eq!(map.fault(), None);
            assert_eq!(map.sites[0].kind, SiteKind::Home);
            let away = &map.sites[1..];
            let resolved: Vec<_> = away
                .iter()
                .filter(|s| s.intel == IntelLevel::Resolved)
                .collect();
            assert!((1..=2).contains(&resolved.len()), "seed {seed}");
            assert!(resolved.iter().all(|s| s.kind == SiteKind::AsteroidField));
            known.insert(resolved.len());
            assert!(away.iter().all(|s| s.intel != IntelLevel::RoughType));
            for kind in &def.kinds {
                let any = away.iter().any(|s| s.kind == kind.kind);
                assert!(any, "seed {seed}: no {:?}", kind.kind);
            }
            // Apart from one another, on the map, each with a name of its own.
            for (i, a) in map.sites.iter().enumerate() {
                assert!(apart(a.coords, (0, 0)) <= u32::from(def.radius));
                for b in &map.sites[i + 1..] {
                    let between = apart(a.coords, b.coords);
                    assert!(between >= u32::from(def.apart), "seed {seed}");
                    assert_ne!(a.name, b.name);
                }
            }
        }
        assert_eq!(known.len(), 2, "one in some games, two in others");
    }

    #[test]
    fn fuel_grows_with_the_distance_both_ways() {
        let def = &Defs::builtin().sectors;
        let mut map = map(7);
        let belt = SectorId::ASTEROID_BELT;
        assert_eq!(map.distance(SectorId::HOME, belt), Some(30));
        assert_eq!(map.fuel(def, SectorId::HOME, belt), Some(1200));
        assert_eq!(map.fuel(def, belt, SectorId::HOME), Some(1200));
        map.sites[1].coords = (60, 0);
        assert_eq!(map.fuel(def, SectorId::HOME, belt), Some(2100));
        assert_eq!(map.fuel(def, SectorId::HOME, SectorId(99)), None);
    }

    #[test]
    fn a_site_is_named_only_once_it_is_resolved() {
        let mut site = map(7).sites.pop().unwrap();
        site.intel = IntelLevel::Blip;
        assert_eq!(site.label(), "Unknown contact");
        site.intel = IntelLevel::RoughType;
        assert_eq!(site.label(), "Unidentified hostile outpost");
        site.resolve();
        assert_eq!(site.label(), site.name);
    }
}
