//! Making the system map of a new game from its seed: the bodies
//! ([`super::bodies`]), home and the first asteroid field, the sites near
//! home that `sectors.ron` counts, then those by every other body, fewer the
//! farther from home. An orbit to go into for each planet and moon.

use super::bodies::{lay_out, out, BodyId, BodyKind};
use super::sites::{apart, BLIP_AT, SCANNED};
use super::{IntelLevel, SectorId, SectorMap, SectorSite, SiteKind, SiteSignature};
use crate::game::defs::{SectorsDef, SiteKindDef, Span};
use crate::game::rng::SimRng;

/// Places tried for a site before the best of them will do.
const TRIES: usize = 200;

/// Where a site goes.
#[derive(Debug, Clone, Copy)]
pub(super) enum Spot {
    /// Round home, by its moon.
    Home,
    /// By some other body, or along a belt.
    By(BodyId),
}

impl SectorMap {
    /// The map `seed` makes.
    pub fn generate(def: &SectorsDef, seed: u64) -> Self {
        let mut rng = SimRng::new(seed);
        let mut map = Self {
            bodies: lay_out(def, &mut rng),
            sites: vec![home(def), first_field(def)],
            trips: Vec::new(),
        };
        for i in 0..map.bodies.len() {
            map.orbit(BodyId(i as u16));
        }
        for kind in &def.kinds {
            for n in 0..pick(&mut rng, kind.count) {
                let site = map.site(def, kind, Spot::Home, n == 0, &mut rng);
                map.sites.push(site);
            }
        }
        for i in 0..map.bodies.len() {
            map.populate(def, BodyId(i as u16), &mut rng);
        }
        map
    }

    /// The orbit round `id`, if ships go into one there. The station is
    /// itself in the home moon's.
    fn orbit(&mut self, id: BodyId) {
        let body = &self.bodies[usize::from(id.0)];
        if matches!(body.kind, BodyKind::Sun | BodyKind::Belt) || id == BodyId::HOME_MOON {
            return;
        }
        let orbit = SectorSite {
            name: format!("{} orbit", body.name),
            coords: (body.coords.0 + i32::from(body.size) + 8, body.coords.1),
            ..plain(self.next_id(), SiteKind::Orbit, id)
        };
        self.sites.push(orbit);
    }

    /// The sites by `id`, and along it if it is a belt.
    fn populate(&mut self, def: &SectorsDef, id: BodyId, rng: &mut SimRng) {
        let (kind, near) = {
            let body = &self.bodies[usize::from(id.0)];
            (body.kind, self.planet_of(id) == BodyId::HOME_PLANET)
        };
        let system = &def.system;
        let count = match kind {
            BodyKind::Sun => return,
            _ if id == BodyId::HOME_MOON => return,
            BodyKind::Belt => system.along_belt,
            BodyKind::Moon if near => system.by_near_moon,
            BodyKind::Moon => system.by_moon,
            BodyKind::Planet | BodyKind::Giant => system.by_planet,
        };
        let weight = |k: &SiteKindDef| match kind {
            BodyKind::Belt => u32::from(k.in_belt),
            _ => u32::from(k.elsewhere),
        };
        let all: u32 = def.kinds.iter().map(weight).sum();
        for _ in 0..pick(rng, count) {
            let mut left = rng.range(1, all);
            let falls_on = |k: &&SiteKindDef| {
                let here = left <= weight(k);
                left = left.saturating_sub(weight(k));
                here
            };
            if let Some(kind) = def.kinds.iter().find(falls_on) {
                let site = self.site(def, kind, Spot::By(id), false, rng);
                self.sites.push(site);
            }
        }
    }

    fn next_id(&self) -> SectorId {
        SectorId(self.sites.len() as u16)
    }

