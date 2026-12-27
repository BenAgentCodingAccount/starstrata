//! What an item is good for besides itself: what it holds, what is built
//! and made of it, and where it comes from.

use super::facts::{first_of, thousands, Block};
use crate::game::defs::{Defs, FabRecipeDef, FabTab, ItemDef, RecipeSlot};
use crate::game::view::ItemView;
use crate::render::ui::widgets::{Ink, Rich};

pub fn storage(defs: &Defs, def: &ItemDef, view: Option<&ItemView>) -> Option<Block> {
    let holds = def.storage.as_ref()?;
    let mut out = Block::new("Container");
    out.fact("Holds", thousands(holds.capacity_ml.into(), "L"));
    if let Some(used) = view.and_then(|v| v.row.storage) {
        let pct = used.used_ml * 100 / u64::from(used.capacity_ml).max(1);
        out.fact("Full now", format!("{pct}%"));
    }
    let most = thousands(holds.max_item_ml.into(), "L");
    out.fact("Largest thing it takes", most);
    if !holds.allows.is_empty() {
        let only = holds.allows.iter().map(|t| tag(t)).collect();
        out.fact("Takes only", first_of(only, 4));
    }
    let named = |name: &str, count: u16| match count {
        1 => name.to_string(),
        n => format!("{n} {name}"),
    };
    let inside: Vec<String> = match view {
        Some(view) => {
            let rows = view.inside.iter();
            rows.map(|r| named(&r.name, r.count)).collect()
        }
        None => {
            let starts = def.starts_with.iter();
            starts
                .map(|s| named(defs.item_name(s.item), s.count))
                .collect()
        }
    };
    if !inside.is_empty() {
        out.words(Rich::from("Inside: ").ink(Ink::Item, &first_of(inside, 6)));
    }
    out.some()
}

/// What things with a tag are called.
fn tag(tag: &str) -> String {
    match tag {
        "tool" => "tools",
        "medical" => "medical things",
        "ammo" => "ammunition",
        "weapon" => "weapons",
        "light" => "torches",
        "restraint" => "restraints",
        "card" => "cards",
        "tank" => "gas tanks",
        "cell" => "batteries",
        "surgical" => "surgical tools",
        other => other,
    }
    .to_string()
}

/// Everything built, made, loaded or fuelled with it.
pub fn used_for(defs: &Defs, def: &ItemDef) -> Option<Block> {
    let mut out = Block::new("Used for");
    let costs = |cost: &[(u16, u16)]| cost.iter().any(|(item, _)| *item == def.id);
    let mut built: Vec<String> = Vec::new();
    let mut add = |name: &str, cost: &[(u16, u16)]| {
        if costs(cost) && !built.iter().any(|n| n == name) {
            built.push(name.to_string());
        }
    };
    defs.structures.iter().for_each(|d| add(&d.name, &d.cost));
    defs.materials.iter().for_each(|d| add(&d.name, &d.cost));
    defs.fixtures.iter().for_each(|d| add(&d.name, &d.cost));
    defs.subfloor.iter().for_each(|d| add(&d.name, &d.cost));
    let objects = defs.decorations.iter().filter(|d| d.buildable);
    objects.for_each(|d| add(&d.name, &d.cost));
    let made = |cooked: bool| {
        let recipes = defs.fabricator.recipes.iter();
        let recipes = recipes.filter(|r| {
            let fits = r
                .slots
                .iter()
                .any(|s| defs.slot_refuses(s, def.id).is_none());
            fits && at_stove(r) == cooked
        });
        recipes.map(|r| r.name.clone()).collect::<Vec<_>>()
    };
    let refined = defs.refining.recipes.iter().filter(|r| r.input.0 == def.id);
    let refined = refined.map(|r| defs.item_name(r.output.0).to_string());
    let fuelled = defs.decorations.iter();
    let fuelled = fuelled.filter(|d| d.fuel.as_ref().is_some_and(|f| f.item == def.id));
    let fuelled = fuelled.map(|d| d.name.clone());
    let lists = [
        ("Fuels: ", fuelled.collect()),
        ("Refined into: ", refined.collect()),
        ("Builds: ", built),
        ("Makes: ", made(false)),
        ("Cooked into: ", made(true)),
    ];
    for (what, names) in lists.into_iter().filter(|(_, n)| !n.is_empty()) {
        out.words(Rich::from(what).ink(Ink::Material, &first_of(names, 7)));
    }
    out.some()
}

fn at_stove(recipe: &FabRecipeDef) -> bool {
    matches!(recipe.tab, FabTab::Basics | FabTab::Meals)
}

/// How to come by more of it.
pub fn made(defs: &Defs, def: &ItemDef) -> Option<Block> {
    let mut out = Block::new("Where it comes from");
    let amount = |&(item, n): &(u16, u16)| format!("{n} {}", defs.item_name(item));
    for r in (defs.fabricator.recipes.iter()).filter(|r| r.output.0 == def.id) {
        let slot = |s: &RecipeSlot| match s.exact() {
            Some(item) => amount(&(item, s.count)),
            None => format!("{} of {}", s.count, defs.slot_asks(s)),
        };
        let from = first_of(r.slots.iter().map(slot).collect(), 6);
        let (at, n) = (if at_stove(r) { "stove" } else { "fabricator" }, r.output.1);
        out.words(Rich::from(format!("{n} at a {at} from ")).ink(Ink::Material, &from));
    }
    for r in (defs.refining.recipes.iter()).filter(|r| r.output.0 == def.id) {
        out.words(Rich::from("A refinery, from ").ink(Ink::Ore, &amount(&r.input)));
    }
    for crop in (defs.crops.crops.iter()).filter(|c| c.item == def.id) {
        out.words(format!("Grown in a tray, {} a plant", crop.gives));
    }
    if def.has_tag("ore") {
        out.words("Mined from asteroids");
    }
    out.some()
}
