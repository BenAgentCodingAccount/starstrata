use super::*;
use crate::game::allegiance::allegiance_of;
use crate::game::medical::Body;
use crate::game::persist_index::by_id;
use crate::game::sector::{SectorMap, SiteKind};
use crate::game::world::{Position, TileKind, TileMap};
use crate::game::GameEngine;

/// A walled 20 by 12 room full of air in open space, with an airlock in its
/// east wall if `airlock`, and one of the crew.
pub(crate) fn station(airlock: bool) -> GameEngine {
    let mut map = TileMap::filled(24, 16, TileKind::Space);
    for y in 2..14 {
        for x in 2..22 {
            let edge = x == 2 || y == 2 || x == 21 || y == 13;
            let kind = if edge {
                TileKind::Wall
            } else {
                TileKind::Floor
            };
            map.set_tile(x, y, kind).unwrap();
        }
    }
    if airlock {
        map.set_tile(21, 8, TileKind::Airlock).unwrap();
    }
    let mut engine = GameEngine::new(map);
    let level = engine.base_level_mut();
    level.atmos = crate::game::atmosphere::Atmosphere::new_filled(&level.tile_map);
    crate::game::test_support::spawn_crew_at(&mut engine, 5, 8);
    engine
}

fn launch_at(engine: &mut GameEngine) -> Option<GridId> {
    with_grids(&mut engine.ecs, |world, grids| {
        launch_by(
            world,
            grids,
            GridId::PRIMARY,
            (None, Aim::Kill, 4),
            EntryMode::Dock,
        )
    })
}

/// Ticks until the raid is at `stage`, at most `most`.
pub(super) fn until(
    engine: &mut GameEngine,
    most: u32,
    mut there: impl FnMut(&GameEngine) -> bool,
) -> u32 {
    for t in 0..most {
        if there(engine) {
            return t;
        }
        engine.tick();
    }
    panic!("not within {most} ticks: {:?}", raids(&engine.ecs));
}

pub(super) fn aboard(engine: &GameEngine) -> bool {
    raids(&engine.ecs)
        .iter()
        .any(|r| matches!(r.stage, Stage::Aboard { .. }))
}

#[test]
fn a_raider_craft_clamps_on_over_the_free_airlock_and_they_break_in() {
    let mut engine = station(true);
    let ship = launch_at(&mut engine).unwrap();
    let took = until(&mut engine, 700, aboard);
    assert!(took > 200, "{took}: seen some way off");
    let link = *engine.grids().docks.parent_link(ship).unwrap();
    assert_eq!(link.parent.tile, (21, 8));
    // Nobody opened it for them: it is gone.
    let map = &engine.grids().primary().level(0).unwrap().tile_map;
    assert_eq!(map.tile(21, 8), Some(TileKind::Floor));
    let crew = raids(&engine.ecs)[0].crew.clone();
    assert_eq!(crew.len(), 4);
    until(&mut engine, 200, |engine| {
        crew.iter().any(|&id| {
            let who = by_id(&engine.ecs, id).unwrap();
            engine.ecs.get::<Position>(who).unwrap().grid == GridId::PRIMARY
        })
    });
}

