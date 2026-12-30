//! Tests of mining: where a module hangs, building one from outside, what
//! it drills and when it stops, and saving.

use bevy_ecs::entity::Entity;

use super::*;
use crate::game::blueprint::{place_blueprint, Blueprint};
use crate::game::construction::{site_options, ConstructionSite, SiteAction, Structure};
use crate::game::demo_scene::SHUTTLE_HELM;
use crate::game::dock::undock;
use crate::game::equipment::carried::count_kind;
use crate::game::equipment::stock::{pile_up, put_down};
use crate::game::grid::{GridTransform, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::sector::SectorId;
use crate::game::systems::TAKE_THE_HELM;
use crate::game::test_support::*;
use crate::game::world::{Item, PlayerCommand, Richness, Underlay, Vein};
use crate::game::{read, GridId};

const SHIP: GridId = GridId(1);
/// A Space tile against the shuttle's east side, by the cockpit.
const SPOT: (u16, u16) = (13, 4);
const BUILD: SiteAction = SiteAction::Build(Structure::MiningModule);
const ORES: [u16; 11] = [96, 97, 98, 105, 116, 147, 149, 151, 153, 168, 170];

/// Where the tests' asteroid lies, clear of the belt's.
const ASTEROID_TRANSFORM: GridTransform = GridTransform::at_tile(500, 500, 0);
/// It from the top: `*` is rock, `.` Space.
const ASTEROID_PLAN: [&str; 11] = [
    "....****.....",
    "..********...",
    ".**********..",
    ".***********.",
    "*************",
    "*************",
    "************.",
    ".***********.",
    ".*********...",
    "...*******...",
    ".....***.....",
];

/// Add the tests' asteroid to the belt's sector.
fn spawn_asteroid(engine: &mut GameEngine) {
    let (w, h) = (ASTEROID_PLAN[0].len() as u16, ASTEROID_PLAN.len() as u16);
    let mut map = TileMap::filled(w, h, TileKind::Space);
    map.set_underlay(Underlay::Space);
    for (y, row) in (0..).zip(ASTEROID_PLAN) {
        for (x, _) in (0..).zip(row.chars()).filter(|(_, c)| *c == '*') {
            map.set_tile(x, y, TileKind::AsteroidRock).unwrap();
        }
    }
    let grids = engine.grids_mut();
    let id = grids.spawn_grid(map, ASTEROID_TRANSFORM, true);
    let rock = grids.get_mut(id).unwrap();
    rock.name = "Asteroid".to_string();
    rock.sector = SectorId::ASTEROID_BELT;
}

fn spot() -> Position {
    Position::new(SHIP, SPOT.0, SPOT.1, 0)
}

fn asteroid(engine: &GameEngine) -> GridId {
    let rock = engine.grids().iter().find(|g| g.name == "Asteroid");
    rock.unwrap().id
}

fn rocks(engine: &GameEngine) -> usize {
    let grid = engine.grids().get(asteroid(engine)).unwrap();
    let (tiles, _) = grid.level(0).unwrap().tile_map.cells();
    tiles
        .iter()
        .filter(|&&k| k == TileKind::AsteroidRock)
        .count()
}

/// Every ore stack lying about: `(where, kind, count)`.
fn ore(engine: &GameEngine) -> Vec<(Position, u16, u16)> {
    let mut found: Vec<_> = read::with::<Item>(&engine.ecs)
        .filter(|(_, i)| ORES.contains(&i.item_type_id))
        .filter_map(|(e, i)| Some((*e.get::<Position>()?, i.item_type_id, i.stack_count)))
        .collect();
    found.sort_unstable_by_key(|&(p, k, n)| (p.grid, p.y, p.x, k, n));
    found
}

fn ore_count(engine: &GameEngine) -> u16 {
    ore(engine).iter().map(|&(_, _, n)| n).sum()
}

/// The shuttle undocked, `gap` tiles of space between its east side's
/// [`SPOT`] and the asteroid's west tip, everyone else left to it.
fn beside_the_asteroid(gap: i64) -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    spawn_asteroid(&mut engine);
    undock(engine.grids_mut(), SHIP, |_| false).unwrap();
    let ship = engine.grids_mut().get_mut(SHIP).unwrap();
    ship.sector = SectorId::ASTEROID_BELT;
    // The asteroid's rows 4 and 5 reach its west edge.
    ship.transform.x = ASTEROID_TRANSFORM.x - (i64::from(SPOT.0) + 1 + gap) * TILE;
    ship.transform.y = ASTEROID_TRANSFORM.y + (4 - i64::from(SPOT.1)) * TILE;
    ship.previous_transform = ship.transform;
    engine
}

