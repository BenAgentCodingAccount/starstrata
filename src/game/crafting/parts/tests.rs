//! Tests of fitted parts: what they do to each machine, that none is lost,
//! and that crew and the possessed can fit them.

use super::*;
use crate::game::atmosphere::Atmosphere;
use crate::game::attack::Attack;
use crate::game::crafting::{ItemVariants, VariantRecord, Ware};
use crate::game::defs::{CraftStat, PLAIN};
use crate::game::equipment::Equipment;
use crate::game::fabricator::Pick;
use crate::game::medical::DamageKind;
use crate::game::power::fuel::ReactorFuel;
use crate::game::read;
use crate::game::structure_damage::hit_tile;
use crate::game::test_support::*;
use crate::game::world::{Decoration, Item, PersistId, SubfloorKind};
use crate::game::GameEngine;

const BOARD: u16 = 140;
const STEEL: u16 = 4;
const TITANIUM: u16 = 99;
const CAPACITOR: u16 = 141;
const MANIPULATOR: u16 = 142;
const CHASSIS: u16 = 146;
/// The machine under test.
const AT: (u16, u16) = (6, 4);
const REACTOR: (u16, u16) = (2, 2);

/// A walled room of the player's full of air: a `kind` at [`AT`] beside a
/// cable, a reactor on it, and the player before it, facing it.
fn room(kind: TileKind) -> (GameEngine, Entity, Entity) {
    let mut map = TileMap::filled(12, 12, TileKind::Floor);
    for i in 0..12 {
        for (x, y) in [(i, 0), (i, 11), (0, i), (11, i)] {
            map.set_tile(x, y, TileKind::Wall).unwrap();
        }
    }
    for x in 1..=10 {
        map.lay(x, 3, SubfloorKind::Cable).unwrap();
    }
    map.set_tile(AT.0, AT.1, kind).unwrap();
    let mut engine = GameEngine::new(map);
    engine.grids_mut().primary_mut().owner = crate::game::grid::GridOwner::Player;
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    let reactor = Position::primary(REACTOR.0, REACTOR.1);
    let reactor = engine.spawn_with_id((reactor, Decoration { kind: 1 }));
    spawn_crew_at(&mut engine, 6, 5);
    let who = crew_entity_at(&mut engine, 6, 5).unwrap();
    let gear = (Equipment::default(), Heading::N);
    engine.ecs.entity_mut(who).insert(gear);
    engine.set_player(who);
    engine.tick();
    (engine, reactor, who)
}

fn at() -> Position {
    Position::primary(AT.0, AT.1)
}

/// A `kind` as good as can be in everything, or as bad.
fn made(engine: &mut GameEngine, kind: u16, good: u16) -> InstalledPart {
    use CraftStat as S;
    let product = engine.defs().crafting.product(kind).unwrap();
    let stats: Vec<(S, u16)> = product.stats.iter().map(|s| (s.stat, good)).collect();
    let record = VariantRecord::made(kind, Some(4), stats);
    let variant = engine.ecs.resource_mut::<ItemVariants>().intern(record);
    InstalledPart {
        item: kind,
        variant: Some(variant),
    }
}

/// The stack of `part` that `who` carries.
fn carried_id(engine: &GameEngine, who: Entity, part: InstalledPart) -> u64 {
    let all = crate::game::equipment::carried::carried(&engine.ecs, who);
    let same = all
        .iter()
        .find(|c| as_part(&engine.ecs, c.item) == Some(part));
    engine.persist_id(same.expect("in hand").item).unwrap()
}

/// `who` gets `part` and fits it into what they face.
fn fits(engine: &mut GameEngine, who: Entity, part: InstalledPart) {
    let here = *engine.ecs.get::<Position>(who).unwrap();
    stock::give_made(&mut engine.ecs, who, here, (part.item, part.variant), 1);
    let id = carried_id(engine, who, part);
    engine.enqueue(PlayerCommand::Fit { item: id });
    engine.tick();
}

/// How many of exactly `part` there are as items.
fn loose(engine: &GameEngine, part: InstalledPart) -> u16 {
    let items = read::with::<Item>(&engine.ecs).map(|(_, i)| i);
    items
        .filter(|i| (i.item_type_id, i.variant) == (part.item, part.variant))
        .map(|i| i.stack_count)
        .sum()
}

fn mult(engine: &GameEngine, stat: Stat) -> u32 {
    StatOverrides::mult(engine.base_level().tile_override(AT.0, AT.1), stat)
}

