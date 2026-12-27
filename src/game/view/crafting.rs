//! How good things come about, in words: every formula of `crafting.ron`
//! written out with its exact numbers, and how good a thing is, at a glance
//! or to the last decimal. The windows that show either take it from here.

use crate::game::crafting::formula::slot_of;
use crate::game::crafting::{grade, VariantRecord};
use crate::game::defs::{
    CraftStat, Defs, EffectDef, FormulaInput, FormulaTerm, Host, Prop, Stat, StatFormula, MAX_SKILL,
};

/// Thousandths as a percentage, to the last decimal: "66.1%", "45%".
pub fn percent(thousandths: u32) -> String {
    hundredths(thousandths * 10)
}

/// The same of hundredths of a percent, as a formula's weights are.
fn hundredths(n: u32) -> String {
    let exact = format!("{}.{:02}", n / 100, n % 100);
    let short = exact.trim_end_matches('0').trim_end_matches('.');
    format!("{short}%")
}

/// What `formula` of item kind `item` comes to at best, what counts most
/// first: "60% Hardness + 27% Density + 13% (100% − Conductivity)", each with
/// the slot it is of where there are several.
pub fn formula_text(defs: &Defs, item: u16, formula: &StatFormula) -> String {
    let slots = defs.fabricator.makes(item).map_or(&[][..], |r| &r.slots);
    let mut terms: Vec<&FormulaTerm> = formula.from.iter().collect();
    terms.sort_by_key(|t| std::cmp::Reverse(t.weight));
    let words = terms.iter().map(|t| {
        let weight = hundredths(t.weight);
        let slot = slot_of(defs, slots, t).filter(|_| slots.len() > 1);
        let name = match slot {
            Some(i) => format!("{}: {}", defs.slot_name(&slots[i]), t.of.name()),
            None => t.of.name().to_string(),
        };
        match t.less {
            true => format!("{weight} (100% − {name})"),
            false => format!("{weight} {name}"),
        }
    });
    words.collect::<Vec<_>>().join(" + ")
}

/// What an effect that goes by `of` multiplies by: "75% + 55% × Integrity".
fn effect_text(effect: &EffectDef, of: &str) -> String {
    let (low, high) = (effect.low, effect.high);
    let (sign, by) = match high >= low {
        true => ("+", high - low),
        false => ("−", low - high),
    };
    format!("{} {sign} {} × {of}", percent(low), percent(by))
}

/// What `effects` make of each stat, in the stats' order: the whole formula,
/// all that has a part in it multiplied. Those of `own`, the thing itself,
/// are just called by their name; a part's by the part's too.
pub fn effects_text(defs: &Defs, effects: &[EffectDef], own: Option<u16>) -> Vec<(Stat, String)> {
    let mut all: std::collections::BTreeMap<Stat, Vec<String>> = Default::default();
    for effect in effects {
        let of = match Some(effect.part) == own {
            true => effect.from.name().to_string(),
            false => format!("{} {}", defs.item_name(effect.part), effect.from.name()),
        };
        let each = all.entry(effect.stat).or_default();
        each.push(effect_text(effect, &of));
    }
    let whole = |(stat, each): (Stat, Vec<String>)| match &each[..] {
        [one] => (stat, one.clone()),
        _ => (stat, format!("({})", each.join(") × ("))),
    };
    all.into_iter().map(whole).collect()
}

/// What else there is to say of how `formulas` come out: what they count
/// that is worked out itself, and what the maker's skill does.
pub fn terms_text(defs: &Defs, formulas: &[StatFormula]) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    let mut counted = formulas.iter().flat_map(|f| f.from.iter().map(|t| t.of));
    if counted.any(|of| of == FormulaInput::Has(Prop::ThermalMass)) {
        let how = "Density × Specific heat".to_string();
        out.push((Prop::ThermalMass.name(), how));
    }
    if !formulas.is_empty() {
        let least = percent(defs.crafting.reach(0));
        let how = format!("gets {least} of all that at level 0, 100% at {MAX_SKILL}");
        out.push(("The maker's skill", how));
    }
    out
}

/// What a machine that parts go into is called.
pub fn host_name(defs: &Defs, host: Host) -> &str {
    match host {
        Host::Tile(kind) => &defs.tile(kind).name,
        Host::Object(kind) => defs.decoration(kind).map_or("", |d| &d.name),
    }
}

/// What component `part` does for each thing it goes into: the thing, a stat
/// of it and how that comes about.
pub fn used_in(defs: &Defs, part: u16) -> Vec<(String, Stat, String)> {
    let gear = (defs.crafting.gear.iter())
        .filter(|g| g.item != part)
        .map(|g| (defs.item_name(g.item), &g.effects));
    let machines = (defs.crafting.machines.iter()).map(|m| (host_name(defs, m.host), &m.effects));
    let mut out = Vec::new();
    for (name, effects) in gear.chain(machines) {
        for effect in effects.iter().filter(|e| e.part == part) {
            let how = effect_text(effect, effect.from.name());
            out.push((name.to_string(), effect.stat, how));
        }
    }
    out
}

/// How closely someone looks at a thing. The place to hang what they can
/// tell on: their skill, or a scanner in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// In passing: a word or two.
    Glance,
    /// Up close: the numbers as well.
    Closely,
}

