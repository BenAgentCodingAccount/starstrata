use super::*;
use crate::game::construction::{SiteAction, Structure as S};
use crate::game::power::fuel::ReactorFuel;
use crate::game::world::PlayerCommand;
use crate::game::GameEngine;

const STATION: GridId = GridId::PRIMARY;
/// The Space tile outside the station's own airlock.
const OUTSIDE: (u16, u16) = (61, 90);

fn at(grid: GridId, (x, y): (u16, u16)) -> Position {
    Position::new(grid, x, y, 0)
}

/// The demo with a frame built at [`OUTSIDE`], and the ship it became.
fn framed() -> (GameEngine, GridId) {
    let mut engine = GameEngine::new_demo_scene();
    build(&mut engine, at(STATION, OUTSIDE), S::ShipFrame);
    engine.tick();
    let ship = engine.grids().iter().find(|g| g.unfinished);
    let id = ship.expect("the frame became a ship").id;
    (engine, id)
}

/// Build `what` at `at` there and then.
fn build(engine: &mut GameEngine, at: Position, what: S) {
    with_grids(&mut engine.ecs, |world, grids| {
        let level = grids.get_mut(at.grid).unwrap().level_mut(at.z).unwrap();
        let kind = world.resource::<Defs>().structure(what).becomes;
        let bare = matches!(kind, TileKind::Engine | TileKind::ShipFrame);
        level.tile_map.set_subfloor(at.x, at.y, !bare).unwrap();
        level.tile_map.set_tile(at.x, at.y, kind).unwrap();
        settle_changed_tile(world, &mut level.tile_map, at);
        level.atmos.notify_tile_change();
    });
}

/// The ship's airlock.
fn lock(engine: &GameEngine, ship: GridId) -> (u16, u16) {
    engine.grids().docks.parent_link(ship).unwrap().child.tile
}

#[test]
fn a_frame_goes_outside_a_free_airlock_and_nowhere_else() {
    let mut engine = GameEngine::new_demo_scene();
    let action = SiteAction::Build(S::ShipFrame);
    let mut can = |p: (u16, u16)| {
        with_grids(&mut engine.ecs, |world, grids| {
            crate::game::blueprint::can_be_done(world, grids, at(STATION, p), action)
        })
    };
    assert!(can(OUTSIDE));
    assert!(!can((60, 90)), "not against the airlock");
    assert!(!can((61, 91)), "a wall");
    assert!(
        !can((crate::game::demo_scene::STATION_PORT.0 + 1, 90)),
        "the shuttle is docked there"
    );
}

#[test]
fn it_becomes_a_ship_docked_there_that_does_not_leave_yet() {
    let (mut engine, id) = framed();
    let ship = engine.grids().get(id).unwrap();
    assert_eq!(
        (ship.name.as_str(), ship.owner),
        ("Heron", GridOwner::Player)
    );
    let (x, y) = lock(&engine, id);
    assert_eq!(
        tile(engine.grids(), at(id, (x, y))),
        Some(TileKind::Airlock)
    );
    assert_eq!(
        tile(engine.grids(), at(id, (x - 1, y))),
        Some(TileKind::Floor)
    );
    assert_eq!(
        tile(engine.grids(), at(STATION, OUTSIDE)),
        Some(TileKind::Space)
    );
    // West of the station, as its airlock faces.
    let of = engine.grids().get(id).unwrap().transform;
    let tiles = crate::game::TRANSFORM_UNITS_PER_TILE;
    assert_eq!(of.x / tiles + i64::from(x), i64::from(OUTSIDE.0));
    assert_eq!(of.y / tiles + i64::from(y), i64::from(OUTSIDE.1));
    assert!(engine.launch_ship(id).is_err());
    // Saved and loaded, it is the same.
    let state = engine.sim_state();
    let loaded = GameEngine::from_sim_state(&state).unwrap();
    assert!(loaded.grids().get(id).unwrap().unfinished);
    for _ in 0..50 {
        engine.tick();
    }
    assert!(engine.grids().docks.parent_link(id).is_some());
}

#[test]
fn taken_down_whole_it_is_gone() {
    let (mut engine, id) = framed();
    let map = &mut engine
        .grids_mut()
        .get_mut(id)
        .unwrap()
        .level_mut(0)
        .unwrap();
    let size = map.tile_map.width();
    for y in 0..size {
        for x in 0..size {
            map.tile_map.set_tile(x, y, TileKind::Space).unwrap();
        }
    }
    engine
        .ecs
        .get_resource_or_insert_with(ChangedTiles::default)
        .0
        .push(at(id, (3, 3)));
    engine.tick();
    assert!(engine.grids().get(id).is_none());
}

/// Fit out the ship `id` as a small one that can fly: a closed hull five
/// tiles across, and what [`launch`] asks for.
fn fit_out(engine: &mut GameEngine, id: GridId) {
    let (x, y) = lock(engine, id);
    for c in x - 6..=x {
        for r in y - 3..=y + 3 {
            let edge = c == x - 6 || c == x || r == y - 3 || r == y + 3;
            if (c, r) != (x, y) {
                build(
                    engine,
                    at(id, (c, r)),
                    if edge { S::Wall } else { S::Floor },
                );
            }
        }
    }
    build(engine, at(id, (x - 5, y - 2)), S::Helm);
    for r in y - 3..=y + 3 {
        let level = engine.grids_mut().get_mut(id).unwrap().level_mut(0);
        let map = &mut level.unwrap().tile_map;
        let cable = crate::game::world::SubfloorKind::Cable;
        map.set_laid(x - 4, r, map.laid(x - 4, r).with(cable))
            .unwrap();
    }
    let engine_at = at(id, (x - 4, y + 4));
    build(engine, engine_at, S::Engine);
    use crate::game::world::Decoration;
    let reactor = (
        at(id, (x - 3, y)),
        Decoration { kind: 1 },
        ReactorFuel(1000),
    );
    crate::game::spawn_with_id(&mut engine.ecs, reactor);
    engine.tick();
}

