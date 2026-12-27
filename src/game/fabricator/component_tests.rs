//! Tests of making components, which come out as good as what they are made
//! of and who made them (`crate::game::crafting`).

use super::tests::*;
use super::*;
use crate::game::crafting::{grade, variant_of};
use crate::game::defs::{CraftStat, FabTab};
use crate::game::read;
use crate::game::GameEngine;

const STEEL: u16 = 4;
const TITANIUM: u16 = 99;
const CHASSIS: u16 = 146;
/// Recipes in `fabricator.ron`.
const CHASSIS_RECIPE: u16 = 74;

/// Queue `runs` of `recipe`, made of plain `of`, one for each slot.
fn queue_of(engine: &mut GameEngine, recipe: u16, of: &[u16], runs: u16) {
    let order = Order {
        recipe,
        runs,
        picks: of.iter().map(|&k| Pick::This(k.into())).collect(),
        maker: Maker::Best,
        plan: None,
    };
    engine.order_fabrication(at(), order);
}

/// The stacks of `kind`, first made first.
fn stacks(engine: &GameEngine, kind: u16) -> Vec<Item> {
    let all = read::with::<Item>(&engine.ecs).filter(|(_, i)| i.item_type_id == kind);
    let mut all: Vec<(Entity, Item)> = all.map(|(e, i)| (e.id(), *i)).collect();
    all.sort_unstable_by_key(|(e, _)| engine.persist_id(*e));
    all.into_iter().map(|(_, i)| i).collect()
}

fn integrity(engine: &GameEngine, item: Item) -> u16 {
    let record = variant_of(&engine.ecs, item).expect("it is made of something");
    record.stat(CraftStat::Integrity).unwrap()
}

#[test]
fn the_same_batch_stacks_and_another_material_or_maker_does_not() {
    let mut engine = room(2);
    let who = worker(&mut engine, (6, 5), 3);
    put(&mut engine, (4, 6), STEEL, 20);
    put(&mut engine, (8, 6), TITANIUM, 4);
    queue_of(&mut engine, CHASSIS_RECIPE, &[STEEL], 2);
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 2);
    let first = stacks(&engine, CHASSIS);
    assert_eq!(first.len(), 1, "two of the same on one stack");
    assert!(first[0].variant.is_some());

    queue_of(&mut engine, CHASSIS_RECIPE, &[TITANIUM], 1);
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 3);
    assert_eq!(stacks(&engine, CHASSIS).len(), 2);

    engine
        .ecs
        .entity_mut(who)
        .insert(skills::Skills([9; crate::game::defs::SKILL_COUNT]));
    queue_of(&mut engine, CHASSIS_RECIPE, &[STEEL], 1);
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 4);
    let all = stacks(&engine, CHASSIS);
    assert_eq!(all.len(), 3);
    assert!(integrity(&engine, all[2]) > integrity(&engine, all[0]));
    assert_eq!(engine.ecs.resource::<ItemVariants>().len(), 3);
}

#[test]
fn what_is_kept_is_made_of_what_is_on_its_list_and_nothing_else() {
    const ALLOY: u16 = 100;
    let mut engine = room(2);
    worker(&mut engine, (6, 5), 5);
    put(&mut engine, (4, 6), STEEL, 20);
    let titanium = [Pick::This(TITANIUM.into())];
    let kept = engine.kept_of(CHASSIS_RECIPE, &titanium, Maker::Best);
    let mut kept = kept.unwrap();
    kept.count = 2;
    kept.lists[0].push(ALLOY);
    engine.keep_in_stock(at(), kept);
    let wait = |engine: &mut GameEngine| (0..200).for_each(|_| engine.tick());
    wait(&mut engine);
    assert_eq!(count(&engine, STEEL), 20, "steel is not on it");
    // The first on it there is enough of.
    put(&mut engine, (8, 6), ALLOY, 4);
    put(&mut engine, (8, 7), TITANIUM, 3);
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 1);
    assert_eq!((count(&engine, ALLOY), count(&engine, TITANIUM)), (0, 3));
    put(&mut engine, (8, 7), TITANIUM, 9);
    put(&mut engine, (8, 6), ALLOY, 9);
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 2);
    wait(&mut engine);
    assert_eq!((count(&engine, ALLOY), count(&engine, TITANIUM)), (9, 8));
    let view = engine.fabricator_view(at()).unwrap();
    let made = view.recipes.iter().find(|r| r.id == CHASSIS_RECIPE);
    assert_eq!(made.unwrap().have, 2);
}

