//! What a material is like, and how good what is made of them came out and
//! why (`crafting.ron`).

use super::facts::Block;
use crate::game::crafting::describe_formula;
use crate::game::crafting::formula::{thermal_mass, FULL};
use crate::game::defs::{Defs, FormulaInput, ItemDef};
use crate::game::view::ItemView;
use crate::render::ui::widgets::{Ink, Rich};

/// Each stat it has, with what counts towards it: with how good `view`, the
/// one asked about, is.
pub fn product(defs: &Defs, def: &ItemDef, view: Option<&ItemView>) -> Option<Block> {
    let product = defs.crafting.product(def.id)?;
    let made = view.and_then(|v| v.made.as_ref());
    let title = match made {
        Some(_) => "How well it is made",
        None => "What makes a good one",
    };
    let mut out = Block::new(title);
    for formula in &product.stats {
        let name = formula.stat.name();
        let from = describe_formula(formula);
        match made.and_then(|m| m.stat(formula.stat)) {
            Some(n) => {
                let of = Rich::from("").ink(Ink::Good, &n.to_string());
                out.fact(name, of.plain(&format!(" of {FULL}")));
                out.words(from);
            }
            None => out.words(
                Rich::from("")
                    .ink(Ink::Good, name)
                    .plain(&format!(": {from}")),
            ),
        }
    }
    out.some()
}

/// What it is like as a material, each number out of 100.
pub fn material(defs: &Defs, def: &ItemDef, view: Option<&ItemView>) -> Option<Block> {
    let own = view.and_then(|v| v.made.as_ref()?.props);
    let props = own.or_else(|| Some(defs.crafting.material(def.id)?.props))?;
    let mut out = Block::new("As a material, out of 100");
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
