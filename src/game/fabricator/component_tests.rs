//! Tests of making components, which come out as good as what they are made
//! of and who made them (`crate::game::crafting`).

use super::tests::*;
use super::*;
use crate::game::crafting::{variant_of, ItemVariants, VariantRecord};
use crate::game::defs::{CraftStat, FabTab};
use crate::game::read;
use crate::game::GameEngine;

const STEEL: u16 = 4;
const TITANIUM: u16 = 99;
const CHASSIS: u16 = 146;
/// Recipes in `fabricator.ron`.
const STEEL_CHASSIS: u16 = 74;
const TITANIUM_CHASSIS: u16 = 75;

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
    engine.queue_fabrication(at(), STEEL_CHASSIS, 2);
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 2);
    let first = stacks(&engine, CHASSIS);
    assert_eq!(first.len(), 1, "two of the same on one stack");
    assert!(first[0].variant.is_some());

    engine.queue_fabrication(at(), TITANIUM_CHASSIS, 1);
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 3);
    assert_eq!(stacks(&engine, CHASSIS).len(), 2);

    engine
        .ecs
        .entity_mut(who)
        .insert(skills::Skills([9; crate::game::defs::SKILL_COUNT]));
    engine.queue_fabrication(at(), STEEL_CHASSIS, 1);
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 4);
    let all = stacks(&engine, CHASSIS);
    assert_eq!(all.len(), 3);
    assert!(integrity(&engine, all[2]) > integrity(&engine, all[0]));
    assert_eq!(engine.ecs.resource::<ItemVariants>().len(), 3);
}

#[test]
fn what_is_kept_in_stock_counts_only_its_own_material() {
    let mut engine = room(2);
    worker(&mut engine, (6, 5), 5);
    put(&mut engine, (4, 6), STEEL, 20);
    put(&mut engine, (8, 6), TITANIUM, 8);
    engine.queue_fabrication(at(), STEEL_CHASSIS, 1);
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 1);
    engine.keep_fabricated(at(), TITANIUM_CHASSIS, 1);
    until(&mut engine, 1500, |e| count(e, CHASSIS) == 2);
    assert_eq!(count(&engine, TITANIUM), 4);
    for _ in 0..200 {
        engine.tick();
    }
    assert_eq!(count(&engine, TITANIUM), 4, "one was to be kept");
    let view = engine.fabricator_view(at()).unwrap();
    let have = |id| view.recipes.iter().find(|r| r.id == id).unwrap();
    assert_eq!(have(TITANIUM_CHASSIS).output.have, 1);
    assert_eq!(have(TITANIUM_CHASSIS).output.name, "Titanium Chassis");
    assert_eq!(have(76).output.have, 0, "none of alloy");
}

