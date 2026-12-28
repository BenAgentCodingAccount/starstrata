//! The sun, its planets, their moons and the asteroid belts: where
//! everything on the system map is. They stay where they are. Nobody lands on
//! one; a ship can go into orbit round a planet or a moon, which is a site
//! like any other ([`super::SiteKind::Orbit`]).
//!
//! The station is at (0, 0), by a moon that is the same in every game; the
//! rest comes from the map's seed and `sectors.ron` `system`.

use serde::{Deserialize, Serialize};

use crate::game::defs::SectorsDef;
use crate::game::rng::SimRng;
use crate::game::trig::rotate;

/// A body: its index in [`super::SectorMap::bodies`].
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct BodyId(pub u16);

impl BodyId {
    pub const SUN: BodyId = BodyId(0);
    /// The planet the station's moon goes round.
    pub const HOME_PLANET: BodyId = BodyId(1);
    /// The moon the station goes round.
    pub const HOME_MOON: BodyId = BodyId(2);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BodyKind {
    Sun,
    /// A planet of rock.
    Planet,
    /// One of gas.
    Giant,
    Moon,
    /// Asteroids all round the sun; its place is the sun's.
    Belt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Body {
    pub name: String,
    pub kind: BodyKind,
    /// What it goes round; none for the sun.
    pub parent: Option<BodyId>,
    pub coords: (i32, i32),
    /// How far it is from its parent, in map units.
    pub orbit: u32,
    /// Its radius, in map units.
    pub size: u16,
    /// What it looks like: only for the map to draw.
    pub look: u16,
}

/// `n` thrown into another place, never the same one twice.
fn draw(rng: &mut SimRng, names: &mut Vec<&String>) -> String {
    let at = rng.range(0, names.len() as u32 - 1) as usize;
    names.swap_remove(at).clone()
}

fn angle(rng: &mut SimRng) -> u16 {
    rng.range(0, 65535) as u16
}

/// `far` map units from `from`, at `angle`.
pub(super) fn out(from: (i32, i32), far: u32, angle: u16) -> (i32, i32) {
    let (x, y) = rotate(far.into(), 0, angle);
    (from.0 + x as i32, from.1 + y as i32)
}

/// Every body of a new game: the sun, the home planet, the home moon, then
/// the other moons there, the other planets each with its moons, and the
/// belts.
pub(super) fn lay_out(def: &SectorsDef, rng: &mut SimRng) -> Vec<Body> {
    let def = &def.system;
    let mut planets: Vec<&String> = def.planet_names.iter().collect();
    let mut moons: Vec<&String> = def.moon_names.iter().collect();
    let home = &def.planets[usize::from(def.home)];
    // From the planet's ground, as every moon's.
    let ring = def.moon_orbits[usize::from(def.home_moon_orbit)] + home.size;
    let world = out(def.home_moon.1, ring.into(), angle(rng));
    let to_sun = angle(rng);
    let sun = out(world, home.orbit, to_sun);
    let suns = def.sun_names.len() as u32 - 1;
    let body = |rng: &mut SimRng, name, kind, parent, coords, orbit, size| Body {
        name,
        kind,
        parent,
        coords,
        orbit,
        size,
        look: rng.range(0, 65535) as u16,
    };
    let name = def.sun_names[rng.range(0, suns) as usize].clone();
    let mut all = vec![body(rng, name, BodyKind::Sun, None, sun, 0, def.sun_size)];
    let kind = |giant| {
        if giant {
            BodyKind::Giant
        } else {
            BodyKind::Planet
        }
    };
    // Where a planet is, seen from the sun, and what it has round it.
    let mut places = vec![(usize::from(def.home), world)];
    let from_sun = to_sun.wrapping_add(1 << 15);
    let left_out = rng.range(0, u32::from(def.may_lack)) as usize;
    for (i, planet) in def.planets.iter().enumerate() {
        if i == usize::from(def.home) || i + left_out >= def.planets.len() {
            continue;
        }
        // The next one out is on the same side of the sun: not too far.
        let at = match i == usize::from(def.home) + 1 {
            true => from_sun
                .wrapping_add(rng.range(0, 8000) as u16)
                .wrapping_sub(4000),
            false => angle(rng),
        };
        places.push((i, out(sun, planet.orbit, at)));
    }
    for (i, at) in places {
        let planet = &def.planets[i];
        let id = BodyId(all.len() as u16);
        let name = draw(rng, &mut planets);
        let what = kind(planet.giant);
        all.push(body(
            rng,
            name,
            what,
            Some(BodyId::SUN),
            at,
            planet.orbit,
            planet.size,
        ));
        let is_home = i == usize::from(def.home);
        if is_home {
            let (size, coords) = def.home_moon;
            let name = draw(rng, &mut moons);
            all.push(body(
                rng,
                name,
                BodyKind::Moon,
                Some(id),
                coords,
                ring.into(),
                size,
            ));
        }
        let count = rng.range(planet.moons.0.into(), planet.moons.1.into()) as usize;
        let rings = def.moon_orbits.iter().enumerate();
        let free = rings.filter(|(n, _)| !is_home || *n != usize::from(def.home_moon_orbit));
        for (_, &ring) in free.take(count) {
            // Past the planet itself, however big.
            let ring = u32::from(ring) + u32::from(planet.size);
            let (least, most) = def.moon_size;
            let size = rng.range(least.into(), most.into()) as u16;
            let coords = out(at, ring, angle(rng));
            let name = draw(rng, &mut moons);
            all.push(body(
                rng,
                name,
                BodyKind::Moon,
                Some(id),
                coords,
                ring,
                size,
            ));
        }
    }
    for belt in &def.belts {
        let name = belt.name.clone();
        let round = Some(BodyId::SUN);
        all.push(body(rng, name, BodyKind::Belt, round, sun, belt.orbit, 0));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::super::sites::apart;
    use super::*;
    use crate::game::defs::Defs;

    #[test]
    fn every_system_has_its_planets_moons_and_belts_where_they_say() {
        for seed in 0..60 {
            let def = &Defs::builtin().sectors;
            let all = lay_out(def, &mut SimRng::new(seed));
            let count = |k: BodyKind| all.iter().filter(|b| b.kind == k).count();
            assert_eq!((count(BodyKind::Sun), count(BodyKind::Belt)), (1, 2));
            let planets = count(BodyKind::Planet) + count(BodyKind::Giant);
            assert!((6..=8).contains(&planets), "seed {seed}: {planets}");
            assert!((14..=28).contains(&count(BodyKind::Moon)), "seed {seed}");
            assert_eq!(all[2].coords, def.system.home_moon.1);
            assert_eq!(all[2].parent, Some(BodyId::HOME_PLANET));
            for (i, body) in all.iter().enumerate().skip(1) {
                let round = &all[usize::from(body.parent.unwrap().0)];
                assert!(usize::from(body.parent.unwrap().0) < i);
                if body.kind != BodyKind::Belt {
                    let far = apart(body.coords, round.coords);
                    assert!(far.abs_diff(body.orbit) <= 2, "{body:?}");
                }
                let same = all.iter().filter(|b| b.name == body.name).count();
                assert_eq!(same, 1, "{}", body.name);
            }
        }
    }
}
