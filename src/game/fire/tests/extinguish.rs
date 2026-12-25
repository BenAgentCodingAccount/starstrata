//! Putting fires out: spraying, and crew who do so unasked.

use super::*;
use crate::game::fire::extinguish::{extinguisher_of, on_players_grids, spray, Sprays};
use crate::game::fire::tiles::{fire_at, kindle};
use crate::game::jobs::{JobAssignment, JobKind};
use crate::game::schedule::with_grids;
use crate::game::world::PlayerCommand;

const EXTINGUISHER: u16 = 135;

/// A fire of its own on `(x, y)`.
fn light(engine: &mut GameEngine, (x, y): (u16, u16)) {
    let at = Position::primary(x, y);
    let lit = with_grids(&mut engine.ecs, |world, grids| {
        kindle(world, grids, at, true)
    });
    assert!(lit);
}

fn burning(engine: &mut GameEngine) -> usize {
    with_grids(&mut engine.ecs, |world, grids| {
        on_players_grids(world, grids).len()
    })
}

/// Someone at `(x, y)` with a body.
fn crew(engine: &mut GameEngine, (x, y): (u16, u16)) -> bevy_ecs::entity::Entity {
    spawn_crew_at(engine, x, y);
    let who = crew_entity_at(engine, x, y).unwrap();
    let body = Body::whole(BloodType::default());
    let hands = crate::game::equipment::Equipment::default();
    engine.ecs.entity_mut(who).insert((body, hands));
    who
}

fn sprays(engine: &mut GameEngine, who: bevy_ecs::entity::Entity, (x, y): (u16, u16)) -> bool {
    with_grids(&mut engine.ecs, |world, grids| {
        spray(world, grids, who, Position::primary(x, y))
    })
}

#[test]
fn a_spray_puts_out_the_tile_and_those_beside_it_in_reach_only() {
    let mut engine = room();
    let who = crew(&mut engine, (5, 5));
    light(&mut engine, (8, 5));
    light(&mut engine, (8, 6));
    light(&mut engine, (10, 5));
    let item = drop_item(&mut engine, BOX, (8, 4));
    set_alight(&mut engine.ecs, item);
    assert!(!sprays(&mut engine, who, (8, 5)), "nothing to spray with");

    let at = Position::primary(5, 5);
    crate::game::equipment::stock::hand(&mut engine.ecs, who, at, EXTINGUISHER, 1);
    assert!(extinguisher_of(&engine.ecs, who).is_some());
    assert!(!sprays(&mut engine, who, (9, 5)), "too far");
    assert!(sprays(&mut engine, who, (8, 5)));
    assert!(fire_at(&engine.ecs, Position::primary(8, 5)).is_none());
    assert!(fire_at(&engine.ecs, Position::primary(8, 6)).is_none());
    assert!(engine.ecs.get::<Burning>(item).is_none());
    assert!(fire_at(&engine.ecs, Position::primary(10, 5)).is_some());
    assert_eq!(engine.ecs.get::<Heading>(who), Some(&Heading::E));
    assert_eq!(engine.ecs.resource::<Sprays>().0.len(), 1);
}

#[test]
fn it_cools_the_air() {
    let mut engine = room();
    let who = crew(&mut engine, (5, 5));
    let at = Position::primary(5, 5);
    crate::game::equipment::stock::hand(&mut engine.ecs, who, at, EXTINGUISHER, 1);
    let hot = |engine: &GameEngine| {
        let level = engine.grids().get(at.grid).unwrap().level(0).unwrap();
        level.atmos.mix(7, 5).temperature
    };
    let grids = engine.grids_mut();
    let level = grids.get_mut(at.grid).unwrap().level_mut(0).unwrap();
    level.atmos.add_heat(7, 5, 30_000);
    let before = hot(&engine);
    assert!(sprays(&mut engine, who, (7, 5)));
    assert!(hot(&engine) < before - 10_000, "{before} {}", hot(&engine));
}

#[test]
fn the_player_sprays_with_a_command() {
    let mut engine = room();
    let who = crew(&mut engine, (5, 5));
    let at = Position::primary(5, 5);
    crate::game::equipment::stock::hand(&mut engine.ecs, who, at, EXTINGUISHER, 1);
    light(&mut engine, (7, 5));
    engine.enqueue_for(who, PlayerCommand::Spray { dx: 2, dy: 0 });
    engine.tick();
    assert_eq!(burning(&mut engine), 0);
}

#[test]
fn crew_fetch_an_extinguisher_and_put_a_fire_out() {
    let mut engine = room();
    let who = crew(&mut engine, (3, 3));
    drop_item(&mut engine, EXTINGUISHER, (4, 8));
    for at in [(18, 5), (19, 5), (19, 7)] {
        light(&mut engine, at);
    }
    ticks(&mut engine, 10);
    let job = engine.ecs.get::<JobAssignment>(who).map(|a| a.job);
    assert!(matches!(job, Some(JobKind::FightFire { .. })), "{job:?}");
    ticks(&mut engine, 200);
    assert_eq!(burning(&mut engine), 0, "put out, not burnt out");
    assert!(engine.ecs.get::<Body>(who).is_some_and(|b| b.is_unhurt()));
    let job = engine.ecs.get::<JobAssignment>(who).map(|a| a.job);
    assert!(!matches!(job, Some(JobKind::FightFire { .. })));
    assert!(extinguisher_of(&engine.ecs, who).is_none(), "put down");
}

#[test]
fn with_no_extinguisher_nobody_goes() {
    let mut engine = room();
    let who = crew(&mut engine, (3, 3));
    light(&mut engine, (18, 5));
    ticks(&mut engine, 30);
    assert!(engine.ecs.get::<JobAssignment>(who).is_none());
}