#[test]
fn a_good_part_goes_in_does_its_work_and_comes_out_as_it_was() {
    let (mut engine, _, who) = room(TileKind::Refinery);
    assert!(engine.base_level().tile_overrides().is_empty());
    let (best, worst) = (
        made(&mut engine, MANIPULATOR, 1000),
        made(&mut engine, MANIPULATOR, 0),
    );
    fits(&mut engine, who, best);
    assert_eq!(mult(&engine, Stat::SpeedMult), 1700);
    assert_eq!(mult(&engine, Stat::PowerDrawMult), PLAIN);
    assert_eq!(loose(&engine, best), 0);
    // The same again is no use; another takes its place.
    fits(&mut engine, who, best);
    assert_eq!(loose(&engine, best), 1);
    fits(&mut engine, who, worst);
    assert_eq!(mult(&engine, Stat::SpeedMult), 800);
    assert_eq!((loose(&engine, best), loose(&engine, worst)), (2, 0));
    // A plain one is as none.
    let plain = InstalledPart {
        variant: None,
        ..best
    };
    fits(&mut engine, who, plain);
    assert!(engine.base_level().tile_overrides().is_empty());
    assert_eq!(loose(&engine, worst), 1);
}

#[test]
fn a_refinery_draws_and_fouls_less_and_works_faster() {
    let run = |good: Option<u16>| {
        let (mut engine, _, who) = room(TileKind::Refinery);
        for x in [8, 5] {
            let more = (Position::primary(x, 2), Decoration { kind: 1 });
            engine.spawn_with_id(more);
        }
        engine.tick();
        for kind in [BOARD, 145, MANIPULATOR] {
            if let Some(good) = good {
                let part = made(&mut engine, kind, good);
                fits(&mut engine, who, part);
            }
        }
        give(&mut engine, who, 97, 6);
        let ore = InstalledPart {
            item: 97,
            variant: None,
        };
        let ore = carried_id(&engine, who, ore);
        engine.enqueue(PlayerCommand::Refine { item: Some(ore) });
        engine.tick();
        engine.tick();
        let before = engine.base_level().atmos.mix(5, 4);
        engine.tick();
        let level = engine.base_level();
        let draw = engine.look_at(AT.0, AT.1).unwrap().power_draw;
        let after = level.atmos.mix(5, 4);
        let warmed = after.temperature.saturating_sub(before.temperature);
        (level.refining[&AT].done, draw, warmed)
    };
    let (plain, best) = (run(None), run(Some(1000)));
    let def = GameEngine::new_with_test_room();
    assert_eq!(plain.1, def.defs().tile(TileKind::Refinery).power_draw);
    assert_eq!(best.1, crate::game::defs::scaled(plain.1, 600));
    assert!(best.0 * 10 >= plain.0 * 16, "{best:?} {plain:?}");
    assert!(best.2 < plain.2, "{best:?} {plain:?}");
}

#[test]
fn a_bank_holds_and_passes_more_and_what_no_longer_fits_is_lost() {
    let (mut engine, _, who) = room(TileKind::Battery);
    let def = engine.defs().battery();
    let (best, worst) = (
        made(&mut engine, CAPACITOR, 1000),
        made(&mut engine, CAPACITOR, 0),
    );
    fits(&mut engine, who, best);
    let most = crate::game::defs::scaled(def.capacity, 2200);
    assert_eq!(engine.power_status().networks[0].storage, most);
    let charge = |e: &GameEngine| e.base_level().batteries.get(&AT).copied().unwrap_or(0);
    let before = charge(&engine);
    engine.tick();
    let gained = charge(&engine) - before;
    assert_eq!(
        gained,
        crate::game::defs::scaled(def.max_charge_rate, 2200),
        "more than a plain one takes"
    );
    engine.base_level_mut().batteries.insert(AT, most);
    // It loads with more in it than a plain one holds.
    let state = engine.sim_state();
    let mut loaded = GameEngine::from_sim_state(&state).unwrap();
    assert_eq!(loaded.sim_state(), state);
    loaded.tick();
    engine.tick();
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    fits(&mut engine, who, worst);
    assert!(charge(&engine) <= crate::game::defs::scaled(def.capacity, 700));
}

#[test]
fn a_turrets_shots_hit_harder_and_reach_further() {
    let (mut engine, _, who) = room(TileKind::LaserTurret);
    let range = |e: &GameEngine| crate::game::turrets::range_of(e.defs(), e.grids(), at());
    let before = range(&engine);
    for kind in [143, 144] {
        let part = made(&mut engine, kind, 1000);
        fits(&mut engine, who, part);
    }
    assert_eq!(range(&engine), before * 3 / 2);
    assert_eq!(mult(&engine, Stat::Damage), 1700);
    assert_eq!(mult(&engine, Stat::SpreadMult), 500);
}

