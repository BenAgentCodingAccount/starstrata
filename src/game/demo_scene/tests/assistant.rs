//! Whoever the demo starts in is an Assistant, one of the crew: let go of,
//! they work, keep their shifts and look after themselves like the rest.

use crate::game::construction::{SiteAction, Structure};
use crate::game::equipment::{EquipSlot, Equipment};
use crate::game::jobs::{JobAssignment, JobKind};
use crate::game::pawn_orders::PawnOrder;
use crate::game::routine::CrewRole;
use crate::game::test_support::*;
use crate::game::world::Routine;

/// The demo with nobody possessed and only the Assistant aboard.
fn alone() -> (GameEngine, Entity) {
    let mut engine = GameEngine::new_demo_scene();
    let who = engine.player().unwrap();
    for other in station_crew(&engine) {
        engine.ecs.despawn(other);
    }
    engine.release_player();
    (engine, who)
}

fn at(engine: &GameEngine, who: Entity) -> Position {
    *engine.ecs.get::<Position>(who).unwrap()
}

/// Every kind of job they take in `ticks`, in the order they first do.
fn jobs(engine: &mut GameEngine, who: Entity, ticks: u32) -> Vec<JobKind> {
    let mut seen: Vec<JobKind> = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        if let Some(a) = engine.ecs.get::<JobAssignment>(who) {
            let kind = std::mem::discriminant(&a.job);
            if !seen.iter().any(|j| std::mem::discriminant(j) == kind) {
                seen.push(a.job);
            }
        }
    }
    seen
}

#[test]
fn the_starter_is_an_assistant_in_every_way() {
    let engine = GameEngine::new_demo_scene();
    let who = engine.player().unwrap();
    assert!(engine.ecs.get::<Crew>(who).is_some());
    let name = crate::game::names::full_name(&engine.ecs, who);
    assert!(name.ends_with(" (Assistant)"), "{name}");
    let routine = engine.ecs.get::<Routine>(who).unwrap();
    let def = engine.defs().routine(routine.def_index).unwrap();
    assert_eq!(def.role, CrewRole::Assistant);
    let skills = engine.ecs.get::<crate::game::skills::Skills>(who).unwrap();
    assert!(skills.0.iter().all(|&level| level == 2), "{skills:?}");
    let worn = engine.ecs.get::<Equipment>(who).unwrap();
    let id = engine.ecs.get::<Item>(worn.get(EquipSlot::Id).unwrap());
    let card = engine.defs().item_name(id.unwrap().item_type_id);
    assert_eq!(card, "Assistant ID");
}

#[test]
fn let_go_of_they_haul_build_refine_and_tidy() {
    let (mut engine, who) = alone();
    let spot = Position::primary(94, 90);
    let wall = SiteAction::Build(Structure::Wall);
    assert_eq!(engine.place_line(spot, spot, wall, None, &[]), 1);
    let ore = engine.defs().new_item(96, 3);
    engine.spawn_with_id((Position::primary(95, 101), ore));
    let seen = jobs(&mut engine, who, 2500);
    let did = |f: fn(&JobKind) -> bool| seen.iter().any(f);
    assert!(
        did(|j| matches!(j, JobKind::HaulToBlueprint { .. })),
        "{seen:?}"
    );
    assert!(did(|j| matches!(j, JobKind::WorkSite { .. })), "{seen:?}");
    assert!(did(|j| matches!(j, JobKind::RefineOre { .. })), "{seen:?}");
    assert!(
        did(|j| matches!(j, JobKind::HaulToStockpile { .. })),
        "{seen:?}"
    );
    assert_eq!(engine.tile_map().tile(94, 90), Some(TileKind::Wall));
}

#[test]
fn an_order_comes_before_their_job() {
    let (mut engine, who) = alone();
    let taken = |e: &GameEngine| e.ecs.get::<JobAssignment>(who).is_some();
    // Ore by the refinery room's stockpile wants putting away.
    let ore = engine.defs().new_item(97, 3);
    engine.spawn_with_id((Position::primary(92, 94), ore));
    engine.tick();
    engine.tick();
    assert!(taken(&engine));
    let to = Position::primary(100, 90);
    assert!(engine.order_now(who, PawnOrder::Move(to)));
    engine.tick();
    assert!(!taken(&engine));
    for _ in 0..200 {
        if at(&engine, who) == to {
            return;
        }
        engine.tick();
        assert!(!taken(&engine) || at(&engine, who) == to);
    }
    panic!("never got there");
}

#[test]
fn with_nothing_to_do_they_keep_their_shifts() {
    let (mut engine, who) = alone();
    // Nothing to tidy: nowhere to put it.
    clear_stockpiles(&mut engine);
    crate::game::test_support::know_every_site(&mut engine);
    let free = crate::game::clock::Schedule([crate::game::clock::Slot::Free; 24]);
    // They have had their fill of fun.
    let fun = crate::game::fun::Fun {
        level: crate::game::fun::FULL,
        at: None,
    };
    engine.ecs.entity_mut(who).insert((free, fun));
    for _ in 0..299 {
        engine.tick();
    }
    let bunk = engine.defs().routine(4).unwrap().home;
    let here = at(&engine, who);
    let off = here.x.abs_diff(bunk.x) + here.y.abs_diff(bunk.y);
    assert!(off <= crate::game::routine::WANDER_RADIUS, "at {here:?}");
}

#[test]
fn they_get_out_of_a_vacuum() {
    let (mut engine, who) = alone();
    // In the chamber of the west airlock, open to space.
    let open = TileState::Airlock { sealed: false };
    engine.tile_map_mut().set_state(62, 90, open).unwrap();
    engine.ecs.entity_mut(who).insert(Position::primary(64, 90));
    for _ in 0..100 {
        engine.tick();
    }
    assert!(
        at(&engine, who).x > 39,
        "through the door: {:?}",
        at(&engine, who)
    );
    let mix = engine
        .base_level()
        .atmos
        .mix(at(&engine, who).x, at(&engine, who).y);
    assert_eq!(crate::game::look::BadAir::of(engine.defs(), &mix), None);
}
