//! What there is to know of an item kind, in blocks: one for each thing
//! its kind can be (a gun, food, armour), there only when it is one.

use super::{body, combat, craft, uses};
use crate::game::crafting::gear::as_made;
use crate::game::defs::{Defs, Stat, StatOverrides};
use crate::game::view::ItemView;
use crate::render::ui::widgets::Rich;

/// Which way a number is the better one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Better {
    More,
    Less,
}

/// A number that can be set beside another item's, in hundredths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Number {
    pub hundredths: i64,
    pub unit: &'static str,
    pub better: Better,
}

/// One line: what it is and how much, or a few words over the whole width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    /// Empty for words.
    pub label: String,
    pub value: Rich,
    pub number: Option<Number>,
}

/// The lines about one thing an item is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub title: &'static str,
    pub facts: Vec<Fact>,
    /// An item without this block has none of it, rather than something
    /// that can't be compared: armour, protection.
    pub or_none: bool,
}

impl Block {
    pub fn new(title: &'static str) -> Self {
        Self {
            title,
            facts: Vec::new(),
            or_none: false,
        }
    }

    /// A line.
    pub fn fact(&mut self, label: impl Into<String>, value: impl Into<Rich>) {
        self.facts.push(Fact {
            label: label.into(),
            value: value.into(),
            number: None,
        });
    }

    /// Words over the whole width.
    pub fn words(&mut self, words: impl Into<Rich>) {
        self.fact("", words);
    }

    /// A line with a number of `hundredths` to compare.
    pub fn number(
        &mut self,
        label: impl Into<String>,
        hundredths: impl Into<i64>,
        unit: &'static str,
        better: Better,
    ) {
        let hundredths = hundredths.into();
        self.facts.push(Fact {
            label: label.into(),
            value: format!("{}{unit}", decimal(hundredths)).into(),
            number: Some(Number {
                hundredths,
                unit,
                better,
            }),
        });
    }

    /// `None` with nothing in it.
    pub fn some(self) -> Option<Self> {
        (!self.facts.is_empty()).then_some(self)
    }
}

/// Hundredths with no more decimals than they need: "1.5", "20", "0.25".
pub fn decimal(hundredths: i64) -> String {
    let n = hundredths.unsigned_abs();
    let sign = if hundredths < 0 { "-" } else { "" };
    match (n / 100, n % 100) {
        (whole, 0) => format!("{sign}{whole}"),
        (whole, part) if part % 10 == 0 => format!("{sign}{whole}.{}", part / 10),
        (whole, part) => format!("{sign}{whole}.{part:02}"),
    }
}

/// A time of `ticks`, in words.
pub fn time(ticks: u64) -> String {
    let seconds = ticks / 10;
    match (seconds / 60, seconds % 60) {
        (0, 0..10) => format!("{} s", decimal(ticks as i64 * 10)),
        (0, s) => format!("{s} s"),
        (m, 0) => format!("{m} min"),
        (m, s) => format!("{m} min {s} s"),
    }
}

/// Grams or millilitres in thousands: "0.7 kg", "3 kg", "0.04 kg".
pub fn thousands(n: u64, unit: &str) -> String {
    match n {
        1..10 => format!("under 0.01 {unit}"),
        _ => format!("{} {unit}", decimal((n / 10) as i64)),
    }
}

/// "a, b and c".
pub fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// The first `most` of `names`, and how many more there are.
pub fn first_of(mut names: Vec<String>, most: usize) -> String {
    if names.len() > most + 1 {
        let more = names.len() - most;
        names.truncate(most);
        names.push(format!("{more} more"));
    }
    listed(&names)
}

/// Every block of item kind `kind`, with how full `view`, the one asked
/// about, is.
pub fn blocks(defs: &Defs, kind: u16, view: Option<&ItemView>) -> Vec<Block> {
    let Some(def) = defs.item(kind) else {
        return Vec::new();
    };
    // One of its own goes by its own numbers.
    let sets = view.and_then(|v| Some(&v.made.as_ref()?.sets));
    let made = sets.map(|sets| as_made(def, sets));
    let def = made.as_ref().unwrap_or(def);
    let spread = StatOverrides::mult(sets, Stat::SpreadMult);
    let row = view.map(|v| &v.row);
    let all = [
        combat::gun(defs, def, row),
        combat::handling(defs, def, spread),
        combat::ammunition(defs, def, row),
        combat::armour(def),
        body::protection(def),
        body::food(defs, def),
        body::medicine(defs, def, row),
        body::wound_care(defs, def),
        body::blood(def, row),
        body::surgery(defs, def),
        body::tank(defs, def, view),
        combat::sharp(def),
        craft::product(defs, def, view),
        craft::effects(defs, def, view),
        craft::goes_into(defs, def),
        craft::material(defs, def, view),
        uses::storage(defs, def, view),
        uses::used_for(defs, def),
        uses::made(defs, def),
        combat::fire(defs, def),
    ];
    all.into_iter().flatten().collect()
}