#[test]
fn it_is_launched_once_it_has_all_it_needs_and_then_flies() {
    let (mut engine, id) = framed();
    engine.release_player();
    assert!(engine.look_at_grid(id));
    fit_out(&mut engine, id);
    let view = engine.ship_view().unwrap();
    assert!(view.is_ready(), "{:?}", view.checks);
    assert_eq!(view.open, Some(false), "its hull is closed");
    // At its helm, still being built.
    let (x, y) = lock(&engine, id);
    let helm = (x - 5, y - 2);
    let pilot = people(&engine.ecs).next().unwrap().id();
    engine.ecs.entity_mut(pilot).insert((
        at(id, (x - 5, y - 1)),
        crate::game::world::Piloting::new(id, 0, helm),
    ));
    let undock = |engine: &mut GameEngine| {
        engine.enqueue_for(pilot, PlayerCommand::Undock);
        engine.tick();
        engine.grids().docks.parent_link(id).is_none()
    };
    assert!(!undock(&mut engine), "not launched yet");
    engine.launch_ship(id).unwrap();
    assert_eq!(engine.ship_view(), None);
    assert!(undock(&mut engine));
    let from = engine.grids().get(id).unwrap().transform.x;
    let away = PlayerCommand::Helm {
        forward: 0,
        strafe: -1,
        turn: 0,
    };
    engine.enqueue_for(pilot, away);
    engine.tick();
    assert!(engine.grids().get(id).unwrap().transform.x < from);
}

#[test]
fn the_stations_air_fills_a_closed_hull_through_the_airlocks() {
    let (mut engine, id) = framed();
    engine.release_player();
    assert!(engine.look_at_grid(id));
    assert!(engine.open_ship(id).is_err(), "open to space");
    fit_out(&mut engine, id);
    let hull = |e: &GameEngine| e.ship_view().unwrap().checks.last().unwrap().done;
    assert!(!hull(&engine));
    engine.open_ship(id).unwrap();
    assert_eq!(engine.ship_view().unwrap().open, Some(true));
    let ticks = (0..3000).find(|_| {
        engine.tick();
        hull(&engine)
    });
    assert!(ticks.is_some(), "it has good air");
    engine.open_ship(id).unwrap();
    assert_eq!(engine.ship_view().unwrap().open, Some(false));
    // Now crew work aboard as they are, and fuel its reactor unasked.
    let world = &mut engine.ecs;
    let mut tanks = world.query::<(&mut ReactorFuel, &Position)>();
    let mut tanks = tanks.iter_mut(world);
    let mut fuel = tanks.find(|(_, at)| at.grid == id).unwrap().0;
    fuel.0 = 0;
    let fuelled = (0..3000).any(|_| {
        engine.tick();
        engine.ship_view().unwrap().is_ready()
    });
    assert!(fuelled, "its engine has power");
}

/// A docked hull without air is no way through for anyone in plain clothes,
/// and nobody unseals it: the station keeps its air.
#[test]
fn nobody_lets_the_stations_air_out_into_a_bare_frame() {
    let (engine, id) = framed();
    let (grids, defs) = (engine.grids(), engine.defs());
    let link = grids.docks.parent_link(id).unwrap();
    assert!(dock::lets_air_out(grids, link));
    for side in [link.parent, link.child] {
        let lock = side.position();
        assert!(!crate::game::airlock::crew_would_open(grids, defs, lock));
        assert!(crate::game::spacewalk::through_lock(grids, defs, lock));
    }
}

/// The ship holds the station's last free airlock: whoever is out gets back
/// only through it, so its last wall goes up from within, once they are in.
#[test]
fn the_last_wall_of_the_hull_shuts_nobody_out() {
    use crate::game::jobs::outside::{way_in, Outing};
    let (mut engine, id) = framed();
    fit_out(&mut engine, id);
    let (x, y) = lock(&engine, id);
    let gap = at(id, (x - 6, y));
    build(&mut engine, gap, S::Floor);
    let action = SiteAction::Build(S::Wall);
    let grids = std::mem::take(engine.grids_mut());
    crate::game::blueprint::place_blueprint(&mut engine.ecs, &grids, gap, action, true).unwrap();
    *engine.grids_mut() = grids;
    let shuts = |e: &GameEngine| way_in::shuts_out(&e.ecs, e.grids(), action, gap);
    let who = |e: &GameEngine| crate::game::read::with::<Outing>(&e.ecs).count();
    assert!(!shuts(&engine), "nobody is out");
    for _ in 0..6000 {
        engine.tick();
        if tile(engine.grids(), gap) == Some(TileKind::Wall) && who(&engine) == 0 {
            break;
        }
    }
    assert_eq!(tile(engine.grids(), gap), Some(TileKind::Wall));
    assert_eq!(who(&engine), 0, "all are back in");
    // And with somebody left out there, it would.
    build(&mut engine, gap, S::Floor);
    let someone = crate::game::read::with::<crate::game::test_room::Crew>(&engine.ecs)
        .map(|(e, _)| e.id())
        .next()
        .unwrap();
    let outside = at(id, (x - 7, y));
    engine
        .ecs
        .entity_mut(someone)
        .insert((outside, Outing::default()));
    assert!(shuts(&engine));
    let other = at(id, (x - 5, y + 1));
    let within = |a| way_in::shuts_out(&engine.ecs, engine.grids(), action, a);
    assert!(!within(other), "there is a way round it");
}
