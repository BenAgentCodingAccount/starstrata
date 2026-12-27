//! How good things come about, in words: every formula of `crafting.ron`
//! written out with its exact numbers, and how good a thing is, at a glance
//! or to the last decimal. The windows that show either take it from here.

use crate::game::crafting::VariantRecord;
use crate::game::defs::{
    CraftStat, Defs, EffectDef, FormulaInput, FormulaTerm, Host, Stat, StatFormula, MAX_SKILL,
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

/// What `formula` comes to, what counts most first: "45% Hardness + 30%
/// (100% − Density) + 25% Craft skill".
pub fn formula_text(formula: &StatFormula) -> String {
    let mut terms = formula.from.clone();
    terms.sort_by_key(|t| std::cmp::Reverse(t.weight));
    let words = terms.iter().map(|t: &FormulaTerm| {
        let weight = hundredths(t.weight);
        match t.less {
            true => format!("{weight} (100% − {})", t.of.name()),
            false => format!("{weight} {}", t.of.name()),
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

/// What `formulas` count that is worked out itself, and how.
pub fn terms_text<'a>(
    defs: &Defs,
    formulas: impl IntoIterator<Item = &'a StatFormula>,
) -> Vec<(&'static str, String)> {
    let mut counted: Vec<FormulaInput> = formulas
        .into_iter()
        .flat_map(|f| f.from.iter().map(|t| t.of))
        .collect();
    counted.sort_unstable();
    counted.dedup();
    let how = |of: FormulaInput| {
        let how = match of {
            FormulaInput::ThermalMass => "Density × Specific heat".to_string(),
            FormulaInput::CraftSkill => {
                let floor = defs.crafting.skill_floor;
                let (always, more) = (percent(floor), percent(1000 - floor));
                format!("Level / {MAX_SKILL} × ({always} + {more} × Malleability)")
            }
            _ => return None,
        };
        Some((of.name(), how))
    };
    counted.into_iter().filter_map(how).collect()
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
    if let Some(props) = made.props {
        for (n, words) in [
            (props.density, ("dense", "airy")),
            (props.hardness, ("hard", "soft")),
            (props.conductivity, ("conductive", "insulating")),
            (props.melting_point, ("heat-proof", "easily melted")),
        ] {
            say(u16::from(n) * 10, words);
        }
    }
    if made.stats.is_empty() && made.props.is_none() {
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
    use crate::game::defs::MaterialProps;

    #[test]
    fn formulas_are_written_out_whole() {
        let defs = Defs::builtin();
        let chassis = defs.crafting.stats_of(146);
        let of = |stat| {
            let f = chassis.iter().find(|f| f.stat == stat).unwrap();
            formula_text(f)
        };
        assert_eq!(
            of(CraftStat::Lightness),
            "80% (100% − Density) + 20% Craft skill"
        );
        assert_eq!(
            of(CraftStat::Integrity),
            "45% Hardness + 25% Craft skill + 20% Density + 10% Melting point"
        );
        let terms = terms_text(defs, chassis);
        let skill = "Level / 10 × (40% + 60% × Malleability)".to_string();
        let mass = "Density × Specific heat".to_string();
        assert_eq!(terms, [("Thermal mass", mass), ("Craft skill", skill)]);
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
        let ore = MaterialProps {
            density: 90,
            hardness: 50,
            conductivity: 50,
            specific_heat: 50,
            melting_point: 50,
            malleability: 50,
            energy_density: 0,
        };
        let ore = VariantRecord::mineral(97, ore);
        assert_eq!(told(&ore, Seen::Closely).as_deref(), Some("dense"));
        assert_eq!(
            told(&VariantRecord::made(89, None, vec![]), Seen::Glance),
            None
        );
    }
}