/// Put a module on [`SPOT`], as building it does.
fn fit_module(engine: &mut GameEngine) {
    let defs = engine.defs().clone();
    let ship = engine.grids_mut().get_mut(SHIP).unwrap();
    let map = &mut ship.level_mut(0).unwrap().tile_map;
    let found = mount(&defs, map, SPOT.0, SPOT.1).expect("a hull to hang on");
    map.set_tile(SPOT.0, SPOT.1, TileKind::MiningModule)
        .unwrap();
    map.set_heading(SPOT.0, SPOT.1, found.facing).unwrap();
    ship.mining_on = true;
    ship.auto_mine = true;
}

#[test]
fn modules_are_off_until_switched_on_at_the_helm() {
    let mut engine = mining(1);
    engine.grids_mut().get_mut(SHIP).unwrap().mining_on = false;
    let doing = |e: &GameEngine| status(e.grids(), e.defs(), spot()).unwrap();
    let draw = |e: &GameEngine| {
        let level = e.grids().get(SHIP).unwrap().level(0).unwrap();
        level.power.networks.iter().map(|n| n.demand).sum::<u32>()
    };
    ticks(&mut engine, 150);
    assert_eq!(doing(&engine), Status::Off);
    assert_eq!(ore_count(&engine), 0);
    let idle = draw(&engine);

    // Not from away from the helm.
    engine.enqueue(PlayerCommand::SetMining { on: true });
    engine.tick();
    assert_eq!(engine.take_notice(), Some(TAKE_THE_HELM));
    assert_eq!(doing(&engine), Status::Off);

    let player = engine.player().unwrap();
    engine.ecs.entity_mut(player).insert((
        Position::new(SHIP, SHUTTLE_HELM.0, SHUTTLE_HELM.1 + 1, 0),
        Heading::N,
        Piloting::new(SHIP, 0, SHUTTLE_HELM),
    ));
    assert_eq!(engine.mining_switch(), Some(false));
    engine.enqueue(PlayerCommand::SetMining { on: true });
    engine.tick();
    assert_eq!(engine.take_notice(), Some("Mining mode on"));
    engine.tick();
    assert!(draw(&engine) > idle, "it takes power now");
    let drills = engine.mining_view().unwrap().drills;
    let at_work = |d: &crate::game::view::DrillView| d.says == "Plain rock" && d.done.is_some();
    assert!(drills.iter().any(at_work), "{drills:?}");

    // It goes on with nobody there, and in a loaded game.
    engine.enqueue(PlayerCommand::LeaveHelm);
    engine.tick();
    let mut engine = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    ticks(&mut engine, 150);
    assert!(ore_count(&engine) > 0);
}

fn mining(gap: i64) -> GameEngine {
    let mut engine = beside_the_asteroid(gap);
    fit_module(&mut engine);
    engine
}

fn ticks(engine: &mut GameEngine, n: u32) {
    for _ in 0..n {
        engine.tick();
    }
}

fn cut_power(engine: &mut GameEngine) {
    let reactors: Vec<Entity> = read::with::<crate::game::world::Decoration>(&engine.ecs)
        .filter(|(e, _)| e.get::<Position>().is_some_and(|p| p.grid == SHIP))
        .map(|(e, _)| e.id())
        .collect();
    assert!(!reactors.is_empty());
    for reactor in reactors {
        engine.ecs.despawn(reactor);
    }
    // Nor anything stored.
    let ship = engine.grids_mut().get_mut(SHIP).unwrap();
    ship.level_mut(0).unwrap().batteries.clear();
}