#[test]
fn what_is_stuck_is_passed_over_until_it_can_be_made() {
    let mut engine = room(2);
    worker(&mut engine, (6, 5), 5);
    put(&mut engine, (4, 6), TITANIUM, 8);
    queue_of(&mut engine, CHASSIS_RECIPE, &[STEEL], 1);
    queue_of(&mut engine, CHASSIS_RECIPE, &[TITANIUM], 2);
    let line = |e: &GameEngine| e.fabricator_view(at()).unwrap().queue[0].clone();
    assert_eq!(line(&engine).stuck.as_deref(), Some("needs 4 Steel Sheet"));
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 1);
    put(&mut engine, (4, 7), STEEL, 4);
    // The one it is at is finished first.
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 3);
    assert_eq!(count(&engine, STEEL), 0);
    assert_eq!(queue(&mut engine), []);
}

#[test]
fn only_the_maker_it_is_given_to_makes_it() {
    let mut engine = room(2);
    let good = worker(&mut engine, (10, 10), 8);
    let poor = worker(&mut engine, (6, 5), 2);
    put(&mut engine, (4, 6), STEEL, 20);
    let level = |e: &GameEngine| {
        let made = stacks(e, CHASSIS).into_iter().last().unwrap();
        integrity(e, made)
    };
    // The best there is by itself, though someone else stands at it.
    queue_of(&mut engine, CHASSIS_RECIPE, &[STEEL], 1);
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 1);
    let by_good = level(&engine);
    let order = |maker| Order {
        recipe: CHASSIS_RECIPE,
        runs: 1,
        picks: vec![Pick::This(STEEL.into())],
        maker,
        plan: None,
    };
    let poor_id = engine.persist_id(poor).unwrap();
    engine.order_fabrication(at(), order(Maker::This(poor_id)));
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 2);
    assert!(level(&engine) < by_good);
    // With them gone nobody else takes it over.
    engine.order_fabrication(at(), order(Maker::This(poor_id)));
    engine.ecs.despawn(poor);
    for _ in 0..300 {
        engine.tick();
    }
    assert_eq!(count(&engine, CHASSIS), 2);
    let view = engine.fabricator_view(at()).unwrap();
    let why = view.queue[0].stuck.as_deref();
    assert_eq!(why, Some("who was to make it can't"));
    assert!(engine.ecs.get_entity(good).is_some());
}

#[test]
fn what_the_window_says_is_what_comes_out() {
    let mut engine = room(2);
    worker(&mut engine, (6, 5), 6);
    worker(&mut engine, (9, 9), 2);
    put(&mut engine, (4, 6), STEEL, 4);
    put(&mut engine, (8, 9), STEEL, 7);
    let picks = [Pick::This(STEEL.into())];
    let say = |maker| {
        let said = engine.recipe_preview(at(), CHASSIS_RECIPE, &picks, maker);
        said.unwrap()
    };
    let (best, anyone) = (say(Maker::Best), say(Maker::Anyone));
    assert_eq!(best.maker.as_ref().map(|m| m.1), Some(6));
    for (b, a) in best.stats.iter().zip(&anyone.stats) {
        assert!(b.from == b.to && b.to < b.best, "{b:?}");
        assert!(a.from < a.to && a.to == b.to, "{a:?}");
    }
    let all = engine.recipe_choices(at(), CHASSIS_RECIPE, 0).unwrap();
    let steel = &all.rows[0];
    assert_eq!((steel.ware.item, steel.have), (STEEL, 11));
    assert_eq!(steel.near, Some(2), "the nearest of both");
    assert_eq!(steel.numbers.len(), all.columns.len());
    queue_of(&mut engine, CHASSIS_RECIPE, &[STEEL], 1);
    // What is queued is not there to be chosen again.
    let all = engine.recipe_choices(at(), CHASSIS_RECIPE, 0).unwrap();
    assert_eq!(all.rows[0].have, 7);
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 1);
    let made = variant_of(&engine.ecs, stacks(&engine, CHASSIS)[0]).unwrap();
    for said in &best.stats {
        assert_eq!(made.stat(said.stat), Some(said.to));
    }
}

