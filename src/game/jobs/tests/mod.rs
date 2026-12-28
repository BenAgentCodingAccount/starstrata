//! Tests of the job board and the dispatcher: crew bring materials to
//! blueprints and build them, nobody's stack is taken, orders come first,
//! and it all runs the same after a save.

use super::*;

mod care;
mod carried;
mod closest;
mod meals;
mod ordered;
mod sources;
mod surgeon;
mod tidy;
use crate::game::blueprint::{cancel_blueprint, place_blueprint, unclaimed_missing};
use crate::game::construction::{SiteAction, Structure};
use crate::game::equipment::{Contents, Equipment};
use crate::game::pawn_orders::{GraceWait, OrderQueue, PawnOrder, GRACE_TICKS};
use crate::game::test_support::*;
use crate::game::world::{Item, TileKind};
use crate::game::GameEngine;

const STEEL: u16 = 4;

/// The test room with nobody possessed and a crew member at (2, 2).
fn room() -> (GameEngine, Entity) {
    let mut engine = engine_with_test_room();
    engine.release_player();
    let who = worker(&mut engine, 2, 2);
    (engine, who)
}

/// A crew member able to carry, at `(x, y)`.
fn worker(engine: &mut GameEngine, x: u16, y: u16) -> Entity {
    spawn_crew_at(engine, x, y);
    let who = crew_entity_at(engine, x, y).unwrap();
    engine.ecs.entity_mut(who).insert(Equipment::default());
    who
}

/// A storage unit at `(x, y)` holding `count` steel; returns the stack.
fn stored_steel(engine: &mut GameEngine, (x, y): (u16, u16), count: u16) -> Entity {
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(x, y, TileKind::Storage).unwrap();
    crate::game::storage::spawn_units(&mut engine.ecs);
    let unit = crate::game::storage::unit_at(&engine.ecs, Position::primary(x, y)).unwrap();
    let item = engine.defs().new_item(STEEL, count);
    let item = engine.spawn_with_id(item);
    engine.ecs.entity_mut(unit).insert(Contents(vec![item]));
    item
}

fn blueprint(engine: &mut GameEngine, (x, y): (u16, u16), action: SiteAction) -> Entity {
    let grids = std::mem::take(engine.grids_mut());
    let at = Position::primary(x, y);
    let bp = place_blueprint(&mut engine.ecs, &grids, at, action, true);
    *engine.grids_mut() = grids;
    bp.unwrap()
}

fn wall() -> SiteAction {
    SiteAction::Build(Structure::Wall)
}

fn job(engine: &GameEngine, who: Entity) -> Option<JobAssignment> {
    engine.ecs.get::<JobAssignment>(who).copied()
}

fn claims(engine: &mut GameEngine) -> Vec<ReservedFor> {
    let mut q = engine.ecs.query::<&ReservedFor>();
    q.iter(&engine.ecs).copied().collect()
}

fn count(engine: &GameEngine, item: Entity) -> Option<u16> {
    engine.ecs.get::<Item>(item).map(|i| i.stack_count)
}

fn tile(engine: &GameEngine, x: u16, y: u16) -> TileKind {
    engine.tile_map().tile(x, y).unwrap()
}

/// Tick until `done`, at most `ticks` times; whether it came.
fn until(
    engine: &mut GameEngine,
    ticks: u32,
    mut done: impl FnMut(&mut GameEngine) -> bool,
) -> bool {
    for _ in 0..ticks {
        if done(engine) {
            return true;
        }
        engine.tick();
    }
    done(engine)
}

/// Tick until `who` carries what they are hauling.
fn until_carrying(engine: &mut GameEngine, who: Entity) {
    let carrying = |e: &mut GameEngine| job(e, who).is_some_and(|j| j.stage == JobStage::Deliver);
    assert!(until(engine, 400, carrying), "never picked it up");
}

#[test]
fn an_idle_crew_member_brings_exactly_what_is_needed_and_builds_it() {
    let (mut engine, who) = room();
    let steel = stored_steel(&mut engine, (7, 2), 5);
    blueprint(&mut engine, (3, 6), wall());
    engine.tick();
    let taken = job(&engine, who).expect("a job off the board");
    assert!(matches!(
        taken.job,
        JobKind::HaulToBlueprint {
            item_type: STEEL,
            count: 1,
            ..
        }
    ));
    until_carrying(&mut engine, who);
    assert_eq!(count(&engine, steel), Some(4), "one split off, four left");
    assert_eq!(held(&engine, who, STEEL), 1);
    assert_eq!(
        claims(&mut engine)[0].hauler,
        Some(engine.ecs.get::<PersistId>(who).unwrap().0)
    );
    assert!(
        until(&mut engine, 1500, |e| tile(e, 3, 6) == TileKind::Wall),
        "the wall goes up"
    );
    assert_eq!(held(&engine, who, STEEL), 0);
    assert!(claims(&mut engine).is_empty());
    assert_eq!(sites_at(&mut engine, 3, 6), 0);
    engine.tick();
    assert_eq!(job(&engine, who), None, "nothing left to do");
}