#[test]
fn a_module_hangs_only_on_the_outside_of_a_hull_wall_with_floor_behind() {
    let defs = Defs::builtin();
    // Row 3: Space, Space, Wall, Floor ... Floor, Wall, Space.
    let mut map = TileMap::filled(9, 7, TileKind::Space);
    for (x, y) in (2..=6).flat_map(|x| (1..=5).map(move |y| (x, y))) {
        let inside = (3..=5).contains(&x) && (2..=4).contains(&y);
        let kind = if inside {
            TileKind::Floor
        } else {
            TileKind::Wall
        };
        map.set_tile(x, y, kind).unwrap();
    }
    let west = mount(defs, &map, 1, 3).unwrap();
    assert_eq!(
        (west.facing, west.hull, west.bay),
        (Heading::W, (2, 3), (3, 3))
    );
    assert_eq!(mount(defs, &map, 4, 0).unwrap().facing, Heading::N);
    assert!(site_options(defs, &map, 1, 3).contains(&BUILD));
    for (x, y, why) in [
        (0, 3, "out in space, off the hull"),
        (1, 1, "behind the corner is wall, not floor"),
        (3, 3, "indoors"),
        (2, 3, "in the wall"),
    ] {
        assert!(!site_options(defs, &map, x, y).contains(&BUILD), "{why}");
    }
    // Something in front, or no wall to hang on.
    map.set_tile(0, 3, TileKind::Wall).unwrap();
    assert_eq!(mount(defs, &map, 1, 3), None, "it must face space");
    map.set_tile(0, 3, TileKind::Space).unwrap();
    map.set_tile(2, 3, TileKind::Airlock).unwrap();
    assert_eq!(mount(defs, &map, 1, 3), None, "not over an airlock");
}

#[test]
fn someone_outside_builds_a_planned_module_and_takes_it_down_again() {
    let mut engine = beside_the_asteroid(3);
    let at = spot();
    engine
        .ecs
        .resource_scope(|world, grids: bevy_ecs::world::Mut<Grids>| {
            place_blueprint(world, &grids, at, BUILD, false).expect("planned");
        });
    // Below the spot, holding on to the hull, facing up at it.
    let player = engine.player().unwrap();
    let here = at.with_xy(at.x, at.y + 1);
    engine.ecs.entity_mut(player).insert((here, Heading::N));
    let cost = engine.defs().structure_cost(Structure::MiningModule);
    let cost = cost.to_vec();
    for &(kind, count) in &cost {
        crate::game::equipment::stock::give(&mut engine.ecs, player, here, kind, count);
    }
    let held = |engine: &GameEngine, kind| count_kind(&engine.ecs, player, kind);
    let before: Vec<_> = cost.iter().map(|&(k, _)| held(&engine, k)).collect();
    engine.enqueue(PlayerCommand::PlaceSite { action: BUILD });
    engine.tick();
    assert_eq!(read::with::<Blueprint>(&engine.ecs).count(), 0);
    assert_eq!(read::with::<ConstructionSite>(&engine.ecs).count(), 1);
    for (&(kind, count), had) in cost.iter().zip(before) {
        assert_eq!(held(&engine, kind), had - u32::from(count), "paid");
    }
    ticks(&mut engine, 60);
    let ship = engine.grids().get(SHIP).unwrap();
    let map = &ship.level(0).unwrap().tile_map;
    assert_eq!(map.tile(at.x, at.y), Some(TileKind::MiningModule));
    assert_eq!(map.heading(at.x, at.y), Heading::E, "away from the hull");

    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Deconstruct,
    });
    ticks(&mut engine, 60);
    let ship = engine.grids().get(SHIP).unwrap();
    let map = &ship.level(0).unwrap().tile_map;
    assert_eq!(map.tile(at.x, at.y), Some(TileKind::Space), "no floor left");
}

