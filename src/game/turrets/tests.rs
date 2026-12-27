//! Tests of laser turrets: whom they shoot and when, power, building one in
//! and outside, breaking one, and saving.

use super::*;
use crate::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
use crate::game::allegiance::Allegiance;
use crate::game::attack::Attack;
use crate::game::construction::{deconstruct, site_options, SiteAction, Structure};
use crate::game::grid::GridTransform;
use crate::game::guns::{ShotEnd, ShotTrace};
use crate::game::medical::{Body, DamageKind};
use crate::game::power::fuel::ReactorFuel;
use crate::game::structure_damage::hit_tile;
use crate::game::test_support::*;
use crate::game::world::{Decoration, Item, SubfloorKind, Underlay};
use crate::game::{read, GridId};

const TURRET: (u16, u16) = (4, 4);
const BANK: (u16, u16) = (2, 4);
const FOE: (u16, u16) = (12, 4);
const BUILD: SiteAction = SiteAction::Build(Structure::LaserTurret);

/// A 24 by 12 hall of the player's: a turret, a battery bank behind it, a
/// cable under both and a reactor, full of air.
fn hall() -> (GameEngine, Entity) {
    let mut map = TileMap::filled(24, 12, TileKind::Floor);
    for x in 2..=6 {
        map.lay(x, 5, SubfloorKind::Cable).unwrap();
    }
    map.set_tile(TURRET.0, TURRET.1, TileKind::LaserTurret)
        .unwrap();
    map.set_tile(BANK.0, BANK.1, TileKind::Battery).unwrap();
    let mut engine = GameEngine::new(map);
    engine.grids_mut().primary_mut().owner = GridOwner::Player;
    for (x, y) in (0..24).flat_map(|x| (0..12).map(move |y| (x, y))) {
        let air = crate::game::atmosphere::GasMix::standard();
        let _ = engine.base_level_mut().atmos.set_mix(x, y, air);
    }
    let reactor = engine.spawn_with_id((Position::primary(4, 6), Decoration { kind: 1 }));
    (engine, reactor)
}

/// An unarmed raider with no path to take, at `(x, y)`.
fn foe(engine: &mut GameEngine, (x, y): (u16, u16)) -> Entity {
    foe_on(engine, Position::primary(x, y))
}

fn foe_on(engine: &mut GameEngine, at: Position) -> Entity {
    let who = spawn_raider(&mut engine.ecs, at, RAIDER_FACTION);
    strip(engine, who);
    // Too slow to go anywhere while a test looks.
    engine
        .ecs
        .entity_mut(who)
        .insert(crate::game::world::StepCooldown(60_000));
    who
}

/// Someone of the player's, whole, at `(x, y)`.
fn crew(engine: &mut GameEngine, x: u16, y: u16) {
    spawn_crew_at(engine, x, y);
    let who = crew_entity_at(engine, x, y).unwrap();
    let body = Body::whole(Default::default());
    engine.ecs.entity_mut(who).insert(body);
}

/// The shots fired by turrets in the last tick.
fn fired(engine: &GameEngine) -> Vec<ShotTrace> {
    let traces = engine.shot_traces().iter().copied();
    traces
        .filter(|t| t.weapon == Weapon::LaserTurret && t.fired.is_some())
        .collect()
}

/// The ticks, of the next `n`, a turret fires in.
fn shooting_ticks(engine: &mut GameEngine, n: u32) -> Vec<u32> {
    let mut ticks = Vec::new();
    for tick in 0..n {
        engine.tick();
        if !fired(engine).is_empty() {
            ticks.push(tick);
        }
    }
    ticks
}

fn hurt(engine: &GameEngine, who: Entity) -> bool {
    engine.ecs.get::<Body>(who).unwrap().damage() > 0
}

fn set(engine: &mut GameEngine, (x, y): (u16, u16), kind: TileKind) {
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(x, y, kind).unwrap();
}

#[test]
fn a_powered_turret_shoots_a_raider_in_sight_once_a_cooldown() {
    let (mut engine, _) = hall();
    assert!(shooting_ticks(&mut engine, 10).is_empty(), "nobody about");
    let raider = foe(&mut engine, FOE);
    let every = u32::from(engine.defs().turret().fire_cooldown_ticks);
    engine.tick();
    let shot = fired(&engine);
    assert_eq!(shot.len(), 1, "at once");
    assert_eq!(shot[0].fired, Some(Position::primary(TURRET.0, TURRET.1)));
    assert!(matches!(shot[0].end, Some(ShotEnd::Person(_))));
    assert!(hurt(&engine, raider));
    assert_eq!(
        shooting_ticks(&mut engine, 2 * every),
        [every - 1, 2 * every - 1]
    );
}