#[test]
fn two_haulers_never_take_one_stack_for_two_blueprints() {
    let (mut engine, a) = room();
    let b = worker(&mut engine, 8, 8);
    let item = engine.defs().new_item(STEEL, 1);
    engine.spawn_with_id((Position::primary(8, 2), item));
    let first = blueprint(&mut engine, (3, 6), wall());
    let second = blueprint(&mut engine, (6, 6), wall());
    for _ in 0..1500 {
        engine.tick();
        let steel: u16 = {
            let mut q = engine.ecs.query::<&Item>();
            q.iter(&engine.ecs)
                .filter(|i| i.item_type_id == STEEL)
                .map(|i| i.stack_count)
                .sum()
        };
        let walls = [(3, 6), (6, 6)]
            .iter()
            .filter(|&&(x, y)| tile(&engine, x, y) == TileKind::Wall)
            .count();
        let sites = sites_at(&mut engine, 3, 6) + sites_at(&mut engine, 6, 6);
        assert_eq!(
            usize::from(steel) + walls + sites,
            1,
            "one steel, used once"
        );
        let fetching: Vec<u64> = [a, b]
            .iter()
            .filter_map(|&w| job(&engine, w))
            .filter(|j| j.stage == JobStage::Deliver)
            .filter_map(|j| match j.job {
                JobKind::HaulToBlueprint { source_item, .. } => Some(source_item),
                JobKind::WorkSite { .. }
                | JobKind::RefuelReactor { .. }
                | JobKind::RefineOre { .. }
                | JobKind::Fabricate { .. }
                | JobKind::ManSensors { .. }
                | JobKind::Stock { .. }
                | JobKind::Eat { .. }
                | JobKind::FightFire { .. }
                | JobKind::Arm { .. }
                | JobKind::Treat { .. }
                | JobKind::CarryToBed { .. }
                | JobKind::LieDown { .. }
                | JobKind::Farm { .. }
                | JobKind::Body { .. }
                | JobKind::TakeOff { .. }
                | JobKind::HaulToStockpile { .. } => None,
            })
            .collect();
        assert!(fetching.len() < 2, "one stack, one hauler");
    }
    let built = [(3, 6), (6, 6)].map(|(x, y)| tile(&engine, x, y) == TileKind::Wall);
    assert_eq!(built.iter().filter(|&&b| b).count(), 1, "{built:?}");
    let left = if built[0] { second } else { first };
    let missing = unclaimed_missing(&engine.ecs, left).into_iter();
    assert!(missing.map(|n| (n.pick.item(), n.count)).eq([(STEEL, 1)]));
    assert_eq!(job(&engine, a), None);
    assert_eq!(job(&engine, b), None);
}

#[test]
fn an_order_drops_the_job_and_the_wait_after_it_comes_before_the_board() {
    let (mut engine, who) = room();
    stored_steel(&mut engine, (7, 2), 5);
    blueprint(&mut engine, (3, 6), wall());
    until_carrying(&mut engine, who);
    assert!(engine.order(who, PawnOrder::Move(Position::primary(2, 2))));
    engine.tick();
    assert_eq!(job(&engine, who), None, "the order comes first");
    assert!(
        claims(&mut engine).is_empty(),
        "what they carry is no longer set aside"
    );
    assert_eq!(held(&engine, who, STEEL), 1);
    assert!(until(&mut engine, 400, |e| e
        .ecs
        .get::<OrderQueue>(who)
        .is_none()));
    assert!(engine.ecs.get::<GraceWait>(who).is_some());
    for _ in 0..GRACE_TICKS {
        assert_eq!(job(&engine, who), None, "waits out the grace");
        engine.tick();
    }
    assert!(
        until(&mut engine, 5, |e| job(e, who).is_some()),
        "then back to the board"
    );
}

#[test]
fn cancelling_a_blueprint_mid_haul_ends_the_job_and_frees_the_stack() {
    let (mut engine, who) = room();
    stored_steel(&mut engine, (7, 2), 5);
    let bp = blueprint(&mut engine, (3, 6), wall());
    until_carrying(&mut engine, who);
    cancel_blueprint(&mut engine.ecs, bp);
    assert!(claims(&mut engine).is_empty());
    engine.tick();
    assert_eq!(job(&engine, who), None);
    assert_eq!(held(&engine, who, STEEL), 1, "they keep what they carried");
}

#[test]
fn the_same_start_hauls_the_same_way_saved_or_not() {
    let start = || {
        let (mut engine, _) = room();
        worker(&mut engine, 8, 8);
        stored_steel(&mut engine, (7, 2), 5);
        blueprint(&mut engine, (3, 6), SiteAction::Build(Structure::Door));
        blueprint(&mut engine, (6, 6), wall());
        engine
    };
    let (mut a, mut b) = (start(), start());
    for _ in 0..40 {
        a.tick();
        b.tick();
    }
    assert_eq!(a.canonical_hash(), b.canonical_hash());
    let mut loaded = GameEngine::from_sim_state(&a.sim_state()).unwrap();
    for _ in 0..600 {
        a.tick();
        loaded.tick();
    }
    assert_eq!(a.canonical_hash(), loaded.canonical_hash());
    assert_eq!(tile(&a, 6, 6), TileKind::Wall);
    assert_eq!(tile(&a, 3, 6), TileKind::Door);
}