#[test]
fn with_no_airlock_free_they_come_through_a_wall_and_the_air_goes_when_they_do() {
    let mut engine = station(false);
    let ship = launch_at(&mut engine).unwrap();
    let walls = |engine: &GameEngine| {
        let map = &engine.grids().primary().level(0).unwrap().tile_map;
        let all = map.cells().0.iter();
        all.filter(|&&k| k == TileKind::Wall).count()
    };
    let before = walls(&engine);
    until(&mut engine, 700, aboard);
    assert_eq!(walls(&engine), before - 1);
    assert!(engine.grids().docks.parent_link(ship).is_some());
    let link = *engine.grids().docks.parent_link(ship).unwrap();
    let map = &engine.grids().primary().level(0).unwrap().tile_map;
    let (x, y) = link.parent.tile;
    assert_eq!(map.tile(x, y), Some(TileKind::Floor));
    // Their craft plugs the hole for as long as it is there.
    let air = |e: &GameEngine| {
        let atmos = &e.grids().primary().level(0).unwrap().atmos;
        atmos.mix(5, 8).pressure_pa()
    };
    for _ in 0..200 {
        engine.tick();
    }
    assert!(air(&engine) > 80_000, "{}", air(&engine));
    with_grids(&mut engine.ecs, |world, grids| {
        visitors::cast_off(world, grids, ship, &link);
        let away = grids.get_mut(ship).unwrap();
        away.transform.x += 40 * crate::game::grid::TRANSFORM_UNITS_PER_TILE;
    });
    for _ in 0..800 {
        engine.tick();
    }
    assert!(air(&engine) < 40_000, "{}", air(&engine));
}

#[test]
fn nobody_comes_where_there_is_nobody_to_find_or_no_way_in() {
    let mut empty = GameEngine::new(TileMap::filled(6, 6, TileKind::Space));
    assert_eq!(launch_at(&mut empty), None);
    assert_eq!(empty.grids().iter().count(), 1, "no ship either");
}

#[test]
fn beaten_their_craft_is_the_player_s() {
    let mut engine = station(true);
    let ship = launch_at(&mut engine).unwrap();
    until(&mut engine, 700, aboard);
    for id in raids(&engine.ecs)[0].crew.clone() {
        let who = by_id(&engine.ecs, id).unwrap();
        assert!(!allegiance_of(&engine.ecs, who).is_player());
        engine.ecs.get_mut::<Body>(who).unwrap().knocked_ticks = 50;
    }
    engine.tick();
    assert!(raids(&engine.ecs).is_empty());
    assert!(engine.grids().get(ship).unwrap().owner.is_player());
}

#[test]
fn a_raid_goes_on_the_same_after_a_load() {
    let mut engine = station(false);
    launch_at(&mut engine).unwrap();
    for _ in 0..100 {
        engine.tick();
    }
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    for _ in 0..400 {
        engine.tick();
        loaded.tick();
    }
    assert!(!raids(&engine.ecs).is_empty());
    assert_eq!(engine.canonical_hash(), loaded.canonical_hash());
}

#[test]
fn raids_are_ten_days_apart_and_more_however_rich_the_station() {
    let def = Defs::builtin();
    let (menace, day) = (&def.threats.menace, 14_400);
    assert!(menace.calm_ticks >= 3 * day);
    assert!(menace.rest_ticks >= 10 * day);
    // From nothing to setting out, with nothing drawing them.
    let slow = menace.needed / menace.each_minute * 600;
    assert!(menace.rest_ticks + slow <= 15 * 14_400 + 14_400 / 2);
}

#[test]
fn with_charges_or_a_cutter_docked_or_in_suits_they_break_in() {
    for (percent, mode, airlock) in [
        (0, EntryMode::Dock, true),
        (0, EntryMode::Dock, false),
        (0, EntryMode::EvaBoard, true),
        (0, EntryMode::EvaBoard, false),
        (100, EntryMode::Dock, false),
        (100, EntryMode::EvaBoard, true),
    ] {
        let mut engine = station(airlock);
        let mut defs = engine.ecs.resource_mut::<Defs>();
        defs.threats.raid.charge_percent = percent;
        with_grids(&mut engine.ecs, |world, grids| {
            launch_by(world, grids, GridId::PRIMARY, (None, Aim::Kill, 4), mode)
        });
        let breaching = |e: &GameEngine| matches!(raids(&e.ecs)[0].stage, Stage::Breaching { .. });
        until(&mut engine, 900, breaching);
        let took = until(&mut engine, 500, aboard);
        let slow = took > 100;
        assert_eq!(slow, percent == 0, "{mode:?} {airlock}: {took}");
        let at = raids(&engine.ecs)[0].link.parent.tile;
        let map = &engine.grids().primary().level(0).unwrap().tile_map;
        assert_eq!(map.tile(at.0, at.1), Some(TileKind::Floor));
        until(&mut engine, 200, |e| {
            let crew = &raids(&e.ecs).first().expect("in there yet").crew;
            let mut at = crew.iter().filter_map(|&id| {
                let who = by_id(&e.ecs, id)?;
                e.ecs.get::<Position>(who).copied()
            });
            at.any(|at| at.grid == GridId::PRIMARY && at.x < 21 && at.x > 2)
        });
    }
}

