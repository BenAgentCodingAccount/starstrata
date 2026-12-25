//! New sites turning up on the system map while a game goes on, so there is
//! always somewhere left to go. Once a minute each kind of `sectors.ron` has
//! a chance of one more (`turns_up`), unless enough of it are still
//! unexplored (`open`). Somebody at a beacon calls out, so that is heard at
//! once; anything else is for the sensors to find.
//!
//! Sites are only ever added at the end: a [`SectorId`] is an index.

use bevy_ecs::world::World;

use super::sites::ROUGH_AT;
use super::{IntelLevel, SectorId, SectorMap, SiteKind};
use crate::game::activity::other as news;
use crate::game::defs::{Defs, SiteKindDef};
use crate::game::rng::SimRng;
use crate::game::schedule::TickCount;

/// How often a site may turn up, in ticks: a minute.
const EVERY: u64 = 600;

/// Maybe one more site of each kind, once a minute.
pub fn turn_up_system(world: &mut World) {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    if !(tick + 1).is_multiple_of(EVERY) || !world.contains_resource::<SectorMap>() {
        return;
    }
    for i in 0..world.resource::<Defs>().sectors.kinds.len() {
        let kind = &world.resource::<Defs>().sectors.kinds[i];
        let (what, chance) = (kind.kind, u32::from(kind.turns_up));
        if open(world.resource::<SectorMap>(), what) >= usize::from(kind.open) {
            continue;
        }
        if world.resource_mut::<SimRng>().range(1, 1000) <= chance {
            add(world, i);
        }
    }
}

/// How many sites of `kind` there still is something to do at.
fn open(map: &SectorMap, kind: SiteKind) -> usize {
    let sites = map.sites.iter().filter(|s| s.kind == kind);
    sites
        .filter(|s| match kind {
            SiteKind::HostileOutpost | SiteKind::DistressBeacon => !s.cleared,
            _ => !s.visited,
        })
        .count()
}

/// One more site of the `i`th kind.
fn add(world: &mut World, i: usize) -> SectorId {
    let seed = world.resource_mut::<SimRng>().next_u64();
    let mut rng = SimRng::new(seed);
    let def = &world.resource::<Defs>().sectors;
    let map = world.resource::<SectorMap>();
    let kind = &def.kinds[i];
    let mut site = map.site(def, kind, new_name(map, kind, &mut rng), false, &mut rng);
    let calls = kind.kind == SiteKind::DistressBeacon;
    (site.intel, site.scan_progress) = match calls {
        true => (IntelLevel::RoughType, ROUGH_AT),
        false => (IntelLevel::Unknown, 0),
    };
    let id = site.id;
    world.resource_mut::<SectorMap>().sites.push(site);
    if calls {
        news::distress_call(world);
    }
    id
}

/// A name of `kind` no site has; with all of them taken, one with a number.
fn new_name(map: &SectorMap, kind: &SiteKindDef, rng: &mut SimRng) -> String {
    let taken = |name: &str| map.sites.iter().any(|s| s.name == name);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GameEngine;

    fn index_of(engine: &GameEngine, kind: SiteKind) -> usize {
        let kinds = &engine.defs().sectors.kinds;
        kinds.iter().position(|k| k.kind == kind).unwrap()
    }

    /// Mark every site of the map as done with.
    fn explore(engine: &mut GameEngine) {
        for site in &mut engine.sector_map_mut().sites {
            site.visited = true;
            site.cleared = true;
        }
    }

    /// `minutes` of [`turn_up_system`] alone.
    fn minutes(engine: &mut GameEngine, minutes: u64) {
        for m in 1..=minutes {
            engine.ecs.insert_resource(TickCount(m * EVERY - 1));
            turn_up_system(&mut engine.ecs);
        }
    }

    #[test]
    fn explored_sites_are_followed_by_new_ones_up_to_the_most_there_may_be() {
        let mut engine = GameEngine::new_with_test_room();
        explore(&mut engine);
        let before = engine.sector_map().sites.len();
        minutes(&mut engine, 3000);
        let map = engine.sector_map();
        assert_eq!(map.fault(), None);
        for kind in &engine.defs().sectors.kinds {
            assert_eq!(
                open(map, kind.kind),
                usize::from(kind.open),
                "{:?}",
                kind.kind
            );
        }
        assert!(map.sites.len() > before);
    }

    #[test]
    fn names_never_repeat_even_once_they_run_out() {
        let mut engine = GameEngine::new_with_test_room();
        let i = index_of(&engine, SiteKind::HostileOutpost);
        for _ in 0..12 {
            add(&mut engine.ecs, i);
        }
        let sites = &engine.sector_map().sites;
        let names: std::collections::BTreeSet<_> = sites.iter().map(|s| &s.name).collect();
        assert_eq!(names.len(), sites.len());
        assert_eq!(engine.sector_map().fault(), None);
    }

    #[test]
    fn a_beacon_is_heard_and_an_outpost_is_not() {
        let mut engine = GameEngine::new_with_test_room();
        let intel = |engine: &mut GameEngine, kind| {
            let i = index_of(engine, kind);
            let id = add(&mut engine.ecs, i);
            engine.sector_map().get(id).unwrap().intel
        };
        let beacon = intel(&mut engine, SiteKind::DistressBeacon);
        assert_eq!(beacon, IntelLevel::RoughType);
        let outpost = intel(&mut engine, SiteKind::HostileOutpost);
        assert_eq!(outpost, IntelLevel::Unknown);
    }
}