/// What `made` is like, `seen` that way: "light, sturdy", with "Integrity
/// 66.1%, ..." up close. `None` when there is nothing to tell it by.
pub fn told(made: &VariantRecord, seen: Seen) -> Option<String> {
    let words = glance(made)?;
    if seen == Seen::Glance || made.stats.is_empty() {
        return Some(words);
    }
    let each = made.stats.iter();
    let each = each.map(|&(stat, n)| format!("{} {}", stat.name(), percent(n.into())));
    Some(format!("{words}: {}", each.collect::<Vec<_>>().join(", ")))
}

/// From here up something is worth a word, and as far below the middle.
const TELLING: u16 = 650;
/// How many words at most.
const WORDS: usize = 2;

/// The words for what stands out about `made`, most of all first.
fn glance(made: &VariantRecord) -> Option<String> {
    let mut all: Vec<(u16, &'static str)> = Vec::new();
    let mut say = |n: u16, (high, low): (&'static str, &'static str)| {
        let far = n.abs_diff(500);
        if far >= TELLING - 500 {
            all.push((far, if n > 500 { high } else { low }));
        }
    };
    for &(stat, n) in &made.stats {
        say(n, words_for(stat));
    }
    if let Some(grade) = made.grade {
        return Some(grade::word(grade).to_string());
    }
    if made.stats.is_empty() {
        return None;
    }
    // The first of those as far out stays first.
    all.sort_by_key(|&(far, _)| std::cmp::Reverse(far));
    let words: Vec<&str> = all.iter().take(WORDS).map(|w| w.1).collect();
    Some(match words.is_empty() {
        true => "ordinary".to_string(),
        false => words.join(", "),
    })
}

/// What something with much, and with little, of `stat` is.
fn words_for(stat: CraftStat) -> (&'static str, &'static str) {
    match stat {
        CraftStat::Integrity => ("sturdy", "flimsy"),
        CraftStat::HeatTolerance => ("heat-proof", "heat-shy"),
        CraftStat::Lightness => ("light", "heavy"),
        CraftStat::Capacity => ("roomy", "cramped"),
        CraftStat::Precision => ("precise", "crude"),
        CraftStat::Speed => ("quick", "slow"),
        CraftStat::Efficiency => ("thrifty", "wasteful"),
        CraftStat::ChargeRate => ("fast-charging", "slow-charging"),
        CraftStat::Sensitivity => ("keen", "dull"),
        CraftStat::Power => ("powerful", "weak"),
        CraftStat::Focus => ("sharp", "blurry"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_are_written_out_whole() {
        let defs = Defs::builtin();
        let chassis = defs.crafting.stats_of(146);
        let of = |stat| {
            let f = chassis.iter().find(|f| f.stat == stat).unwrap();
            formula_text(defs, 146, f)
        };
        assert_eq!(of(CraftStat::Lightness), "100% (100% − Density)");
        assert_eq!(
            of(CraftStat::Integrity),
            "60% Hardness + 27% Density + 13% Melting point"
        );
        // Of two materials it says which.
        let bin = &defs.crafting.stats_of(145)[0];
        assert!(formula_text(defs, 145, bin).contains("Walls: "));
        let names: Vec<&str> = terms_text(defs, chassis).iter().map(|t| t.0).collect();
        assert_eq!(names, ["Thermal mass", "The maker's skill"]);
        assert_eq!(
            (percent(661), percent(1000)),
            ("66.1%".into(), "100%".into())
        );
    }

    #[test]
    fn what_parts_do_is_one_formula_for_each_stat() {
        let defs = Defs::builtin();
        let pistol = defs.crafting.gear(85).unwrap();
        let does = effects_text(defs, &pistol.effects, Some(85));
        let of = |stat| does.iter().find(|d| d.0 == stat).unwrap().1.as_str();
        assert_eq!(of(Stat::Damage), "75% + 55% × Integrity");
        assert_eq!(
            of(Stat::SpreadMult),
            "(125% − 50% × Precision) × (125% − 50% × Micro-Manipulator Precision)"
        );
        // Every component is good for something, and says so.
        for product in &defs.crafting.products {
            assert!(!used_in(defs, product.item).is_empty(), "{}", product.item);
        }
    }

    #[test]
    fn a_glance_tells_what_stands_out_and_a_close_look_the_numbers() {
        use CraftStat as S;
        let of =
            |a, b| VariantRecord::made(146, Some(99), vec![(S::Integrity, a), (S::Lightness, b)]);
        let see = |r: &VariantRecord, seen| told(r, seen).unwrap();
        assert_eq!(see(&of(700, 900), Seen::Glance), "light, sturdy");
        assert_eq!(see(&of(100, 500), Seen::Glance), "flimsy");
        assert_eq!(see(&of(500, 500), Seen::Glance), "ordinary");
        assert_eq!(
            see(&of(700, 905), Seen::Closely),
            "light, sturdy: Integrity 70%, Lightness 90.5%"
        );
        let ore = VariantRecord::of_grade(97, 8);
        assert_eq!(told(&ore, Seen::Closely).as_deref(), Some("good"));
        assert_eq!(
            told(&VariantRecord::made(89, None, vec![]), Seen::Glance),
            None
        );
    }
}