#[test]
fn it_leaves_its_owners_people_neutrals_and_the_dead_alone() {
    let (mut engine, _) = hall();
    crew(&mut engine, FOE.0, FOE.1);
    let neutral = foe(&mut engine, (12, 6));
    let side = Allegiance(GridOwner::Neutral);
    engine.ecs.entity_mut(neutral).insert(side);
    let dead = foe(&mut engine, (12, 8));
    engine.ecs.get_mut::<Body>(dead).unwrap().dead = true;
    assert!(shooting_ticks(&mut engine, 20).is_empty());
}

#[test]
fn a_factions_turret_shoots_the_players_people() {
    let (mut engine, _) = hall();
    engine.grids_mut().primary_mut().owner = RAIDER_FACTION;
    foe(&mut engine, (8, 4));
    engine.tick();
    assert!(fired(&engine).is_empty(), "its own");
    crew(&mut engine, FOE.0, FOE.1 + 2);
    engine.tick();
    assert_eq!(fired(&engine).len(), 1);
}

#[test]
fn without_fuel_or_charge_it_does_not_fire() {
    let (mut engine, reactor) = hall();
    engine.ecs.entity_mut(reactor).insert(ReactorFuel(0));
    foe(&mut engine, FOE);
    assert!(shooting_ticks(&mut engine, 30).is_empty());
    engine.ecs.entity_mut(reactor).insert(ReactorFuel(1000));
    assert_eq!(shooting_ticks(&mut engine, 2), [0], "power is back");
}

#[test]
fn a_battery_keeps_it_firing_while_the_reactor_is_out() {
    let (mut engine, reactor) = hall();
    engine.ecs.entity_mut(reactor).insert(ReactorFuel(0));
    let draw = engine.defs().tile(TileKind::LaserTurret).power_draw;
    engine.base_level_mut().batteries.insert(BANK, draw * 20);
    foe(&mut engine, FOE);
    // Fires in ticks 0, 8 and 16 of the 20 the bank lasts, then no more.
    assert_eq!(shooting_ticks(&mut engine, 40), [0, 8, 16]);
    engine.ecs.entity_mut(reactor).insert(ReactorFuel(1000));
    // It had cooled for 3 ticks (17 to 19) when the bank ran dry.
    assert_eq!(shooting_ticks(&mut engine, 8), [4]);
}

#[test]
fn walls_range_and_windows_keep_it_from_shooting() {
    let shots = |change: fn(&mut GameEngine), at| {
        let (mut engine, _) = hall();
        change(&mut engine);
        foe(&mut engine, at);
        engine.tick();
        fired(&engine).len()
    };
    let nothing = |_: &mut GameEngine| {};
    assert_eq!(shots(nothing, FOE), 1);
    assert_eq!(shots(nothing, (18, 4)), 1, "14 tiles off");
    assert_eq!(shots(nothing, (19, 4)), 0, "15 tiles off");
    assert_eq!(shots(|e| set(e, (8, 4), TileKind::Wall), FOE), 0);
    // Seen through glass, but the glass would take the shot.
    assert_eq!(shots(|e| set(e, (8, 4), TileKind::Window), FOE), 0);
    assert_eq!(shots(|e| set(e, (8, 4), TileKind::Machine), FOE), 0);
}

#[test]
fn it_holds_its_fire_with_a_crew_mate_in_the_way_and_takes_the_next_enemy() {
    let (mut engine, _) = hall();
    crew(&mut engine, 8, 4);
    let near = foe(&mut engine, (10, 4));
    with_grids(&mut engine.ecs, |world, grids| {
        let at = Position::primary(TURRET.0, TURRET.1);
        assert_eq!(aim(world, grids, at), None);
    });
    let far = foe(&mut engine, (10, 1));
    engine.tick();
    assert_eq!(fired(&engine).len(), 1);
    assert!(hurt(&engine, far) && !hurt(&engine, near));
}

