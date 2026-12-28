//! Where the board fetches from: only stacks on the player's grids that
//! crew can walk to, so a job is never pinned to a stack nobody can reach
//! while one they can lies elsewhere.

use super::*;
use crate::game::grid::{GridId, GridOwner, GridTransform};
use crate::game::level::{Level, Levels};
use crate::game::power::fuel::ReactorFuel;
use crate::game::world::{Decoration, TileMap};

const FUEL: u16 = 95;

/// Another grid, out of reach of the test room (nothing docks it), with
/// `owner`.
fn far_grid(engine: &mut GameEngine, owner: GridOwner) -> GridId {
    let map = TileMap::filled(6, 6, TileKind::Floor);
    let at = GridTransform::at_tile(40, 0, 0);
    let grid = engine
        .grids_mut()
        .spawn_grid(Levels::single(Level::new(map)), at, false);
    engine.grids_mut().get_mut(grid).unwrap().owner = owner;
    grid
}

/// A loose stack of `count` of `kind` lying at `at`.
fn loose(engine: &mut GameEngine, kind: u16, count: u16, at: Position) -> u64 {
    let item = engine.defs().new_item(kind, count);
    let item = engine.spawn_with_id((item, at));
    engine.ecs.get::<PersistId>(item).unwrap().0
}

/// The jobs on the board now.
fn board(engine: &mut GameEngine) -> Vec<JobKind> {
    let grids = std::mem::take(engine.grids_mut());
    let jobs = board::open_jobs(&engine.ecs, &grids);
    *engine.grids_mut() = grids;
    jobs
}

/// Where the board's hauls for blueprints fetch from.
fn haul_sources(engine: &mut GameEngine) -> Vec<Position> {
    let jobs = board(engine);
    let sources = jobs.into_iter().filter_map(|job| match job {
        JobKind::HaulToBlueprint { source, .. } => Some(source),
        _ => None,
    });
    sources.collect()
}

/// An empty reactor in the test room, on (5..=6, 5..=6).
fn empty_reactor(engine: &mut GameEngine) {
    let at = Position::primary(5, 5);
    engine.spawn_with_id((at, Decoration { kind: 1 }, ReactorFuel(0)));
}

#[test]
fn a_station_blueprint_never_fetches_from_a_derelict() {
    let (mut engine, _) = room();
    let derelict = far_grid(&mut engine, GridOwner::Neutral);
    // As the crow flies, in each grid's own tiles, right beside the wall.
    loose(&mut engine, STEEL, 5, Position::new(derelict, 3, 4, 0));
    blueprint(&mut engine, (3, 6), wall());
    assert_eq!(haul_sources(&mut engine), [], "nothing to fetch it from");
    // Steel of the station's own, though farther, is what they fetch.
    loose(&mut engine, STEEL, 5, Position::primary(8, 8));
    assert_eq!(haul_sources(&mut engine), [Position::primary(8, 8)]);
}

#[test]
fn a_stack_walled_off_is_passed_over_for_one_crew_can_reach() {
    let (mut engine, who) = room();
    // A pocket at (8, 1), walled off from the room.
    for (x, y) in [(7, 1), (8, 2)] {
        engine
            .base_level_mut()
            .tile_map
            .set_tile(x, y, TileKind::Wall)
            .unwrap();
    }
    loose(&mut engine, STEEL, 5, Position::primary(8, 1));
    let reachable = Position::primary(1, 8);
    loose(&mut engine, STEEL, 5, reachable);
    blueprint(&mut engine, (6, 3), wall());
    assert_eq!(haul_sources(&mut engine), [reachable]);
    engine.tick();
    let taken = job(&engine, who).expect("the haul is taken");
    assert!(matches!(taken.job, JobKind::HaulToBlueprint { source, .. } if source == reachable));
}

/// A locker reached only from behind can't be used: what is in it is no
/// source, and nothing waits on it.
#[test]
fn steel_in_a_locker_with_only_its_back_open_is_not_fetched() {
    use crate::game::heading::Heading;
    let (mut engine, who) = room();
    stored_steel(&mut engine, (8, 8), 5);
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(8, 7, TileKind::Wall).unwrap();
    map.set_tile(8, 8, TileKind::Locker).unwrap();
    let locker = |facing| Some(crate::game::storage::Stands(TileKind::Locker, facing));
    let at = Position::primary(8, 8);
    crate::game::storage::sync_tile(&mut engine.ecs, at, locker(Heading::E));
    blueprint(&mut engine, (3, 6), wall());
    assert_eq!(haul_sources(&mut engine), []);
    engine.tick();
    assert!(job(&engine, who).is_none());
    // Turned round, it is.
    crate::game::storage::sync_tile(&mut engine.ecs, at, locker(Heading::W));
    assert_eq!(haul_sources(&mut engine), [at]);
}

#[test]
fn a_reactor_never_waits_on_fuel_out_of_reach_nor_holds_up_other_jobs() {
    let (mut engine, who) = room();
    empty_reactor(&mut engine);
    // Fuel on a ship of the player's that is not docked: out of reach.
    let ship = far_grid(&mut engine, GridOwner::Player);
    loose(&mut engine, FUEL, 2, Position::new(ship, 1, 1, 0));
    stored_steel(&mut engine, (8, 7), 5);
    blueprint(&mut engine, (3, 6), wall());
    let jobs = board(&mut engine);
    assert!(
        !jobs
            .iter()
            .any(|j| matches!(j, JobKind::RefuelReactor { .. })),
        "{jobs:?}"
    );
    engine.tick();
    let taken = job(&engine, who).expect("the station's job is taken");
    assert!(matches!(taken.job, JobKind::HaulToBlueprint { .. }));
    // Fuel on the station is fetched.
    let (mut engine, _) = room();
    empty_reactor(&mut engine);
    let ship = far_grid(&mut engine, GridOwner::Player);
    loose(&mut engine, FUEL, 2, Position::new(ship, 1, 1, 0));
    let here = Position::primary(1, 8);
    loose(&mut engine, FUEL, 1, here);
    let jobs = board(&mut engine);
    assert!(
        jobs.iter()
            .any(|j| matches!(*j, JobKind::RefuelReactor { source, .. } if source == here)),
        "{jobs:?}"
    );
}

#[test]
fn only_as_many_jobs_are_worked_out_as_somebody_wants() {
    let (mut engine, _) = room();
    loose(&mut engine, STEEL, 5, Position::primary(8, 8));
    for x in [2, 4, 6] {
        blueprint(&mut engine, (x, 6), wall());
    }
    let all = board(&mut engine);
    assert_eq!(all.len(), 3);
    let mut offered = Vec::new();
    board::offer_jobs(&engine.ecs, engine.grids(), |job| {
        offered.push(job);
        offered.len() < 2
    });
    assert_eq!(offered, all[..2]);
}

#[test]
fn what_is_cut_off_from_one_place_is_still_found_from_another() {
    let (mut engine, _) = room();
    // A wall right across: steel on the one side, plans on both.
    let map = &mut engine.base_level_mut().tile_map;
    for x in 1..map.width() - 1 {
        map.set_tile(x, 4, TileKind::Wall).unwrap();
    }
    let steel = Position::primary(8, 8);
    loose(&mut engine, STEEL, 5, steel);
    for at in [(2, 2), (5, 2), (3, 6), (7, 2), (6, 6)] {
        blueprint(&mut engine, at, wall());
    }
    assert_eq!(haul_sources(&mut engine), [steel, steel]);
}
