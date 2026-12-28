use super::*;
use crate::game::defs::MaterialId;
use crate::game::grid::GridOwner;
use crate::game::raid::tests::station;
use crate::game::state::SimState;
use crate::game::world::{TileKind, TileMap};
use crate::game::GameEngine;

/// The walled room of the raid tests, the player's and `now` in the time
/// of meteoroids.
fn room() -> GameEngine {
    let mut engine = station(false);
    let grid = engine.grids_mut().primary_mut();
    grid.owner = GridOwner::Player;
    grid.anchored = true;
    engine
}

/// Stones flying east along row 8, due in `left` ticks.
fn east(left: u32) -> Shower {
    Shower {
        grid: GridId::PRIMARY,
        z: 0,
        way: Heading::E,
        lanes: vec![8],
        left,
        seen: true,
    }
}

fn send(engine: &mut GameEngine, shower: Shower, damage: u32) {
    engine.ecs.resource_mut::<Defs>().threats.meteoroids.damage = (damage, damage);
    engine.ecs.resource_mut::<Meteoroids>().coming = Some(shower);
}

fn map(engine: &GameEngine) -> &TileMap {
    &engine.grids().primary().level(0).unwrap().tile_map
}

fn picked(engine: &mut GameEngine) -> Option<Shower> {
    with_grids(&mut engine.ecs, pick)
}

#[test]
fn none_come_early_and_then_every_week_or_two() {
    let defs = Defs::builtin();
    let def = defs.threats.meteoroids;
    let day = 14_400;
    assert!(def.calm_ticks >= 4 * day);
    assert_eq!(def.every_ticks, (8 * day, 14 * day));
    let mut engine = room();
    for _ in 0..50 {
        engine.tick();
    }
    let state = engine.ecs.resource::<Meteoroids>();
    assert_eq!(*state, Meteoroids::default());
    engine.ecs.resource_mut::<TickCount>().0 = def.calm_ticks.into();
    engine.tick();
    let wait = engine.ecs.resource::<Meteoroids>().wait.unwrap();
    assert!((1..=6 * day).contains(&wait), "{wait}");
    // They are picked when it is over, and it starts anew.
    engine.ecs.resource_mut::<Meteoroids>().wait = Some(1);
    engine.tick();
    let state = engine.ecs.resource::<Meteoroids>();
    assert!(state.coming.is_some());
    assert!((8 * day..=14 * day).contains(&state.wait.unwrap()));
}

#[test]
fn the_same_ones_hit_the_outermost_things_from_one_side() {
    let picks = |engine: &mut GameEngine| -> Vec<Shower> {
        (0..40).map(|_| picked(engine).unwrap()).collect()
    };
    let (mut one, mut other) = (room(), room());
    let showers = picks(&mut one);
    assert_eq!(showers, picks(&mut other));
    let most = one.defs().threats.meteoroids.stones.1;
    for shower in &showers {
        let hit = targets(one.defs(), one.grids(), shower);
        assert_eq!(hit.len(), shower.lanes.len());
        assert!((1..=usize::from(most)).contains(&hit.len()));
        for at in hit {
            assert_eq!(map(&one).tile(at.x, at.y), Some(TileKind::Wall));
            let outside = at.faced(shower.way.opposite());
            let outside = outside.and_then(|(x, y)| map(&one).tile(x, y));
            assert_eq!(outside, Some(TileKind::Space));
        }
    }
    let ways = Heading::ALL.iter();
    let ways = ways.filter(|&&w| showers.iter().any(|s| s.way == w));
    assert_eq!(ways.count(), 4, "from any side");
}