#[test]
fn the_queue_can_be_put_in_another_order() {
    let mut engine = room(0);
    for (recipe, runs) in [(1, 3), (2, 1), (CHASSIS_RECIPE, 2)] {
        engine.queue_fabrication(at(), recipe, runs);
    }
    engine.move_fabrication(at(), 2, true);
    engine.move_fabrication(at(), 0, true);
    engine.move_fabrication(at(), 2, false);
    assert_eq!(queue(&mut engine), [(1, 3), (CHASSIS_RECIPE, 2), (2, 1)]);
    engine.move_fabrication(at(), 0, false);
    engine.set_fabrication_runs(at(), 1, 9);
    engine.set_fabrication_runs(at(), 2, 0);
    engine.set_fabrication_runs(at(), 7, 4);
    assert_eq!(queue(&mut engine), [(CHASSIS_RECIPE, 2), (1, 9)]);
}

#[test]
fn a_materials_variant_goes_in_and_comes_back_out_as_it_was() {
    let mut engine = room(2);
    worker(&mut engine, (10, 10), 5);
    let hard = grade::graded(&mut engine.ecs, STEEL, 9).unwrap();
    let sheets = Item {
        variant: Some(hard),
        ..engine.defs().new_item(STEEL, 2)
    };
    engine.spawn_with_id((Position::primary(6, 6), sheets));
    put(&mut engine, (6, 7), STEEL, 9);
    // Two of the four there have to be: no other steel will do.
    let order = Order {
        recipe: CHASSIS_RECIPE,
        runs: 1,
        picks: vec![Pick::This(Ware::of(&sheets))],
        maker: Maker::Best,
        plan: None,
    };
    engine.order_fabrication(at(), order);
    let loaded = |e: &GameEngine| {
        let level = level_of(e.grids(), at()).unwrap();
        let its = level.fabricators.get(&AT);
        its.map_or(0, |f| f.loaded.iter().sum::<u16>())
    };
    until(&mut engine, 600, |e| loaded(e) == 2);
    let mut again = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(again.canonical_hash(), engine.canonical_hash());
    again.set_fabrication_runs(at(), 0, 0);
    again.tick();
    assert_eq!(loaded(&again), 0);
    let out = stacks(&again, STEEL);
    let mut out: Vec<_> = out.iter().map(|i| (i.variant, i.stack_count)).collect();
    out.sort_unstable();
    assert_eq!(out, [(None, 9), (Some(hard), 2)]);
    // Plain steel goes on no stack of it.
    let here = Position::primary(2, 2);
    stock::pile_up_made(&mut again.ecs, here, (STEEL, Some(hard)), 3);
    stock::pile_up(&mut again.ecs, here, STEEL, 3);
    stock::pile_up_made(&mut again.ecs, here, (STEEL, Some(hard)), 3);
    let there = read::with::<Item>(&again.ecs);
    let there = there.filter(|(e, _)| e.get::<Position>() == Some(&here));
    let mut counts: Vec<_> = there.map(|(_, i)| (i.variant, i.stack_count)).collect();
    counts.sort_unstable();
    assert_eq!(counts, [(None, 3), (Some(hard), 6)]);
}

#[test]
fn there_is_one_recipe_for_each_component() {
    let engine = room(1);
    let defs = engine.defs();
    let recipes = defs.fabricator.recipes.iter();
    let made = recipes.filter(|r| matches!(r.tab, FabTab::Circuits | FabTab::Fittings));
    let mut kinds: Vec<u16> = made.map(|r| r.output.0).collect();
    kinds.sort_unstable();
    let mut products: Vec<u16> = defs.crafting.products.iter().map(|p| p.item).collect();
    products.sort_unstable();
    assert_eq!(kinds, products);
}

/// One `kind` made of `from`, one for each slot, by someone at level 5.
fn put_made(engine: &mut GameEngine, (x, y): (u16, u16), kind: u16, from: &[u16]) -> Ware {
    let from: Vec<Ware> = from.iter().map(|&item| item.into()).collect();
    let variant = crafting::make(&mut engine.ecs, kind, &from, 5);
    stock::pile_up_made(&mut engine.ecs, Position::primary(x, y), (kind, variant), 1);
    Ware {
        item: kind,
        variant,
    }
}

