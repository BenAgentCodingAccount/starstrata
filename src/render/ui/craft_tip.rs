//! What the mouse on a thing shows of how good ones come about: its formulas,
//! what it does in what it goes into, or what it is like as a material
//! (`crafting.ron`).

use super::widgets::{Ink, Rich, Tooltip};
use crate::game::defs::{Defs, EffectDef};
use crate::game::view::crafting::{effects_text, formula_text, terms_text};

/// What something is part of: its name, and what its parts do for it.
pub type Into<'a> = (&'a str, &'a [EffectDef]);

/// All there is to say of how item kind `kind` comes out, and what it does
/// `into` what it is to go in, with a `note` under it. `None` for a kind
/// that is always the same.
pub fn craft_tip(defs: &Defs, kind: u16, into: Option<Into>, note: &str) -> Option<Tooltip> {
    let crafting = &defs.crafting;
    let mut rows: Vec<(Rich, Rich)> = Vec::new();
    let title = Rich::inked(defs.item_name(kind), Ink::Material);
    if let Some(material) = crafting.material(kind) {
        let props = material.props.0.iter();
        rows.extend(props.map(|(p, n)| (p.name().into(), format!("{n}%").into())));
        let note = note.to_string();
        return Some(Tooltip { title, rows, note });
    }
    let stats = crafting.stats_of(kind);
    let good = |name: &str| Rich::inked(name, Ink::Good);
    rows.extend((stats.iter()).map(|formula| {
        (
            good(formula.stat.name()),
            formula_text(defs, kind, formula).into(),
        )
    }));
    if let Some(gear) = crafting.gear(kind) {
        let does = effects_text(defs, &gear.effects, Some(kind));
        rows.extend((does.into_iter()).map(|(stat, how)| (stat.name().into(), how.into())));
    }
    if let Some((name, effects)) = into {
        let its: Vec<EffectDef> = effects.iter().filter(|e| e.part == kind).copied().collect();
        let does = effects_text(defs, &its, Some(kind)).into_iter();
        rows.extend(
            does.map(|(stat, how)| (format!("{name}: {}", stat.name()).into(), how.into())),
        );
    }
    if rows.is_empty() {
        return None;
    }
    let terms = terms_text(defs, stats).into_iter();
    rows.extend(terms.map(|(name, how)| (name.into(), how.into())));
    let note = note.to_string();
    Some(Tooltip { title, rows, note })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_component_and_everything_made_of_them_explains_itself() {
        let defs = Defs::builtin();
        let crafting = &defs.crafting;
        let products = crafting.products.iter().map(|p| p.item);
        let gear = crafting.gear.iter().map(|g| g.item);
        for kind in products.chain(gear) {
            let tip = craft_tip(defs, kind, None, "").expect("explained");
            let own = crafting.stats_of(kind).len();
            assert!(tip.rows.len() > own, "{}", defs.item_name(kind));
        }
        let rifle = crafting.gear(106).unwrap();
        let into = Some(("Rifle", &rifle.effects[..]));
        let tip = craft_tip(defs, 143, into, "").unwrap();
        let range = tip.rows.iter().find(|r| *r.0 == *"Rifle: Range").unwrap();
        assert_eq!(*range.1, *"85% + 45% × Sensitivity");
        assert_eq!(craft_tip(defs, 4, None, "").unwrap().rows.len(), 7, "steel");
        assert_eq!(craft_tip(defs, 1, None, ""), None);
    }
}
