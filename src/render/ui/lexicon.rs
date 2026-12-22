//! Finds the words that matter in a line the simulation wrote: people,
//! damage, body parts, items, skills, and how things went. The simulation
//! knows nothing of colours, so its lines are plain text; the names in them
//! come from the defs and [`crate::game::names`], and [`Lexicon`] knows
//! those.

use std::collections::HashMap;

use super::widgets::{Ink, Rich};
use super::{MenuLook, UiElement};
use crate::game::defs::Defs;
use crate::game::names::is_name;
use crate::game::sector::SiteKind;
use crate::game::skills::Skill;

/// Words for how things are and went, longest first where one starts
/// another.
const STATES: [(Ink, &[&str]); 3] = [
    (
        Ink::Good,
        &[
            "no longer in critical condition",
            "stopped bleeding",
            "stopped burning",
            "got back up",
            "succeeded",
        ],
    ),
    (
        Ink::Warn,
        &[
            "bleeding",
            "knocked down",
            "caught fire",
            "made a mistake",
            "slipped",
            "gashed",
            "blistered",
            "torn open",
            "badly burnt",
            "badly burned",
            "badly bruised",
            "Looks pale",
            "No power",
            "Too little oxygen",
            "too much carbon dioxide",
            "Stale air",
            "work is lost",
        ],
    ),
    (
        Ink::Bad,
        &[
            "critical condition",
            "collapsed unconscious",
            "unconscious",
            "died of",
            "dead",
            "destroyed",
            "exploded",
            "gave way",
            "developed a fault",
            "leaking heat",
            "mangled",
            "charred",
            "ruined",
            "not breathing",
        ],
    ),
];

/// The kinds of damage a number of them can be.
const HURTS: [&str; 5] = [
    "brute damage",
    "burn damage",
    "toxin damage",
    "suffocation damage",
    "stun damage",
];

/// Every phrase known, by its first word: longest first, and what it is
/// (nothing for a thing whose name only holds a known word, "Steel Wall").
#[derive(Debug, Default)]
pub struct Lexicon {
    phrases: HashMap<String, Vec<(String, Option<Ink>)>>,
}

impl Lexicon {
    /// The words of the kinds of things in `defs`.
    pub fn new(defs: &Defs) -> Self {
        let mut out = Self::default();
        for (ink, phrases) in STATES {
            for phrase in phrases {
                out.add(phrase, Some(ink));
            }
        }
        for skill in Skill::ALL {
            out.add(&format!("{skill:?}"), Some(Ink::Skill(skill)));
        }
        for item in &defs.items {
            out.add(&item.name, Some(Ink::of_item(defs, item.id)));
        }
        for part in &defs.medical.parts {
            out.add(&part.name, Some(Ink::BodyPart));
        }
        for organ in &defs.medical.organs {
            out.add(&organ.name, Some(Ink::BodyPart));
        }
        out.add_sites(defs);
        let things = defs.structures.iter().map(|d| &d.name);
        let things = things
            .chain(defs.tiles.iter().map(|d| &d.name))
            .chain(defs.materials.iter().map(|d| &d.name))
            .chain(defs.decorations.iter().map(|d| &d.name))
            .chain(defs.fixtures.iter().map(|d| &d.name))
            .chain(defs.subfloor.iter().map(|d| &d.name));
        for thing in things {
            out.add(thing, None);
        }
        for phrases in out.phrases.values_mut() {
            phrases.sort_by_key(|(phrase, _)| std::cmp::Reverse(phrase.len()));
        }
        out
    }

    /// The kinds of sites of the system map and what each can be called.
    fn add_sites(&mut self, defs: &Defs) {
        self.add("unknown contact", Some(Ink::Site));
        let field = Ink::of_site(SiteKind::AsteroidField);
        self.add(&defs.sectors.first_field.name, Some(field));
        for kind in &defs.sectors.kinds {
            let ink = Some(Ink::of_site(kind.kind));
            self.add(kind.kind.words(), ink);
            for name in &kind.names {
                self.add(name, ink);
            }
        }
    }

    /// Know `phrase`, unless it is known already.
    fn add(&mut self, phrase: &str, ink: Option<Ink>) {
        let first = &phrase[..word_len(phrase)];
        if first.is_empty() {
            return;
        }
        let known = self.phrases.entry(first.to_string()).or_default();
        if known.iter().all(|(p, _)| p != phrase) {
            known.push((phrase.to_string(), ink));
        }
    }

    /// `text` with what its words are.
    pub fn tag(&self, text: &str) -> Rich {
        let mut out = Rich::from(text);
        let mut at = 0;
        while at < text.len() {
            let rest = &text[at..];
            let found = person(rest)
                .or_else(|| harm(rest))
                .or_else(|| levels(rest))
                .or_else(|| self.known(rest));
            let long = match found {
                Some((long, ink)) => {
                    if let Some(ink) = ink {
                        out.mark(at..at + long, ink);
                    }
                    long
                }
                None => word_len(rest),
            };
            at += long;
            let gap = text[at..].find(char::is_alphanumeric);
            at = gap.map_or(text.len(), |g| at + g);
        }
        out
    }

    /// Mark the words of what is there to be read in `elements`: blocks of
    /// text, and menus' rows that are not buttons. A line that has marks
    /// already keeps them.
    pub fn tag_all(&self, elements: &mut [UiElement]) {
        for element in elements {
            let lines = match element {
                UiElement::TextBlock { lines, .. } => lines,
                UiElement::Menu {
                    rows,
                    look: MenuLook::List | MenuLook::Text,
                    ..
                } => rows,
                _ => continue,
            };
            for line in lines.iter_mut().filter(|l| l.words().is_empty()) {
                *line = self.tag(line);
            }
        }
    }