#[test]
fn what_raiders_carry_is_worse_than_plain_work_of_one_s_own() {
    use crate::game::crafting::gear::mult;
    use crate::game::defs::Stat;
    let mut engine = station(true);
    launch_at(&mut engine).unwrap();
    let crew = raids(&engine.ecs)[0].crew.clone();
    let mut guns = 0;
    for id in crew {
        let who = by_id(&engine.ecs, id).unwrap();
        for it in crate::game::equipment::carried(&engine.ecs, who) {
            let kind = engine.ecs.get::<crate::game::world::Item>(it.item);
            if kind.unwrap().item_type_id == 85 {
                guns += 1;
                // One fresh from items.ron, or of middling parts, is 1000.
                let damage = mult(&engine.ecs, it.item, Stat::Damage);
                assert!((750..950).contains(&damage), "{damage}");
                assert!(mult(&engine.ecs, it.item, Stat::SpreadMult) > 1050);
            }
        }
    }
    assert_eq!(guns, 4);
}

/// `count` of `kind` on the floor at `at`.
pub(super) fn lay(engine: &mut GameEngine, (x, y): (u16, u16), kind: u16, count: u16) {
    let item = engine.ecs.resource::<Defs>().new_item(kind, count);
    let at = Position::new(GridId::PRIMARY, x, y, 0);
    crate::game::spawn_with_id(&mut engine.ecs, (item, at));
}

/// How many of `kind` there are anywhere.
pub(super) fn count_of(engine: &GameEngine, kind: u16) -> u32 {
    let items = crate::game::read::with::<crate::game::world::Item>(&engine.ecs);
    let items = items.filter(|(_, i)| i.item_type_id == kind);
    items.map(|(_, i)| u32::from(i.stack_count)).sum()
}