#[test]
fn it_shoots_the_nearest_and_the_standing_before_the_lying() {
    let (mut engine, _) = hall();
    let far = foe(&mut engine, (14, 6));
    let near = foe(&mut engine, (9, 6));
    let lying = foe(&mut engine, (7, 7));
    let order = |engine: &mut GameEngine| {
        with_grids(&mut engine.ecs, |world, grids| {
            let at = Position::primary(TURRET.0, TURRET.1);
            let marks = marks(world, grids, &everyone(world), at);
            let found = targets(world, grids, &marks, at, GridOwner::Player);
            found.into_iter().map(|f| f.who).collect::<Vec<_>>()
        })
    };
    assert_eq!(order(&mut engine), [lying, near, far]);
    engine.ecs.get_mut::<Body>(lying).unwrap().knocked_ticks = 1000;
    assert_eq!(order(&mut engine), [near, far, lying]);
}

/// `who` drifts in space `(x, y)` tiles from the hall's corner.
fn cast_off(engine: &mut GameEngine, who: Entity, at: (i64, i64), v: (i64, i64)) {
    crate::game::spacewalk::test_kit::adrift_at(engine, who, at, v);
}

#[test]
fn it_shoots_a_raider_adrift_and_none_of_its_own() {
    let (mut engine, _) = hall();
    let raider = foe(&mut engine, FOE);
    cast_off(&mut engine, raider, (6, -7), (3000, 500));
    engine.tick();
    let shot = fired(&engine);
    assert_eq!(shot.len(), 1);
    assert_eq!(shot[0].end, Some(ShotEnd::Adrift));
    // More than a tick of space does.
    let damage = engine.ecs.get::<Body>(raider).unwrap().damage();
    assert!(damage > 500, "{damage}");
    // Out of range, on another level, in another sector, or dead: nothing.
    let spare = |change: fn(&mut GameEngine, Entity)| {
        let (mut engine, _) = hall();
        let who = foe(&mut engine, FOE);
        cast_off(&mut engine, who, (6, -7), (0, 0));
        change(&mut engine, who);
        shooting_ticks(&mut engine, 10).is_empty()
    };
    use crate::game::spacewalk::drift::Drifting;
    assert!(!spare(|_, _| {}));
    assert!(spare(
        |e, who| e.ecs.get_mut::<Drifting>(who).unwrap().y -= 9 * TILE
    ));
    assert!(spare(|e, who| e.ecs.get_mut::<Drifting>(who).unwrap().z = 1));
    assert!(spare(|e, who| {
        e.ecs.get_mut::<Drifting>(who).unwrap().sector = crate::game::sector::SectorId(1)
    }));
    assert!(spare(
        |e, who| e.ecs.get_mut::<Body>(who).unwrap().dead = true
    ));
    assert!(spare(|e, who| {
        e.ecs.entity_mut(who).insert(Allegiance(GridOwner::Player));
    }));
}

#[test]
fn a_friend_adrift_in_the_line_of_fire_stops_it() {
    let (mut engine, _) = hall();
    let raider = foe(&mut engine, FOE);
    cast_off(&mut engine, raider, (4, -8), (0, 0));
    assert!(!shooting_ticks(&mut engine, 10).is_empty());
    let (mut engine, _) = hall();
    let raider = foe(&mut engine, FOE);
    cast_off(&mut engine, raider, (4, -8), (0, 0));
    crew(&mut engine, 9, 9);
    let friend = crew_entity_at(&mut engine, 9, 9).unwrap();
    cast_off(&mut engine, friend, (4, -5), (0, 0));
    assert!(shooting_ticks(&mut engine, 10).is_empty());
}

#[test]
fn a_wall_hides_someone_adrift() {
    let (mut engine, _) = hall();
    for x in 0..24 {
        set(&mut engine, (x, 0), TileKind::Wall);
    }
    let raider = foe(&mut engine, FOE);
    cast_off(&mut engine, raider, (6, -7), (0, 0));
    assert!(shooting_ticks(&mut engine, 10).is_empty());
}