#[test]
fn a_hard_hit_holes_the_wall_and_the_air_goes() {
    let mut engine = room();
    send(&mut engine, east(3), 700);
    let air = |engine: &GameEngine| {
        let level = engine.grids().primary().level(0).unwrap();
        level.atmos.mix(4, 8).pressure_pa()
    };
    let full = air(&engine);
    engine.tick();
    engine.tick();
    assert_eq!(map(&engine).tile(2, 8), Some(TileKind::Wall));
    engine.tick();
    assert_ne!(map(&engine).tile(2, 8), Some(TileKind::Wall));
    let told = engine.activity().entries.iter().any(|e| {
        let once = e.text.matches("Station").count() <= 1;
        once && e.text.starts_with("A micrometeoroid hit ")
    });
    assert!(told);
    assert!(engine.ecs.resource::<Meteoroids>().coming.is_none());
    for _ in 0..500 {
        engine.tick();
    }
    assert!(air(&engine) < full / 2, "{} of {full}", air(&engine));
}

#[test]
fn a_lesser_hit_dents_a_wall_and_a_reinforced_window_holds_where_a_plain_one_breaks() {
    let after = |kind: TileKind, material: Option<MaterialId>, damage: u32| {
        let mut engine = room();
        let map = engine.tile_map_mut();
        map.set_tile(2, 8, kind).unwrap();
        map.set_material(2, 8, material).unwrap();
        send(&mut engine, east(1), damage);
        engine.tick();
        let map = self::map(&engine);
        (map.tile(2, 8) == Some(kind), map.damage(2, 8))
    };
    assert_eq!(after(TileKind::Wall, None, 300), (true, 300));
    assert!(!after(TileKind::Window, None, 200).0);
    assert_eq!(
        after(TileKind::Window, Some(MaterialId(1)), 200),
        (true, 200)
    );
}

#[test]
fn another_craft_in_the_way_takes_none_and_shades_the_station() {
    let mut engine = room();
    let before = targets(engine.defs(), engine.grids(), &east(1));
    assert_eq!(before, [Position::primary(2, 8)]);
    let map = TileMap::filled(3, 3, TileKind::Wall);
    let pose = crate::game::grid::GridTransform::at_tile(-6, 7, 0);
    let grids = engine.grids_mut();
    let craft = grids.spawn_grid(map, pose, false);
    let after = targets(engine.defs(), engine.grids(), &east(1));
    assert_eq!(after, [], "{craft:?} is before it");
}

#[test]
fn only_a_powered_sensor_warns_and_says_where() {
    use crate::game::view::AlertKind;
    let told = |engine: &GameEngine| {
        let alerts = engine.alerts().into_iter();
        let mut of = alerts.filter(|a| a.kind == AlertKind::Meteoroids);
        of.next().map(|a| a.at)
    };
    let mut blind = room();
    let shower = picked(&mut blind).unwrap();
    assert!(!shower.seen);
    blind.ecs.resource_mut::<Meteoroids>().coming = Some(shower);
    assert_eq!(told(&blind), None);

    let mut demo = GameEngine::new_demo_scene();
    let shower = picked(&mut demo).unwrap();
    assert_eq!(shower.left, 400);
    let at = targets(demo.defs(), demo.grids(), &shower)[0];
    demo.ecs.resource_mut::<Meteoroids>().coming = Some(shower);
    let mut left = 400;
    while told(&demo).is_none() {
        demo.tick();
        left -= 1;
    }
    // Halfway with nobody at a console, sooner with someone.
    assert!((200..=360).contains(&left), "{left}");
    assert_eq!(told(&demo), Some(at));
}

#[test]
fn a_save_keeps_them_and_they_hit_the_same() {
    let mut engine = room();
    let shower = picked(&mut engine).unwrap();
    engine.ecs.resource_mut::<Meteoroids>().coming = Some(Shower { left: 20, ..shower });
    engine.ecs.resource_mut::<Meteoroids>().wait = Some(7);
    let saved: SimState = engine.sim_state();
    let mut loaded = GameEngine::from_sim_state(&saved).unwrap();
    let state = |e: &GameEngine| e.ecs.resource::<Meteoroids>().clone();
    assert_eq!(state(&loaded), state(&engine));
    for _ in 0..40 {
        engine.tick();
        loaded.tick();
    }
    assert!(state(&engine).coming.is_none());
    assert_eq!(engine.sim_state(), loaded.sim_state());
}