    /// One more site of `kind` at `spot`, the `first` of its kind or not.
    /// Only near home is anything known of one at the start.
    pub(super) fn site(
        &self,
        def: &SectorsDef,
        kind: &SiteKindDef,
        spot: Spot,
        first: bool,
        rng: &mut SimRng,
    ) -> SectorSite {
        let field = kind.kind == SiteKind::AsteroidField;
        let mut chance = |percent: u16| rng.range(1, 100) <= u32::from(percent);
        let (known, blip) = (chance(def.known_percent), chance(def.blip_percent));
        let at_home = matches!(spot, Spot::Home);
        let by = match spot {
            Spot::Home => BodyId::HOME_MOON,
            Spot::By(id) => id,
        };
        let least = if field { pick(rng, def.richness) } else { 0 };
        let seed = rng.next_u64();
        let silent = rng.range(1, 100) <= u32::from(kind.silent_percent);
        let mut heard = |of| if silent { 0 } else { pick(rng, of) };
        let (thermal, em) = (heard(kind.thermal), heard(kind.em));
        // A base that hides is plated against radar too.
        let hides = silent && kind.kind == SiteKind::HostileOutpost;
        let radar_rcs = pick(rng, kind.radar_rcs) / if hides { 3 } else { 1 };
        let name = self.new_name(kind, rng);
        let coords = self.free_place(def, by, rng);
        let richness = if field {
            least + farther(def, coords)
        } else {
            0
        };
        let mut site = SectorSite {
            name,
            coords,
            signature: SiteSignature {
                thermal,
                em,
                radar_rcs,
            },
            intel: IntelLevel::Unknown,
            scan_progress: 0,
            seed,
            richness,
            tons: super::places::tons(&def.asteroids, kind.kind, seed, richness),
            ..plain(self.next_id(), kind.kind, by)
        };
        if at_home && field && first && known {
            site.resolve();
        } else if at_home && blip && !silent {
            site.intel = IntelLevel::Blip;
            site.scan_progress = BLIP_AT;
        }
        site
    }

    /// A name of `kind` no site has; with all of them taken, one with a
    /// number.
    fn new_name(&self, kind: &SiteKindDef, rng: &mut SimRng) -> String {
        let taken = |name: &str| self.sites.iter().any(|s| s.name == name);
        let start = rng.range(0, kind.names.len() as u32 - 1) as usize;
        let names = || kind.names.iter().cycle().skip(start).take(kind.names.len());
        if let Some(name) = names().find(|n| !taken(n)) {
            return name.clone();
        }
        (2..)
            .flat_map(|n: u32| names().map(move |name| format!("{name} {n}")))
            .find(|name| !taken(name))
            .expect("there is always a higher number")
    }

    /// Somewhere by `by` well apart from every site and body; after many
    /// tries, the best of them.
    fn free_place(&self, def: &SectorsDef, by: BodyId, rng: &mut SimRng) -> (i32, i32) {
        let body = &self.bodies[usize::from(by.0)];
        let mut best = ((0, 0), 0);
        for _ in 0..TRIES {
            let at = if by == BodyId::HOME_MOON {
                let radius = i32::from(def.radius);
                let mut along = || rng.range(0, 2 * u32::from(def.radius)) as i32 - radius;
                (along(), along())
            } else {
                let turn = rng.range(0, 65535) as u16;
                let far = match body.kind {
                    BodyKind::Belt => {
                        let wide = u32::from(def.system.belt_width);
                        body.orbit + rng.range(0, 2 * wide) - wide
                    }
                    _ => {
                        let (least, most) = def.system.out;
                        u32::from(body.size) + rng.range(least.into(), most.into())
                    }
                };
                out(body.coords, far, turn)
            };
            if by == BodyId::HOME_MOON && apart(at, (0, 0)) > u32::from(def.radius) {
                continue;
            }
            let solid = self.bodies.iter().filter(|b| b.kind != BodyKind::Belt);
            let solid = solid.map(|b| apart(at, b.coords).saturating_sub(b.size.into()));
            // An orbit is the body's own place, and drawn as the body.
            let sites = self.sites.iter().filter(|s| s.kind != SiteKind::Orbit);
            let sites = sites.map(|s| apart(at, s.coords));
            let near = sites.chain(solid).min().unwrap_or(u32::MAX);
            if near >= u32::from(def.apart) {
                return at;
            }
            if near >= best.1 {
                best = (at, near);
            }
        }
        best.0
    }
}

/// A site all is known of, with nothing about it yet but what it is.
fn plain(id: SectorId, kind: SiteKind, by: BodyId) -> SectorSite {
    SectorSite {
        id,
        name: String::new(),
        coords: (0, 0),
        by,
        kind,
        signature: SiteSignature::default(),
        intel: IntelLevel::Resolved,
        scan_progress: SCANNED,
        scan_part: 0,
        hostile_exposure: 0,
        seed: 0,
        richness: 0,
        tons: 0,
        visited: false,
        cleared: false,
    }
}