#[test]
fn it_saves_its_fire_for_an_enemy_who_is_up_rather_than_shoot_one_who_is_down() {
    let down = |engine: &mut GameEngine, at| {
        let who = foe(engine, at);
        engine.ecs.get_mut::<Body>(who).unwrap().knocked_ticks = 10_000;
        who
    };
    // Just out of range, but in plain sight.
    let (mut engine, _) = hall();
    let lying = down(&mut engine, (7, 4));
    let up = foe(&mut engine, (19, 5));
    assert!(shooting_ticks(&mut engine, 20).is_empty());
    // In range again, it is shot at once: the turret has not just fired.
    let near = Position::primary(17, 5);
    engine.ecs.entity_mut(up).insert(near);
    assert_eq!(shooting_ticks(&mut engine, 2), [0]);
    assert!(hurt(&engine, up) && !hurt(&engine, lying));

    // Behind a crew mate.
    let (mut engine, _) = hall();
    let lying = down(&mut engine, (7, 1));
    crew(&mut engine, 8, 4);
    foe(&mut engine, FOE);
    assert!(shooting_ticks(&mut engine, 20).is_empty());
    assert!(!hurt(&engine, lying));

    // Nobody else about: those who are down are shot.
    let (mut engine, _) = hall();
    let lying = down(&mut engine, (7, 1));
    set(&mut engine, (18, 4), TileKind::Wall);
    foe(&mut engine, (19, 4));
    assert_eq!(shooting_ticks(&mut engine, 1), [0]);
    assert!(hurt(&engine, lying));
}

#[test]
fn an_arc_covers_half_of_itself_to_each_side_of_the_way_it_faces() {
    let ahead = |x, y| (x * TILE, y * TILE);
    assert!(in_arc(Heading::S, 360, ahead(0, -5)));
    assert!(in_arc(Heading::E, 90, ahead(5, 4)));
    assert!(!in_arc(Heading::E, 90, ahead(4, 5)));
    assert!(in_arc(Heading::W, 180, ahead(-1, 9)));
    assert!(!in_arc(Heading::W, 180, ahead(1, 9)));
    assert!(in_arc(Heading::N, 270, ahead(5, 4)));
    assert!(!in_arc(Heading::N, 270, ahead(4, 5)));
}

/// The demo's shuttle, undocked, with a wired turret on its east side.
fn armed_shuttle() -> (GameEngine, Position) {
    let ship = GridId(1);
    let mut engine = GameEngine::new_demo_scene();
    crate::game::dock::undock(engine.grids_mut(), ship, |_| false).unwrap();
    let at = Position::new(ship, 13, 4, 0);
    let defs = engine.defs().clone();
    let grid = engine.grids_mut().get_mut(ship).unwrap();
    let map = &mut grid.level_mut(0).unwrap().tile_map;
    let facing = mount(&defs, map, at.x, at.y).expect("a hull to hang on");
    assert_eq!(facing, Heading::E);
    map.set_tile(at.x, at.y, TileKind::LaserTurret).unwrap();
    map.set_heading(at.x, at.y, facing).unwrap();
    (engine, at)
}

#[test]
fn a_turret_on_the_shuttles_hull_shoots_raiders_on_another_grid() {
    let (mut engine, at) = armed_shuttle();
    let map = TileMap::filled(9, 9, TileKind::Floor);
    // Nine tiles of floor, two tiles east of the turret, clear of the station.
    let away = GridTransform::at_tile(300, 300, 0);
    engine.grids_mut().get_mut(at.grid).unwrap().transform = away;
    let raft =
        engine
            .grids_mut()
            .spawn_grid(map, GridTransform::at_tile(300 + 13 + 3, 300, 0), true);
    engine.tick();
    let powered = &engine.grids().get(at.grid).unwrap().level(0).unwrap().power;
    assert!(powered.powered.contains(&at.xy()), "through the hull");
    let there = Position::new(raft, 4, 4, 0);
    foe_on(&mut engine, there);
    engine.tick();
    let ends: Vec<_> = fired(&engine).iter().map(|t| t.end).collect();
    assert_eq!(ends, [Some(ShotEnd::Person(there))]);

    // Another grid's wall between them hides it.
    let (mut engine, at) = armed_shuttle();
    engine.grids_mut().get_mut(at.grid).unwrap().transform = away;
    let mut map = TileMap::filled(9, 9, TileKind::Floor);
    for y in 0..9 {
        map.set_tile(1, y, TileKind::Wall).unwrap();
    }
    let grids = engine.grids_mut();
    let hut = grids.spawn_grid(map, GridTransform::at_tile(316, 300, 0), true);
    foe_on(&mut engine, Position::new(hut, 4, 4, 0));
    assert!(shooting_ticks(&mut engine, 5).is_empty());
}

