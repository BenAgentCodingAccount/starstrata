//! What a material is like, and how good what is made of them came out and
//! why (`crafting.ron`).

use super::facts::Block;
use crate::game::crafting::formula::thermal_mass;
use crate::game::crafting::grade;
use crate::game::defs::{Defs, FormulaInput, ItemDef, StatOverrides};
use crate::game::view::crafting::formula_text;
use crate::game::view::crafting::{effects_text, percent, terms_text, used_in};
use crate::game::view::ItemView;
use crate::render::ui::widgets::{Ink, Rich};

/// Each stat it has, with what counts towards it: with how good `view`, the
/// one asked about, is.
pub fn product(defs: &Defs, def: &ItemDef, view: Option<&ItemView>) -> Option<Block> {
    let stats = defs.crafting.stats_of(def.id);
    let made = view.and_then(|v| v.made.as_ref());
    let title = match made {
        Some(_) => "How well it is made",
        None => "What makes a good one",
    };
    let mut out = Block::new(title);
    for formula in stats {
        let good = made.and_then(|m| m.stat(formula.stat)).map(u32::from);
        out.words(equation(formula.stat.name(), good, &formula_text(formula)));
    }
    for (name, how) in terms_text(defs, stats) {
        out.words(format!("{name} = {how}"));
    }
    out.some()
}

/// "Integrity 66.1% = 45% Hardness + ...", without the number for any.
fn equation(name: &str, much: Option<u32>, how: &str) -> Rich {
    let name = match much {
        Some(much) => format!("{name} {}", percent(much)),
        None => name.to_string(),
    };
    Rich::inked(name, Ink::Good).plain(&format!(" = {how}"))
}

/// What its parts and how good it is itself make of a gun or gear: each
/// formula, with what it came to for `view`, the one asked about.
pub fn effects(defs: &Defs, def: &ItemDef, view: Option<&ItemView>) -> Option<Block> {
    let gear = defs.crafting.gear(def.id)?;
    let made = view.and_then(|v| v.made.as_ref());
    let mut out = Block::new("What that does");
    for (stat, how) in effects_text(defs, &gear.effects, Some(def.id)) {
        let by = made.map(|made| StatOverrides::mult(Some(&made.sets), stat));
        out.words(equation(stat.name(), by, &how));
    }
    out.some()
}

/// What a component does for each thing it goes into.
pub fn goes_into(defs: &Defs, def: &ItemDef) -> Option<Block> {
    let mut out = Block::new("What it does in");
    for (thing, stat, how) in used_in(defs, def.id) {
        let name = Rich::inked(thing, Ink::Item);
        out.words(name.plain(&format!(": {} {how}", stat.name())));
    }
    out.some()
}

/// What it is like as a material, each number out of 100.
pub fn material(defs: &Defs, def: &ItemDef, view: Option<&ItemView>) -> Option<Block> {
    let material = defs.crafting.material(def.id)?;
    let props = material.props;
    let mut out = Block::new("As a material, out of 100");
    if let Some(view) = view.filter(|_| material.graded) {
        let grade = view.made.as_ref().and_then(|m| m.grade);
        let grade = grade.unwrap_or(grade::NORMAL);
        out.fact(
            "Grade, out of 10",
            format!("{grade}, {}", grade::word(grade)),
        );
    }
    for (name, n) in props.named() {
        out.fact(name, n.to_string());
    }
    let whole = |n: u8| u32::from(n) * 10;
    let heat = thermal_mass(whole(props.density), whole(props.specific_heat));
    out.fact(
        FormulaInput::ThermalMass.name(),
        ((heat + 5) / 10).to_string(),
    );
    out.some()
}