#[test]
fn a_reactor_gives_more_burns_less_and_fails_less() {
    let (mut engine, reactor, who) = room(TileKind::Machine);
    let place = |engine: &mut GameEngine| {
        let below = Position::primary(REACTOR.0, REACTOR.1 + 1);
        engine.ecs.entity_mut(who).insert(below);
    };
    place(&mut engine);
    let parts = [CAPACITOR, BOARD, CHASSIS].map(|kind| made(&mut engine, kind, 1000));
    for part in parts {
        fits(&mut engine, who, part);
    }
    let stats = engine.ecs.get::<StatOverrides>(reactor).unwrap();
    let mults = [
        (Stat::PowerOutputMult, 1500),
        (Stat::FuelBurnMult, 600),
        (Stat::FaultChanceMult, 300),
        (Stat::WasteOutputMult, 400),
    ];
    for (stat, much) in mults {
        assert_eq!(StatOverrides::mult(Some(stats), stat), much, "{stat:?}");
    }
    engine.tick();
    let whole = engine.defs().power_output(1);
    assert_eq!(engine.power_status().networks[0].supply, whole * 3 / 2);
    let left = |e: &GameEngine| e.ecs.get::<ReactorFuel>(reactor).unwrap().0;
    let burns = |e: &mut GameEngine| {
        let before = left(e);
        (0..100).for_each(|_| e.tick());
        before - left(e)
    };
    let thrifty = burns(&mut engine);
    engine.ecs.entity_mut(reactor).remove::<StatOverrides>();
    // It drew the same out of less, so by its load it burns more of both.
    assert!(thrifty < burns(&mut engine));
    // Saved, and the very parts come back when it is taken down.
    let state = engine.sim_state();
    assert_eq!(
        GameEngine::from_sim_state(&state).unwrap().sim_state(),
        state
    );
    plain_work(&mut engine);
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Deconstruct,
    });
    (0..2000).for_each(|_| engine.tick());
    for part in parts {
        assert_eq!(loose(&engine, part), 1, "{part:?}");
    }
}

/// Break the tile under test.
fn wreck(engine: &mut GameEngine) {
    let blast = Attack::new(1_000_000, DamageKind::Brute);
    with_grids(&mut engine.ecs, |world, grids| {
        hit_tile(world, grids, at(), blast);
    });
    engine.tick();
}

#[test]
fn a_wreck_keeps_its_parts_and_what_leaves_none_drops_them() {
    let (mut engine, _, who) = room(TileKind::Refinery);
    let part = made(&mut engine, MANIPULATOR, 1000);
    fits(&mut engine, who, part);
    wreck(&mut engine);
    let map = &engine.base_level().tile_map;
    assert!(map.wreck(AT.0, AT.1).is_some());
    assert_eq!(loose(&engine, part), 0);
    assert_eq!(mult(&engine, Stat::SpeedMult), PLAIN, "broken");
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(AT.0, AT.1, TileKind::Refinery).unwrap();
    assert_eq!(mult(&engine, Stat::SpeedMult), 1700, "mended");

    let (mut engine, _, who) = room(TileKind::LaserTurret);
    let part = made(&mut engine, 144, 1000);
    fits(&mut engine, who, part);
    wreck(&mut engine);
    assert_eq!(loose(&engine, part), 1);
    assert!(engine.base_level().installed_parts.is_empty());
}

#[test]
fn a_part_put_into_a_site_is_built_in_or_comes_back() {
    use crate::game::construction::Structure;
    let build = SiteAction::Build(Structure::Refinery);
    let start = || {
        let (mut engine, _, who) = room(TileKind::Floor);
        plain_work(&mut engine);
        let site = ConstructionSite {
            action: build,
            progress: 0,
        };
        engine.spawn_with_id((at(), site));
        let part = made(&mut engine, MANIPULATOR, 1000);
        fits(&mut engine, who, part);
        assert_eq!(loose(&engine, part), 0);
        (engine, part)
    };
    let (mut engine, part) = start();
    engine.enqueue(PlayerCommand::CancelSite);
    engine.tick();
    assert_eq!(loose(&engine, part), 1);

    let (mut engine, part) = start();
    engine.enqueue(PlayerCommand::Interact);
    for _ in 0..2000 {
        engine.tick();
    }
    assert_eq!(engine.tile_map().tile(AT.0, AT.1), Some(TileKind::Refinery));
    assert_eq!(mult(&engine, Stat::SpeedMult), 1700);
    assert_eq!(loose(&engine, part), 0);
}