    /// The longest phrase known that `text` starts with.
    fn known(&self, text: &str) -> Option<(usize, Option<Ink>)> {
        let phrases = self.phrases.get(&text[..word_len(text)])?;
        let found = phrases.iter().find(|(p, _)| starts(text, p));
        found.map(|(phrase, ink)| (phrase.len(), *ink))
    }
}

/// How long the word is that `text` starts with.
fn word_len(text: &str) -> usize {
    let end = text.find(|c: char| !c.is_alphanumeric());
    end.unwrap_or(text.len())
}

/// Whether `text` starts with `phrase`, and its last word ends there.
fn starts(text: &str, phrase: &str) -> bool {
    let inside = |c: char| c.is_alphanumeric();
    text.strip_prefix(phrase)
        .is_some_and(|rest| !(phrase.ends_with(inside) && rest.starts_with(inside)))
}

/// "Mara Voss (Engineer)" or "Mara Voss" at the start of `text`.
fn person(text: &str) -> Option<(usize, Option<Ink>)> {
    let first = word_len(text);
    let after = text[first..].strip_prefix(' ')?;
    let last = word_len(after);
    if !is_name(&text[..first], &after[..last]) {
        return None;
    }
    let name = first + 1 + last;
    if starts(&text[name..], " (Raider)") {
        return Some((name + " (Raider)".len(), Some(Ink::Foe)));
    }
    Some((name, Some(Ink::Person)))
}

/// How long the number is that `text` starts with: "12", "8.5".
fn number(text: &str) -> usize {
    let end = text.find(|c: char| !c.is_ascii_digit() && c != '.');
    end.unwrap_or(text.len())
}

/// "12 burn damage" at the start of `text`.
fn harm(text: &str) -> Option<(usize, Option<Ink>)> {
    let n = number(text);
    let kind = text[n..].strip_prefix(' ').filter(|_| n > 0)?;
    let kind = HURTS.iter().find(|k| starts(kind, k))?;
    Some((n + 1 + kind.len(), Some(Ink::Damage)))
}

/// "level 2 → 3" at the start of `text`.
fn levels(text: &str) -> Option<(usize, Option<Ink>)> {
    let from = text.strip_prefix("level ")?;
    let to = from[number(from)..].strip_prefix(" → ")?;
    let end = number(to);
    (end > 0).then(|| (text.len() - to.len() + end, Some(Ink::Good)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::names::name_of;

    fn words(text: &str) -> Vec<(Ink, String)> {
        let tagged = Lexicon::new(Defs::builtin()).tag(text);
        assert_eq!(tagged, text);
        let own = |(ink, word): (Ink, &str)| (ink, word.to_string());
        tagged.words().into_iter().map(own).collect()
    }

    fn expect(text: &str, want: &[(Ink, &str)]) {
        let want: Vec<_> = want.iter().map(|(i, w)| (*i, w.to_string())).collect();
        assert_eq!(words(text), want, "{text}");
    }

    #[test]
    fn a_hit_names_who_what_where_and_how_much() {
        let (raider, crew) = (name_of(900), name_of(3));
        let text = format!(
            "{raider} (Raider) hit {crew} (Engineer) in the left arm with a Pistol: \
             12.5 brute damage, now mangled (Armour Vest stopped 8)"
        );
        expect(
            &text,
            &[
                (Ink::Foe, &format!("{raider} (Raider)")),
                (Ink::Person, &crew),
                (Ink::BodyPart, "left arm"),
                (Ink::Weapon, "Pistol"),
                (Ink::Damage, "12.5 brute damage"),
                (Ink::Bad, "mangled"),
                (Ink::Item, "Armour Vest"),
            ],
        );
    }

    #[test]
    fn a_site_is_what_is_to_be_had_or_met_there() {
        expect(
            "Sensors identified Ashfall: an asteroid field",
            &[(Ink::Ore, "Ashfall"), (Ink::Ore, "asteroid field")],
        );
        expect(
            "Sensors: a contact looks like a hostile outpost",
            &[(Ink::Foe, "hostile outpost")],
        );
        expect(
            "Sensors picked up an unknown contact",
            &[(Ink::Site, "unknown contact")],
        );
    }

    #[test]
    fn ore_is_not_what_it_is_refined_into() {
        expect(
            "hauled 5 Titanium Ore and 3 Refined Titanium",
            &[
                (Ink::Ore, "Titanium Ore"),
                (Ink::Material, "Refined Titanium"),
            ],
        );
        expect(
            "4 Fuel Canister, 2 Gauze, 1 Blood Bag (O-)",
            &[
                (Ink::Fuel, "Fuel Canister"),
                (Ink::Medicine, "Gauze"),
                (Ink::Medicine, "Blood Bag (O-)"),
            ],
        );
    }

    #[test]
    fn getting_better_is_not_mistaken_for_getting_worse() {
        let name = name_of(5);
        expect(
            &format!("{name} is no longer in critical condition"),
            &[
                (Ink::Person, &name),
                (Ink::Good, "no longer in critical condition"),
            ],
        );
        expect(
            &format!("{name} got better at Engineering: level 2 → 3"),
            &[
                (Ink::Person, &name),
                (Ink::Skill(Skill::Engineering), "Engineering"),
                (Ink::Good, "level 2 → 3"),
            ],
        );
    }

    #[test]
    fn plain_words_stay_plain() {
        // A thing's name is one name, whatever words are in it.
        for text in ["", "The deadline", "Command view", "headway", "→ · ▲"] {
            expect(text, &[]);
        }
        for d in &Defs::builtin().structures {
            let known = Defs::builtin().items.iter().any(|i| i.name == d.name);
            assert!(known || words(&format!("built a {}", d.name)).is_empty());
        }
    }
}
