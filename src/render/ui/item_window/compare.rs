//! An item's numbers beside those of what someone has in its place.

use super::facts::{decimal, Better, Block, Fact};
use crate::render::ui::widgets::{Ink, Rich};

/// How far `number` is from `other`, in words: "+5%", good or bad.
fn difference(fact: &Fact, other: i64) -> Option<(Ink, String)> {
    let number = fact.number?;
    let by = number.hundredths - other;
    let better = (by > 0) == (number.better == Better::More);
    let sign = if by > 0 { "+" } else { "" };
    let unit = number.unit.split(' ').next().unwrap_or("");
    let ink = if better { Ink::Good } else { Ink::Bad };
    (by != 0).then(|| (ink, format!("  {sign}{}{unit}", decimal(by))))
}

fn mark(fact: &mut Fact, other: i64) {
    if let Some((ink, by)) = difference(fact, other) {
        fact.value = std::mem::take(&mut fact.value).ink(ink, &by);
    }
}

/// `blocks` with how each number differs from the same one in `other`,
/// what is worn or held now. Armour and protection only one of the two has
/// count too.
pub fn compare(mut blocks: Vec<Block>, other: Vec<Block>) -> Vec<Block> {
    for theirs in other.iter().filter(|b| b.or_none) {
        if !blocks.iter().any(|b| b.title == theirs.title) {
            let mut none = Block::new(theirs.title);
            none.or_none = true;
            blocks.insert(0, none);
        }
    }
    for block in &mut blocks {
        let theirs = other.iter().find(|b| b.title == block.title);
        let facts = theirs.map_or(&[][..], |b| &b.facts);
        for fact in &mut block.facts {
            let same = facts.iter().find(|f| f.label == fact.label);
            match same.and_then(|f| f.number) {
                Some(number) => mark(fact, number.hundredths),
                None if block.or_none => mark(fact, 0),
                None => {}
            }
        }
        if !block.or_none {
            continue;
        }
        for lost in facts.iter().filter(|f| f.label != "Covers") {
            if block.facts.iter().any(|f| f.label == lost.label) {
                continue;
            }
            let mut fact = Fact {
                value: Rich::from("none"),
                ..lost.clone()
            };
            match &mut fact.number {
                Some(number) => {
                    let had = std::mem::take(&mut number.hundredths);
                    mark(&mut fact, had);
                }
                None => fact.value = Rich::inked("none", Ink::Bad),
            }
            block.facts.push(fact);
        }
    }
    blocks
}