#[test]
fn what_the_possessed_carries_goes_in_as_they_begin_building() {
    use crate::game::construction::Structure;
    let build = SiteAction::Build(Structure::Refinery);
    let (mut engine, _, who) = room(TileKind::Floor);
    let parts = [0, 1000].map(|good| made(&mut engine, MANIPULATOR, good));
    let here = *engine.ecs.get::<Position>(who).unwrap();
    for part in parts {
        stock::give_made(&mut engine.ecs, who, here, (part.item, part.variant), 1);
    }
    let best = |i: &Item| (i.item_type_id, i.variant) == (parts[1].item, parts[1].variant);
    let item = (read::with::<Item>(&engine.ecs))
        .find(|(_, i)| best(i))
        .and_then(|(e, _)| Some(e.get::<PersistId>()?.0))
        .expect("carried");
    engine.spawn_with_id((
        at(),
        ConstructionSite {
            action: build,
            progress: 0,
        },
    ));
    engine.enqueue(PlayerCommand::Fit { item });
    engine.tick();
    assert_eq!((loose(&engine, parts[1]), loose(&engine, parts[0])), (0, 1));
}

/// The picks that change only the manipulator of the refinery at [`AT`].
fn with_arm(engine: &GameEngine, arm: InstalledPart) -> Vec<Pick> {
    let mut picks = engine.build_picks(at(), REFIT);
    let ware = Ware {
        item: arm.item,
        variant: arm.variant,
    };
    let slot = picks.iter().position(|p| p.item() == MANIPULATOR).unwrap();
    picks[slot] = Pick::This(ware);
    picks
}

const REFIT: SiteAction = SiteAction::Refit(Host::Tile(TileKind::Refinery));

/// Run until nothing is planned or being worked on at [`AT`].
fn until_done(engine: &mut GameEngine) {
    for _ in 0..4000 {
        let sites = read::with::<ConstructionSite>(&engine.ecs).count();
        if engine.plan_at(at()).is_none() && sites == 0 {
            return;
        }
        engine.tick();
    }
    panic!("not done in time");
}

/// `who` knows all there is to know, and nobody is them.
fn skilled(engine: &mut GameEngine, who: Entity) {
    engine.release_player();
    let skills = crate::game::skills::Skills([10; crate::game::defs::SKILL_COUNT]);
    engine.ecs.entity_mut(who).insert(skills);
}

#[test]
fn crew_change_the_parts_that_were_chosen_and_no_other() {
    let (mut engine, _, who) = room(TileKind::Refinery);
    let [old, new] = [0, 1000].map(|good| made(&mut engine, MANIPULATOR, good));
    let board = made(&mut engine, BOARD, 500);
    fits(&mut engine, who, old);
    fits(&mut engine, who, board);
    skilled(&mut engine, who);
    let on = Position::primary(9, 9);
    stock::pile_up_made(&mut engine.ecs, on, (new.item, new.variant), 2);
    assert_eq!(engine.refit_at(at()), Some(REFIT));
    let picks = with_arm(&engine, new);
    assert_eq!(engine.place_line(at(), at(), REFIT, None, &picks), 1);
    until_done(&mut engine);
    assert_eq!(mult(&engine, Stat::SpeedMult), 1700);
    assert_eq!((loose(&engine, new), loose(&engine, old)), (1, 1));
    assert_eq!(loose(&engine, board), 0, "it stayed where it was");
}

#[test]
fn the_same_parts_again_are_no_job() {
    let (mut engine, _, who) = room(TileKind::Refinery);
    let arm = made(&mut engine, MANIPULATOR, 700);
    fits(&mut engine, who, arm);
    engine.release_player();
    let picks = engine.build_picks(at(), REFIT);
    assert_eq!(picks, with_arm(&engine, arm));
    assert_eq!(engine.place_line(at(), at(), REFIT, None, &picks), 0);
    assert!(engine.plan_at(at()).is_none());
    // Nor is there one where nothing has sockets.
    let floor = Position::primary(8, 8);
    assert_eq!(engine.refit_at(floor), None);
    assert_eq!(engine.place_line(floor, floor, REFIT, None, &picks), 0);
}