#[test]
fn a_materials_variant_goes_in_and_comes_back_out_as_it_was() {
    let mut engine = room(2);
    worker(&mut engine, (10, 10), 5);
    let mut props = engine.defs().crafting.material(STEEL).unwrap().props;
    props.hardness = 90;
    let hard = VariantRecord::mineral(STEEL, props);
    let hard = engine.ecs.resource_mut::<ItemVariants>().intern(hard);
    let sheets = Item {
        variant: Some(hard),
        ..engine.defs().new_item(STEEL, 2)
    };
    engine.spawn_with_id((Position::primary(6, 6), sheets));
    // Two of the four there have to be.
    engine.queue_fabrication(at(), STEEL_CHASSIS, 1);
    let loaded = |e: &GameEngine| {
        let level = level_of(e.grids(), at()).unwrap();
        let its = level.fabricators.get(&AT);
        its.map_or(0, |f| f.loaded.iter().map(|l| l.count).sum::<u16>())
    };
    until(&mut engine, 600, |e| loaded(e) == 2);
    let mut again = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
    assert_eq!(again.canonical_hash(), engine.canonical_hash());
    again.clear_fabrication(at(), STEEL_CHASSIS);
    again.tick();
    assert_eq!(loaded(&again), 0);
    let out = stacks(&again, STEEL);
    assert_eq!((out[0].variant, out[0].stack_count), (Some(hard), 2));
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
fn every_component_recipe_is_named_for_what_it_makes() {
    let engine = room(1);
    let defs = engine.defs();
    let recipes = defs.fabricator.recipes.iter();
    let made = recipes.filter(|r| matches!(r.tab, FabTab::Circuits | FabTab::Fittings));
    let mut families = std::collections::BTreeSet::new();
    for r in made {
        let material = r.material(defs).expect("goes by what it is made of");
        assert_eq!(r.name, defs.made_name(r.output.0, Some(material)));
        families.insert(r.output.0);
    }
    assert_eq!(families.len(), 7);
    assert_eq!(families.len(), defs.crafting.products.len());
}

/// Pile up `count` of `kind` made of `from` by someone at level 5.
fn put_made(engine: &mut GameEngine, (x, y): (u16, u16), kind: u16, from: &[(u16, u16)]) {
    let from: Vec<Feedstock> = (from.iter())
        .map(|&(item, count)| Feedstock {
            item,
            variant: None,
            count,
        })
        .collect();
    let variant = crafting::make(&mut engine.ecs, kind, &from, 5);
    stock::pile_up_made(&mut engine.ecs, Position::primary(x, y), (kind, variant), 1);
}

#[test]
fn a_gun_is_made_of_the_components_chosen() {
    const PISTOL_RECIPE: u16 = 80;
    const PISTOL: u16 = 85;
    let mut engine = room(2);
    worker(&mut engine, (6, 5), 5);
    // The steel one is nearer.
    put_made(&mut engine, (5, 6), CHASSIS, &[(STEEL, 4)]);
    put_made(&mut engine, (9, 9), CHASSIS, &[(TITANIUM, 4)]);
    let input = |e: &GameEngine| {
        let view = e.fabricator_view(at()).unwrap();
        let pistol = view.recipes.iter().find(|r| r.id == PISTOL_RECIPE);
        let chassis = pistol.unwrap().inputs[0].clone();
        assert!(chassis.choice);
        (chassis.name, chassis.have)
    };
    assert_eq!(input(&engine), ("Chassis".to_string(), 2));
    let mut names = Vec::new();
    for _ in 0..4 {
        engine.choose_component(at(), PISTOL_RECIPE, CHASSIS);
        names.push(input(&engine));
    }
    let named = |n: &str, have| (n.to_string(), have);
    let all = [
        named("Steel Chassis", 1),
        named("Titanium Chassis", 1),
        named("Alloy Chassis", 0),
        named("Chassis", 2),
    ];
    assert_eq!(names, all);

    // Of any, the best goes in, though it is further; it comes back out
    // once steel is asked for.
    engine.queue_fabrication(at(), PISTOL_RECIPE, 1);
    let loaded = |e: &GameEngine| {
        let its = level_of(e.grids(), at()).unwrap().fabricators.get(&AT);
        its.map_or(0, |f| f.loaded.len())
    };
    until(&mut engine, 600, |e| loaded(e) == 1);
    let left = stacks(&engine, CHASSIS);
    assert_eq!(crafting::name_of(&engine.ecs, left[0]), "Steel Chassis");
    engine.choose_component(at(), PISTOL_RECIPE, CHASSIS);
    engine.tick();
    assert_eq!((loaded(&engine), stacks(&engine, CHASSIS).len()), (0, 2));
    engine.choose_component(at(), PISTOL_RECIPE, CHASSIS);
    let state = engine.sim_state();
    let mut engine = GameEngine::from_sim_state(&state).unwrap();
    assert_eq!(engine.sim_state(), state);
    let arm = [(STEEL, 2), (5, 1)];
    put_made(&mut engine, (4, 6), 142, &arm);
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
    let from = [Feedstock {
        item: STEEL,
        variant: None,
        count: 4,
    }];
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
        let from = [Feedstock {
            item: STEEL,
            variant: None,
            count: 4,
        }];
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