#[test]
fn a_powered_module_in_reach_piles_ore_up_inside_the_same_every_run() {
    let run = || {
        let mut engine = mining(3);
        assert_eq!(ore_count(&engine), 0);
        let before = rocks(&engine);
        ticks(&mut engine, 450);
        (before - rocks(&engine), ore(&engine), engine)
    };
    let (gone, found, engine) = run();
    assert_eq!(gone, 5, "one rock each 80 ticks");
    assert_eq!(ore_count(&engine), 10, "two ore a rock");
    let again = run();
    assert_eq!((gone, &found), (again.0, &again.1));
    assert_eq!(engine.canonical_hash(), again.2.canonical_hash());
}

#[test]
fn the_ore_comes_out_on_the_floor_behind_the_hull() {
    let mut engine = mining(3);
    let bay = spot().with_xy(SPOT.0 - 2, SPOT.1);
    assert_eq!(bay_of(engine.grids(), engine.defs(), spot()), Some(bay));
    // Nobody about to tidy it away.
    while ore_count(&engine) == 0 {
        engine.tick();
    }
    assert!(ore(&engine).iter().all(|&(at, _, _)| at == bay));
}

#[test]
fn it_stops_without_power_and_goes_on_where_it_was() {
    let mut engine = mining(3);
    ticks(&mut engine, 50);
    let done = |e: &GameEngine| {
        let ship = e.grids().get(SHIP).unwrap();
        ship.level(0).unwrap().mining.get(&SPOT).copied()
    };
    let half = done(&engine).expect("some work done");
    cut_power(&mut engine);
    let before = rocks(&engine);
    ticks(&mut engine, 300);
    assert_eq!((rocks(&engine), ore_count(&engine)), (before, 0));
    assert_eq!(done(&engine), Some(half));
}

#[test]
fn out_of_reach_behind_it_or_walled_in_it_does_nothing() {
    let mut far = mining(12);
    let mut blocked = mining(3);
    let ship = blocked.grids_mut().get_mut(SHIP).unwrap();
    let map = &mut ship.level_mut(0).unwrap().tile_map;
    map.set_tile(SPOT.0 - 2, SPOT.1, TileKind::Wall).unwrap();
    // Turned about: the rock is behind the module.
    let mut behind = mining(3);
    let ship = behind.grids_mut().get_mut(SHIP).unwrap();
    let map = &mut ship.level_mut(0).unwrap().tile_map;
    map.set_heading(SPOT.0, SPOT.1, Heading::W).unwrap();
    for engine in [&mut far, &mut blocked, &mut behind] {
        let before = rocks(engine);
        ticks(engine, 150);
        assert_eq!((rocks(engine), ore_count(engine)), (before, 0));
    }
}

#[test]
fn it_reaches_rock_across_a_wide_gap() {
    let mut engine = mining(8);
    let before = rocks(&engine);
    ticks(&mut engine, 150);
    assert_eq!(before - rocks(&engine), 1);
}

#[test]
fn rock_in_another_sector_is_out_of_reach() {
    let mut engine = mining(3);
    assert!(target(engine.grids(), engine.defs(), spot()).is_some());
    engine.grids_mut().get_mut(SHIP).unwrap().sector = SectorId::HOME;
    assert_eq!(target(engine.grids(), engine.defs(), spot()), None);
}

#[test]
fn a_turned_ship_mines_what_it_faces() {
    // Nose down: its east side, and the module, face west.
    let mut engine = beside_the_asteroid(3);
    let rock = asteroid(&engine);
    fit_module(&mut engine);
    let ship = engine.grids_mut().get_mut(SHIP).unwrap();
    ship.transform.angle = 32768;
    ship.transform.x = ASTEROID_TRANSFORM.x + (13 + 4 + i64::from(SPOT.0)) * TILE;
    ship.transform.y = ASTEROID_TRANSFORM.y + (5 + i64::from(SPOT.1)) * TILE;
    let found = target(engine.grids(), engine.defs(), spot()).expect("in reach");
    assert_eq!((found.grid, found.x), (rock, 12), "the east tip");
}

#[test]
fn someone_at_the_helm_makes_it_faster() {
    let mut engine = mining(3);
    let pilot = engine.player().unwrap();
    let helm = SHUTTLE_HELM;
    let seat = Position::new(SHIP, helm.0, helm.1 + 1, 0);
    engine.ecs.entity_mut(pilot).insert((
        seat,
        Heading::N,
        Piloting {
            grid: SHIP,
            z: 0,
            helm,
            forward: 0,
            strafe: 0,
            turn: 0,
        },
    ));
    let before = rocks(&engine);
    ticks(&mut engine, 205);
    assert_eq!(before - rocks(&engine), 5);
}