#[test]
fn the_possessed_change_parts_with_what_they_carry() {
    let (mut engine, _, who) = room(TileKind::Refinery);
    let [old, new] = [0, 1000].map(|good| made(&mut engine, MANIPULATOR, good));
    fits(&mut engine, who, old);
    let here = *engine.ecs.get::<Position>(who).unwrap();
    stock::give_made(&mut engine.ecs, who, here, (new.item, new.variant), 1);
    let picks = with_arm(&engine, new);
    engine.enqueue(PlayerCommand::PlaceMade {
        action: REFIT,
        facing: None,
        picks: picks.iter().copied().collect(),
    });
    for _ in 0..300 {
        engine.tick();
    }
    assert_eq!(mult(&engine, Stat::SpeedMult), 1700);
    assert_eq!((loose(&engine, new), loose(&engine, old)), (0, 1));
}

#[test]
fn a_part_that_is_missing_is_made_and_then_fitted() {
    let (mut engine, _, who) = room(TileKind::Refinery);
    skilled(&mut engine, who);
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(9, 4, TileKind::Fabricator).unwrap();
    for (x, y) in [(8, 2), (5, 2), (2, 4)] {
        engine.spawn_with_id((Position::primary(x, y), Decoration { kind: 1 }));
    }
    // The plan waits without a word while someone makes it.
    let rows = |engine: &GameEngine| {
        let slots = engine.build_slots(REFIT);
        let slot = slots
            .iter()
            .position(|s| s.which && s.name.contains("Manip"));
        let slot = slot.expect("a socket for it");
        (slot, engine.build_choices(at(), REFIT, slot).unwrap())
    };
    assert!(rows(&engine).1.orders.is_empty(), "nothing to make it of");
    for item in [STEEL, TITANIUM, 5, 6, 148, 101, 117] {
        stock::put_down(&mut engine.ecs, Position::primary(9, 9), item, 10);
    }
    let (slot, all) = rows(&engine);
    let order = all.orders.first().expect("something can be made").clone();
    let like = engine.would_make(at(), &order).expect("known beforehand");
    let mut orders = vec![None; engine.build_slots(REFIT).len()];
    orders[slot] = Some(order);
    let picks = engine.build_picks(at(), REFIT);
    let spot = (at(), at());
    assert_eq!(engine.plan_made(spot, REFIT, None, (&picks, &orders)), 1);
    let (_, _, waits) = engine.plan_picks(at()).unwrap();
    assert_eq!(waits, orders, "reopened, it is as it was");
    until_done(&mut engine);
    let fitted = fitted_at(&engine.ecs, engine.grids(), at()).expect("fitted");
    let arm = fitted.get(MANIPULATOR).expect("the one made");
    let variants = engine.ecs.resource::<ItemVariants>();
    let is = variants.get(arm.variant.unwrap()).expect("one of a kind");
    assert_eq!(is.material, like.material);
    for &(stat, n) in &like.stats {
        assert_eq!(is.stat(stat), Some(n), "{stat:?} as it was shown");
    }
}

#[test]
fn what_is_ordered_goes_when_its_plan_does() {
    let (mut engine, _, who) = room(TileKind::Refinery);
    skilled(&mut engine, who);
    let map = &mut engine.base_level_mut().tile_map;
    map.set_tile(9, 4, TileKind::Fabricator).unwrap();
    for item in [STEEL, TITANIUM, 5, 6, 148, 101, 117] {
        stock::put_down(&mut engine.ecs, Position::primary(9, 9), item, 10);
    }
    let slots = engine.build_slots(REFIT).len();
    let slot = (0..slots).find(|&i| {
        let all = engine.build_choices(at(), REFIT, i);
        all.is_some_and(|all| !all.orders.is_empty())
    });
    let slot = slot.expect("something can be made");
    let all = engine.build_choices(at(), REFIT, slot).unwrap();
    let mut orders = vec![None; slots];
    orders[slot] = Some(all.orders[0].clone());
    let picks = engine.build_picks(at(), REFIT);
    let spot = (at(), at());
    assert_eq!(engine.plan_made(spot, REFIT, None, (&picks, &orders)), 1);
    let queued = |e: &GameEngine| {
        let all = e.base_level().fabricators.values();
        all.map(|f| f.queue.len()).sum::<usize>()
    };
    assert_eq!(queued(&engine), 1);
    // Chosen again, it is not ordered twice.
    assert!(engine.choose_materials(at(), &picks, &orders));
    assert_eq!(queued(&engine), 1);
    engine.cancel_in(at(), at());
    for _ in 0..100 {
        engine.tick();
    }
    assert_eq!(queued(&engine), 0);
}