#[test]
fn robbers_take_what_is_worth_most_leave_the_unarmed_be_and_are_gone() {
    let mut engine = station(true);
    let crew = crate::game::test_support::crew_entity_at(&mut engine, 5, 8).unwrap();
    // Refined alloy, and steel nobody would come for.
    lay(&mut engine, (10, 5), 100, 10);
    lay(&mut engine, (10, 10), 4, 1);
    let ship = with_grids(&mut engine.ecs, |world, grids| {
        launch_by(
            world,
            grids,
            GridId::PRIMARY,
            (None, Aim::Rob, 2),
            EntryMode::Dock,
        )
    });
    let ship = ship.unwrap();
    let before = engine.grids().next_id();
    until(&mut engine, 700, aboard);
    until(&mut engine, 2600, |e| raids(&e.ecs).is_empty());
    assert_eq!(count_of(&engine, 100), 0, "the alloy went with them");
    assert!(engine.grids().get(ship).is_none(), "and so did their craft");
    assert_eq!(engine.grids().next_id(), before, "its id is not used again");
    assert!(!crate::game::medical::is_downed(&engine.ecs, crew));
    let mut left = crate::game::read::with::<Position>(&engine.ecs);
    assert!(left.all(|(_, at)| at.grid == GridId::PRIMARY));
    let loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(loaded.grids().next_id(), before);
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

/// A station with one hostile outpost on the map, or none.
fn threatened(outpost: bool) -> GameEngine {
    let mut engine = station(true);
    let mut map = engine.ecs.resource_mut::<SectorMap>();
    for site in &mut map.sites {
        if site.kind == SiteKind::HostileOutpost {
            site.kind = SiteKind::Derelict;
        }
    }
    if outpost {
        let home = crate::game::sector::BodyId::HOME_MOON;
        let near = map.sites.iter_mut().filter(|s| s.by == home);
        near.last().unwrap().kind = SiteKind::HostileOutpost;
    }
    engine.ecs.insert_resource(Raids::default());
    engine
}

/// Set the clock to `tick` with the menace as high as it gets.
fn overdue(engine: &mut GameEngine, tick: u64) {
    engine.ecs.resource_mut::<Raids>().menace = 1000;
    engine
        .ecs
        .resource_mut::<crate::game::schedule::TickCount>()
        .0 = tick;
}

#[test]
fn raids_come_only_after_the_calm_and_only_while_an_outpost_stands() {
    let setting_out = |outpost, tick| {
        let mut engine = threatened(outpost);
        overdue(&mut engine, tick);
        for _ in 0..600 {
            engine.tick();
        }
        engine.ecs.resource::<Raids>().coming.clone()
    };
    assert_eq!(setting_out(true, 1000), None, "too early");
    assert_eq!(setting_out(false, 44_000), None, "nobody to send one");
    let coming = setting_out(true, 44_000).unwrap();
    assert_eq!(coming.aim, Aim::Rob, "it never heard of anyone");
    assert!(coming.people >= 3);
}

/// With the outposts near home cleared, one far off sends raids too, but
/// the menace grows much more slowly for it.
#[test]
fn far_outposts_send_raids_seldom_once_the_near_ones_are_gone() {
    let grown = |near: bool| {
        let mut engine = threatened(near);
        if !near {
            let mut map = engine.ecs.resource_mut::<SectorMap>();
            map.sites.last_mut().unwrap().kind = SiteKind::HostileOutpost;
        }
        engine
            .ecs
            .resource_mut::<crate::game::schedule::TickCount>()
            .0 = 44_000;
        for _ in 0..6000 {
            super::menace::brew_alone(&mut engine);
        }
        let menace = engine.ecs.resource::<Raids>().menace;
        overdue(&mut engine, 44_000);
        until(&mut engine, 601, |e| {
            e.ecs.resource::<Raids>().coming.is_some()
        });
        menace
    };
    let (near, far) = (grown(true), grown(false));
    assert!(far > 0 && far * 5 <= near, "{far} of {near}");
}

#[test]
fn a_raid_on_its_way_arrives_and_a_rest_follows_it() {
    let mut engine = threatened(true);
    overdue(&mut engine, 44_000);
    let coming = |e: &GameEngine| e.ecs.resource::<Raids>().coming.is_some();
    until(&mut engine, 601, coming);
    assert_eq!(expected(&engine.ecs), None, "no sensors");
    let took = until(&mut engine, 1900, |e| !raids(&e.ecs).is_empty());
    assert!((1700..=1810).contains(&took), "{took}");
    assert_eq!(expected(&engine.ecs), None);
    for id in raids(&engine.ecs)[0].crew.clone() {
        let who = by_id(&engine.ecs, id).unwrap();
        engine.ecs.get_mut::<Body>(who).unwrap().knocked_ticks = 9000;
    }
    until(&mut engine, 700, |e| raids(&e.ecs).is_empty());
    let raids = engine.ecs.resource::<Raids>();
    assert!(raids.here.is_empty() && raids.rest > 140_000);
    // Beaten, the outpost holds it against them.
    let map = engine.ecs.resource::<SectorMap>();
    let site = map
        .sites
        .iter()
        .find(|s| s.kind == SiteKind::HostileOutpost);
    assert_eq!(site.unwrap().hostile_exposure, 500);
}