/// The asteroid's tile at `(x, y)` made one of a vein.
fn set_vein(engine: &mut GameEngine, (x, y): (u16, u16), ore: u16, rich: Richness) {
    let id = asteroid(engine);
    let rock = engine.grids_mut().get_mut(id).unwrap();
    let map = &mut rock.level_mut(0).unwrap().tile_map;
    map.set_vein(x, y, Vein { ore, rich }).unwrap();
}

/// Which tile of the asteroid the module works on.
fn working_on(engine: &GameEngine) -> Option<(u16, u16)> {
    target(engine.grids(), engine.defs(), spot()).map(|p| p.xy())
}

/// The player at the shuttle's helm.
fn at_the_helm(engine: &mut GameEngine) {
    let player = engine.player().unwrap();
    engine.ecs.entity_mut(player).insert((
        Position::new(SHIP, SHUTTLE_HELM.0, SHUTTLE_HELM.1 + 1, 0),
        Heading::N,
        Piloting::new(SHIP, 0, SHUTTLE_HELM),
    ));
}

#[test]
fn marked_rock_goes_first_then_veins_and_without_auto_mine_nothing_else() {
    let mut engine = mining(1);
    set_vein(&mut engine, (3, 4), 97, Richness::Normal);
    assert_eq!(working_on(&engine), Some((3, 4)), "past nearer rock");
    engine.grids_mut().get_mut(SHIP).unwrap().auto_mine = false;
    assert_eq!(working_on(&engine), None);
    engine.tick();
    let doing = status(engine.grids(), engine.defs(), spot());
    assert_eq!(doing, Some(Status::NoneMarked));

    let at = Position::new(asteroid(&engine), 5, 5, 0);
    engine.enqueue(PlayerCommand::MarkRock { at, on: true });
    engine.tick();
    assert_eq!(engine.take_notice(), Some(TAKE_THE_HELM));
    assert_eq!(working_on(&engine), None);
    at_the_helm(&mut engine);
    engine.enqueue(PlayerCommand::MarkRock { at, on: true });
    engine.tick();
    assert_eq!(working_on(&engine), Some((5, 5)));
    engine.enqueue(PlayerCommand::SetAutoMine { on: true });
    engine.tick();
    assert_eq!(working_on(&engine), Some((5, 5)), "still before the vein");

    // Marks are in a save, and go with the rock or on a second click.
    let loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(working_on(&loaded), Some((5, 5)));
    engine.enqueue(PlayerCommand::MarkRock { at, on: false });
    engine.tick();
    assert_eq!(working_on(&engine), Some((3, 4)));
    let sky = at.with_xy(0, 0);
    engine.enqueue(PlayerCommand::MarkRock { at: sky, on: true });
    engine.tick();
    assert_eq!(engine.take_notice(), Some("There is no rock there"));
}

#[test]
fn a_richer_vein_gives_more_and_the_trip_counts_it_until_the_ship_undocks() {
    let mined = |rich| {
        let mut engine = mining(1);
        set_vein(&mut engine, (0, 4), 97, rich);
        while ore_count(&engine) == 0 {
            engine.tick();
        }
        assert!(ore(&engine).iter().all(|&(_, kind, _)| kind == 97));
        let trip = engine.grids().get(SHIP).unwrap().mined.clone();
        assert_eq!(trip, Trip(vec![(97, ore_count(&engine).into())]));
        let lots = &engine.ecs.resource::<RecentLots>().0;
        assert_eq!((lots.len(), lots[0].module), (1, spot()));
        (ore_count(&engine), engine)
    };
    let gives = Defs::builtin().sectors.asteroids.gives;
    assert_eq!(mined(Richness::Poor).0, gives.poor);
    assert_eq!(mined(Richness::Normal).0, gives.normal);
    let (rich, mut engine) = mined(Richness::Rich);
    assert_eq!(rich, gives.rich);
    ticks(&mut engine, 100);
    let trip = &engine.grids().get(SHIP).unwrap().mined;
    assert_eq!(trip.0.len(), 2, "plain rock now: {trip:?}");
    assert_ne!(trip.0[0].0, 97, "the last kind first");
    assert!(engine.ecs.resource::<RecentLots>().0.len() < 2, "forgotten");
}