#[test]
fn a_gun_is_made_of_the_components_chosen() {
    const PISTOL_RECIPE: u16 = 80;
    const PISTOL: u16 = 85;
    let mut engine = room(2);
    worker(&mut engine, (6, 5), 5);
    // The steel one is nearer.
    put_made(&mut engine, (5, 6), CHASSIS, &[STEEL]);
    let titanium = put_made(&mut engine, (9, 9), CHASSIS, &[TITANIUM]);
    let arm = put_made(&mut engine, (4, 6), 142, &[STEEL, 148]);
    let all = engine.recipe_choices(at(), PISTOL_RECIPE, 0).unwrap();
    let rows = all.rows.iter().map(|r| (r.name.as_str(), r.have, r.near));
    let rows: Vec<_> = rows.collect();
    assert_eq!(
        rows,
        [
            ("Steel Chassis", 1, Some(2)),
            ("Titanium Chassis", 1, Some(5))
        ]
    );
    let order = Order {
        recipe: PISTOL_RECIPE,
        runs: 1,
        picks: vec![Pick::This(titanium), Pick::This(arm)],
        maker: Maker::Best,
        plan: None,
    };
    engine.order_fabrication(at(), order);
    until(&mut engine, 600, |e| stacks(e, CHASSIS).len() == 1);
    let state = engine.sim_state();
    let mut engine = GameEngine::from_sim_state(&state).unwrap();
    assert_eq!(engine.sim_state(), state);
    until(&mut engine, 3000, |e| count(e, PISTOL) == 1);
    let gun = stacks(&engine, PISTOL)[0];
    assert_eq!(crafting::name_of(&engine.ecs, gun), "Titanium Pistol");
    let left = stacks(&engine, CHASSIS);
    assert_eq!(left.len(), 1);
    assert_eq!(crafting::name_of(&engine.ecs, left[0]), "Steel Chassis");
}

#[test]
fn a_save_whose_items_are_what_they_cannot_be_is_refused() {
    use crate::game::state::ComponentRecord;
    let mut engine = room(1);
    let from = [STEEL.into()];
    let variant = crafting::make(&mut engine.ecs, CHASSIS, &from, 5);
    let item = Item {
        variant,
        ..engine.defs().new_item(CHASSIS, 1)
    };
    engine.spawn_with_id((Position::primary(2, 2), item));
    let state = engine.sim_state();
    let loaded = GameEngine::from_sim_state(&state).unwrap();
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    assert_eq!(stacks(&loaded, CHASSIS), [item]);
    assert_eq!(integrity(&loaded, item), integrity(&engine, item));

    let mut gone = state.clone();
    gone.item_variants = ItemVariants::default();
    assert!(
        GameEngine::from_sim_state(&gone).is_err(),
        "no such variant"
    );
    let mut other = state.clone();
    for c in other.entities.iter_mut().flat_map(|e| &mut e.components) {
        if let ComponentRecord::Item(i) = c {
            i.item_type_id = STEEL;
        }
    }
    assert!(
        GameEngine::from_sim_state(&other).is_err(),
        "of another kind"
    );
}

#[test]
fn in_the_hand_only_the_same_thing_goes_on_a_stack() {
    use crate::game::equipment::rules::pick_up;
    let mut engine = room(1);
    let who = worker(&mut engine, (3, 3), 5);
    let mut made = |level| {
        let from = [STEEL.into()];
        crafting::make(&mut engine.ecs, CHASSIS, &from, level)
    };
    let (good, better) = (made(3), made(8));
    let here = Position::primary(3, 3);
    for variant in [good, better, good] {
        let item = Item {
            variant,
            ..engine.defs().new_item(CHASSIS, 1)
        };
        let item = engine.spawn_with_id((here, item));
        pick_up(&mut engine.ecs, who, item, 1).unwrap();
    }
    let mut held = engine.carried_list(who);
    held.sort_by_key(|r| r.count);
    let counts: Vec<u16> = held.iter().map(|r| r.count).collect();
    assert_eq!(counts, [1, 2]);
    assert!(held.iter().all(|r| r.name == "Steel Chassis"));
}