fn home(def: &SectorsDef) -> SectorSite {
    SectorSite {
        name: def.home.name.clone(),
        visited: true,
        ..plain(SectorId::HOME, SiteKind::Home, BodyId::HOME_MOON)
    }
}

fn first_field(def: &SectorsDef) -> SectorSite {
    let field = &def.first_field;
    let (id, kind) = (SectorId::ASTEROID_BELT, SiteKind::AsteroidField);
    SectorSite {
        name: field.name.clone(),
        coords: field.coords,
        signature: field.signature,
        seed: super::belt::BELT_SEED,
        richness: field.richness,
        tons: super::places::tons(&def.asteroids, kind, super::belt::BELT_SEED, field.richness),
        ..plain(id, kind, BodyId::HOME_MOON)
    }
}

/// How much richer a field at `coords` is for how far it is from home.
fn farther(def: &SectorsDef, (x, y): (i32, i32)) -> u16 {
    let (x, y) = (u64::from(x.unsigned_abs()), u64::from(y.unsigned_abs()));
    ((x * x + y * y).isqrt() / u64::from(def.richer_every)) as u16
}

fn pick(rng: &mut SimRng, (least, most): Span) -> u16 {
    rng.range(u32::from(least), u32::from(most)) as u16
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
    fn every_system_has_sixty_to_a_hundred_sites_most_of_them_to_find() {
        let def = &Defs::builtin().sectors;
        let mut known = std::collections::BTreeSet::new();
        for seed in 0..60 {
            let map = map(seed);
            assert_eq!(map.fault(), None);
            assert_eq!(map.sites[0].kind, SiteKind::Home);
            let away = map.sites[1..].iter();
            let away: Vec<_> = away.filter(|s| s.kind != SiteKind::Orbit).collect();
            assert!((60..=100).contains(&away.len()), "{}", away.len());
            let resolved = away.iter().filter(|s| s.intel == IntelLevel::Resolved);
            let resolved: Vec<_> = resolved.collect();
            assert!((1..=2).contains(&resolved.len()), "seed {seed}");
            assert!(resolved.iter().all(|s| s.kind == SiteKind::AsteroidField));
            known.insert(resolved.len());
            assert!(away.iter().all(|s| s.intel != IntelLevel::RoughType));
            let far = away.iter().filter(|s| !map.is_near_home(s));
            assert!(far.clone().all(|s| s.intel == IntelLevel::Unknown));
            assert!(far.clone().any(|s| s.kind == SiteKind::HostileOutpost));
            for kind in &def.kinds {
                let by_home = |s: &&&SectorSite| s.by == BodyId::HOME_MOON;
                let any = away.iter().filter(by_home).any(|s| s.kind == kind.kind);
                assert!(any, "seed {seed}: no {:?}", kind.kind);
            }
            // Apart from one another, each with a name of its own.
            for (i, a) in away.iter().enumerate() {
                for b in &away[i + 1..] {
                    let between = apart(a.coords, b.coords);
                    assert!(between >= u32::from(def.apart), "seed {seed}");
                    assert_ne!(a.name, b.name);
                }
            }
        }
        assert_eq!(known.len(), 2, "one in some games, two in others");
    }

    #[test]
    fn sites_lie_thickest_round_home() {
        for seed in 0..20 {
            let map = map(seed);
            let round = |id: BodyId| map.sites.iter().filter(|s| s.by == id).count();
            let most = (3..map.bodies.len() as u16).map(BodyId);
            let moons = most.filter(|&b| map.body(b).unwrap().kind == BodyKind::Moon);
            assert!(moons.map(round).all(|n| n < round(BodyId::HOME_MOON)));
        }
    }

    /// A trip near home takes half a minute to a minute, one to another moon
    /// of the same planet one to three, the next planet some minutes and the
    /// farthest a quarter of an hour or so. Ten ticks are a second.
    #[test]
    fn trips_take_as_long_as_they_should() {
        let def = &Defs::builtin().sectors;
        for seed in 0..40 {
            let map = map(seed);
            for site in &map.sites[1..] {
                let ticks = map.trip(def, SectorId::HOME, site.id).unwrap();
                let within = match map.body(site.by).unwrap().kind {
                    _ if site.by == BodyId::HOME_MOON => 150..=600,
                    _ if map.is_near_home(site) => 400..=1900,
                    _ => 1900..=12_000,
                };
                assert!(within.contains(&ticks), "{seed}: {ticks} {site:?}");
            }
        }
    }
}