#[test]
fn a_bin_behind_the_wall_is_filled_and_then_the_floor() {
    let mut engine = mining(3);
    let bay = spot().with_xy(SPOT.0 - 2, SPOT.1);
    let ship = engine.grids_mut().get_mut(SHIP).unwrap();
    let map = &mut ship.level_mut(0).unwrap().tile_map;
    map.set_tile(bay.x, bay.y, TileKind::OreBin).unwrap();
    let stands = crate::game::storage::Stands::on(map, &bay);
    crate::game::storage::sync_tile(&mut engine.ecs, bay, stands);
    let unit = crate::game::storage::unit_at(&engine.ecs, bay).unwrap();
    let inside = |engine: &GameEngine| -> Vec<(u16, u16)> {
        let held = &engine.ecs.get::<crate::game::equipment::Contents>(unit);
        let held = held.map_or(Vec::new(), |c| c.0.clone());
        let item = |&e: &Entity| engine.ecs.get::<Item>(e).unwrap();
        held.iter()
            .map(item)
            .map(|i| (i.item_type_id, i.stack_count))
            .collect()
    };
    let ice = Ware {
        item: 116,
        variant: None,
    };
    stow(&mut engine.ecs, bay, ice, 470);
    assert_eq!(
        inside(&engine),
        [(116, 100); 4]
            .into_iter()
            .chain([(116, 70)])
            .collect::<Vec<_>>()
    );
    stow(&mut engine.ecs, bay, ice, 30);
    // 120 litres hold 480 of a quarter litre.
    assert_eq!(inside(&engine).iter().map(|i| i.1).sum::<u16>(), 480);
    assert_eq!(ore(&engine), [(bay, 116, 20)]);
    let steel = Ware {
        item: 4,
        variant: None,
    };
    stow(&mut engine.ecs, bay, steel, 1);
    assert_eq!(inside(&engine).len(), 5, "only ore goes in");
}

#[test]
fn a_loaded_game_goes_on_mining_with_its_ore() {
    let mut engine = mining(3);
    ticks(&mut engine, 150);
    assert!(ore_count(&engine) > 0);
    let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    assert_eq!(ore(&loaded), ore(&engine));
    ticks(&mut engine, 120);
    ticks(&mut loaded, 120);
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

#[test]
fn a_pile_tops_up_its_stacks_before_starting_another() {
    let mut engine = GameEngine::new_demo_scene();
    let at = Position::new(SHIP, 6, 4, 0);
    put_down(&mut engine.ecs, at, 98, 99); // stacks of 100
    pile_up(&mut engine.ecs, at, 98, 3);
    pile_up(&mut engine.ecs, at, 96, 2);
    let found = ore(&engine);
    assert_eq!(found, [(at, 96, 2), (at, 98, 2), (at, 98, 100)]);
}

#[test]
fn the_demo_can_build_a_module_or_two_and_has_no_ore() {
    let engine = GameEngine::new_demo_scene();
    let all = |kind| -> u32 {
        read::with::<Item>(&engine.ecs)
            .filter(|(_, i)| i.item_type_id == kind)
            .map(|(_, i)| u32::from(i.stack_count))
            .sum()
    };
    let floor = |kind| -> u32 {
        read::with::<Item>(&engine.ecs)
            .filter(|(e, i)| i.item_type_id == kind && e.contains::<Position>())
            .map(|(_, i)| u32::from(i.stack_count))
            .sum()
    };
    let cost = engine.defs().structure_cost(Structure::MiningModule);
    let affords = cost.iter().map(|&(k, n)| floor(k) / u32::from(n)).min();
    assert!((1..=2).contains(&affords.unwrap()), "{affords:?}");
    assert!(ORES.iter().all(|&k| all(k) == 0));
}