#[test]
fn it_is_built_on_floor_or_outside_against_a_hull() {
    let defs = Defs::builtin();
    let mut map = TileMap::filled(7, 7, TileKind::Space);
    map.set_underlay(Underlay::Space);
    for (x, y) in (2..=4).flat_map(|x| (2..=4).map(move |y| (x, y))) {
        map.set_subfloor(x, y, true).unwrap();
        map.set_tile(x, y, TileKind::Wall).unwrap();
    }
    map.set_tile(3, 3, TileKind::Floor).unwrap();
    let can = |map: &TileMap, x, y| site_options(defs, map, x, y).contains(&BUILD);
    assert!(can(&map, 3, 3) && can(&map, 1, 3) && can(&map, 3, 5));
    assert!(!can(&map, 0, 3), "off the hull");
    assert!(!can(&map, 1, 1), "only at the corner");
    // Taken down, each leaves what was under it.
    for (x, y, under) in [(3, 3, TileKind::Floor), (1, 3, TileKind::Space)] {
        map.set_tile(x, y, TileKind::LaserTurret).unwrap();
        let left = deconstruct(defs, &mut map, x, y, None);
        assert_eq!(left.kind, under);
        assert_eq!(
            left.refund,
            crate::game::building::plain(defs.structure_cost(Structure::LaserTurret))
        );
    }
}

#[test]
fn the_demo_has_no_rare_metals_to_build_one() {
    let engine = GameEngine::new_demo_scene();
    let cost = engine.defs().structure_cost(Structure::LaserTurret);
    let stock = |kind| -> u32 {
        let all = read::with::<Item>(&engine.ecs).filter(|(_, i)| i.item_type_id == kind);
        all.map(|(_, i)| u32::from(i.stack_count)).sum()
    };
    let short: Vec<u16> = cost
        .iter()
        .filter(|&&(kind, count)| stock(kind) < u32::from(count))
        .map(|&(kind, _)| kind)
        .collect();
    assert_eq!(short, [99, 100, 101], "refined ore, nothing else");
    assert!((96..=101).all(|kind| stock(kind) == 0));
}

#[test]
fn a_broken_one_is_planned_again_with_its_whole_recipe() {
    let (mut engine, _) = hall();
    crew(&mut engine, 20, 10);
    let at = Position::primary(TURRET.0, TURRET.1);
    let breach = Attack {
        demolition_pct: 1000,
        ..Attack::new(100, DamageKind::Brute)
    };
    with_grids(&mut engine.ecs, |w, g| hit_tile(w, g, at, breach));
    assert_eq!(engine.tile_map().tile(at.x, at.y), Some(TileKind::Floor));
    let plans = engine.blueprints_on(GridId::PRIMARY, 0);
    assert_eq!(plans.len(), 1);
    assert_eq!(
        (plans[0].at, plans[0].action, plans[0].auto),
        (at, BUILD, true)
    );
    let (_, plan) = read::with::<crate::game::blueprint::Blueprint>(&engine.ecs)
        .next()
        .unwrap();
    let recipe = engine.defs().structure_cost(Structure::LaserTurret);
    let needs = |part| plan.needs.iter().filter(move |n| n.part == part);
    assert!(needs(false)
        .map(|n| (n.of, n.count))
        .eq(recipe.iter().copied()));
    assert_eq!(needs(true).count(), 3, "and its components");
    assert!(recipe.iter().any(|&(kind, _)| kind == 100));
}

#[test]
fn the_same_fight_goes_the_same_way_and_on_after_a_load() {
    let start = || {
        let (mut engine, _) = hall();
        foe(&mut engine, FOE);
        foe(&mut engine, (9, 8));
        engine
    };
    let (mut one, mut two) = (start(), start());
    let ticks = shooting_ticks(&mut one, 30);
    assert_eq!(ticks, shooting_ticks(&mut two, 30));
    assert!(ticks.len() >= 3);
    assert_eq!(one.canonical_hash(), two.canonical_hash());
    assert!(!one.base_level().turrets.is_empty(), "saved while it cools");
    let mut loaded = GameEngine::from_sim_state(&one.sim_state()).unwrap();
    assert_eq!(loaded.canonical_hash(), one.canonical_hash());
    assert_eq!(
        shooting_ticks(&mut loaded, 30),
        shooting_ticks(&mut one, 30)
    );
    assert_eq!(loaded.canonical_hash(), one.canonical_hash());
}
