//! Text in which some words are said to be something: a person, a body
//! part, damage ([`Ink`]). The rest reads plain, so what matters stands
//! out. A screen says what words are; what colour that is, is
//! [`super::super::theme`]'s.

use std::borrow::{Borrow, Cow};
use std::ops::{Deref, Range};

use super::super::theme::{self, Rgba};
use crate::game::defs::Defs;
use crate::game::sector::SiteKind;
use crate::game::skills::Skill;
use crate::game::view::ResourceGroup;

/// What a word is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    /// Someone's name: one of the player's people, or a bystander.
    Person,
    /// Someone's name: an enemy.
    Foe,
    /// How much something hurt.
    Damage,
    /// A part of the body, or an organ.
    BodyPart,
    Weapon,
    Medicine,
    /// Rock that is no use until it is refined.
    Ore,
    /// What things are built of.
    Material,
    Fuel,
    /// Any other item.
    Item,
    Skill(Skill),
    /// A place on the system map: a derelict, a beacon, an unknown contact.
    Site,
    /// Air to breathe, and what carries it.
    Air,
    Hot,
    Cold,
    /// It went or is well.
    Good,
    /// Take care.
    Warn,
    /// Real danger: nothing else is this red.
    Bad,
}

impl Ink {
    pub fn color(self) -> Rgba {
        match self {
            Ink::Person => theme::PERSON,
            Ink::Foe => theme::FOE,
            Ink::Damage => theme::DAMAGE,
            Ink::BodyPart => theme::BODY_PART,
            Ink::Weapon => theme::WEAPON,
            Ink::Medicine => theme::MEDICINE,
            Ink::Ore => theme::ORE,
            Ink::Material => theme::MATERIAL,
            Ink::Fuel => theme::FUEL,
            Ink::Item => theme::ITEM,
            Ink::Skill(Skill::Engineering) => theme::ENGINEERING,
            Ink::Skill(Skill::Construction) => theme::CONSTRUCTION,
            Ink::Skill(Skill::Medicine) => theme::MEDICINE,
            Ink::Skill(Skill::Combat) => theme::WEAPON,
            Ink::Skill(Skill::Farming) => theme::FARMING,
            Ink::Site => theme::SITE,
            Ink::Air => theme::AIR,
            Ink::Hot => theme::HOT,
            Ink::Cold => theme::COLD,
            Ink::Good => theme::GOOD,
            Ink::Warn => theme::WARN,
            Ink::Bad => theme::BAD,
        }
    }

    /// What an item of a group is; `ore` if it has to be refined first.
    pub fn of_group(group: ResourceGroup, ore: bool) -> Self {
        match group {
            ResourceGroup::Materials if ore => Ink::Ore,
            ResourceGroup::Materials => Ink::Material,
            ResourceGroup::Fuel => Ink::Fuel,
            ResourceGroup::Medical => Ink::Medicine,
            ResourceGroup::Weapons => Ink::Weapon,
            ResourceGroup::Food
            | ResourceGroup::Tools
            | ResourceGroup::Clothing
            | ResourceGroup::Other => Ink::Item,
        }
    }

    /// What a site of the system map is, by what is to be had or met there:
    /// ore, an enemy, or neither.
    pub fn of_site(kind: SiteKind) -> Self {
        match kind {
            SiteKind::AsteroidField => Ink::Ore,
            SiteKind::HostileOutpost => Ink::Foe,
            SiteKind::Home | SiteKind::Derelict | SiteKind::DistressBeacon | SiteKind::Orbit => {
                Ink::Site
            }
        }
    }

    /// What an item of kind `item` is.
    pub fn of_item(defs: &Defs, item: u16) -> Self {
        let def = defs.item(item);
        if def.is_some_and(|d| d.organ.is_some()) {
            return Ink::BodyPart;
        }
        let ore = def.is_some_and(|d| d.has_tag("ore"));
        Self::of_group(ResourceGroup::of(defs, item), ore)
    }
}

/// Bytes `from..to` of a [`Rich`] are `ink`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub from: usize,
    pub to: usize,
    pub ink: Ink,
}

/// A line of text and what some of its words are. It reads as the plain
/// text wherever one is wanted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rich {
    text: String,
    /// In order, none over another.
    spans: Vec<Span>,
}

impl Rich {
    /// All of `text` as `ink`.
    pub fn inked(text: impl Into<String>, ink: Ink) -> Self {
        Rich::default().ink(ink, &text.into())
    }

    /// This, then `text` that is nothing in particular.
    pub fn plain(mut self, text: &str) -> Self {
        self.text.push_str(text);
        self
    }

    /// This, then `text`, which is `ink`.
    pub fn ink(mut self, ink: Ink, text: &str) -> Self {
        let from = self.text.len();
        self.text.push_str(text);
        self.mark(from..self.text.len(), ink);
        self
    }

    /// This, then `other`.
    pub fn then(mut self, other: &Rich) -> Self {
        let by = self.text.len();
        self.text.push_str(&other.text);
        self.spans.extend(other.spans.iter().map(|s| Span {
            from: s.from + by,
            to: s.to + by,
            ink: s.ink,
        }));
        self
    }

    /// Say that `range`, after all that is marked so far, is `ink`.
    pub fn mark(&mut self, range: Range<usize>, ink: Ink) {
        debug_assert!(self.spans.last().is_none_or(|s| s.to <= range.start));
        if !range.is_empty() {
            self.spans.push(Span {
                from: range.start,
                to: range.end,
                ink,
            });
        }
    }

    /// The marked words, in order.
    pub fn words(&self) -> Vec<(Ink, &str)> {
        let word = |s: &Span| (s.ink, &self.text[s.from..s.to]);
        self.spans.iter().map(word).collect()
    }

    /// What the character at byte `at` is part of.
    pub fn ink_at(&self, at: usize) -> Option<Ink> {
        let i = self.spans.partition_point(|s| s.to <= at);
        self.spans.get(i).filter(|s| s.from <= at).map(|s| s.ink)
    }

    /// Only `range` of it.
    pub fn slice(&self, range: Range<usize>) -> Self {
        let mut out = Rich::from(&self.text[range.clone()]);
        for s in &self.spans {
            let (from, to) = (s.from.max(range.start), s.to.min(range.end));
            if from < to {
                out.mark(from - range.start..to - range.start, s.ink);
            }
        }
        out
    }

    /// This broken into `lines`: each a piece of its text, in order, with
    /// only spaces left out between them.
    pub fn broken(&self, lines: &[String]) -> Vec<Self> {
        let mut at = 0;
        let piece = |line: &String| match self.text[at..].find(line.as_str()) {
            Some(found) => {
                let from = at + found;
                at = from + line.len();
                self.slice(from..at)
            }
            None => Rich::from(line),
        };
        lines.iter().map(piece).collect()
    }

    /// Before and after its first tab, if it has one.
    pub fn split_tab(&self) -> (Self, Self) {
        match self.text.find('\t') {
            Some(at) => (self.slice(0..at), self.slice(at + 1..self.text.len())),
            None => (self.clone(), Rich::default()),
        }
    }

    /// The same words, none of them anything.
    pub fn unmarked(&self) -> Self {
        Rich::from(self.text.as_str())
    }
}

/// `lines`, each plain.
pub fn plain_lines(lines: Vec<String>) -> Vec<Rich> {
    lines.into_iter().map(Rich::from).collect()
}

impl Deref for Rich {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

impl Borrow<str> for Rich {
    fn borrow(&self) -> &str {
        &self.text
    }
}

impl std::fmt::Display for Rich {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.pad(&self.text)
    }
}

impl From<String> for Rich {
    fn from(text: String) -> Self {
        Self {
            text,
            spans: Vec::new(),
        }
    }
}

impl From<&String> for Rich {
    fn from(text: &String) -> Self {
        text.clone().into()
    }
}

impl From<&str> for Rich {
    fn from(text: &str) -> Self {
        text.to_string().into()
    }
}

impl From<Cow<'_, str>> for Rich {
    fn from(text: Cow<'_, str>) -> Self {
        text.into_owned().into()
    }
}

impl From<&Rich> for Rich {
    fn from(text: &Rich) -> Self {
        text.clone()
    }
}

impl PartialEq<str> for Rich {
    fn eq(&self, other: &str) -> bool {
        self.text == other
    }
}

impl PartialEq<&str> for Rich {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}

impl PartialEq<String> for Rich {
    fn eq(&self, other: &String) -> bool {
        self.text == *other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit() -> Rich {
        Rich::from("")
            .ink(Ink::Person, "Mara Voss")
            .plain(" hurt the ")
            .ink(Ink::BodyPart, "left arm")
    }

    #[test]
    fn it_reads_as_plain_text_and_knows_its_words() {
        let r = hit();
        assert_eq!(r, "Mara Voss hurt the left arm");
        assert_eq!(
            r.words(),
            [(Ink::Person, "Mara Voss"), (Ink::BodyPart, "left arm")]
        );
        assert_eq!(r.ink_at(0), Some(Ink::Person));
        assert_eq!(r.ink_at(9), None, "the space after the name");
        assert_eq!(r.ink_at(r.len() - 1), Some(Ink::BodyPart));
    }

    #[test]
    fn words_stay_marked_where_a_line_breaks_in_them() {
        let lines = ["Mara", "Voss hurt the left", "arm"].map(String::from);
        let broken = hit().broken(&lines);
        assert_eq!(broken, lines);
        assert_eq!(broken[0].words(), [(Ink::Person, "Mara")]);
        assert_eq!(
            broken[1].words(),
            [(Ink::Person, "Voss"), (Ink::BodyPart, "left")]
        );
        assert_eq!(broken[2].words(), [(Ink::BodyPart, "arm")]);
    }

    #[test]
    fn a_row_splits_at_its_tab() {
        let row = hit().plain("\t").ink(Ink::Warn, "4");
        let (left, right) = row.split_tab();
        assert_eq!(left, hit());
        assert_eq!(right.words(), [(Ink::Warn, "4")]);
        assert_eq!(hit().split_tab().1, "");
    }

    /// But for two skills, which share theirs with what they use.
    #[test]
    fn every_ink_has_a_colour_of_its_own() {
        let all = [
            Ink::Person,
            Ink::Foe,
            Ink::Damage,
            Ink::BodyPart,
            Ink::Weapon,
            Ink::Medicine,
            Ink::Ore,
            Ink::Material,
            Ink::Fuel,
            Ink::Item,
            Ink::Skill(Skill::Engineering),
            Ink::Skill(Skill::Construction),
            Ink::Site,
            Ink::Air,
            Ink::Hot,
            Ink::Cold,
            Ink::Good,
            Ink::Warn,
            Ink::Bad,
        ];
        let apart = |a: Rgba, b: Rgba| {
            a.0.abs_diff(b.0) as u32 + a.1.abs_diff(b.1) as u32 + a.2.abs_diff(b.2) as u32
        };
        for (i, a) in all.iter().enumerate() {
            // Light enough to read on every window's dark back.
            let (r, g, b, _) = a.color();
            let light = (u32::from(r) * 3 + u32::from(g) * 6 + u32::from(b)) / 10;
            assert!(light >= 125, "{a:?} is too dark: {light}");
            for b in &all[i + 1..] {
                assert!(apart(a.color(), b.color()) >= 24, "{a:?} and {b:?}");
            }
        }
    }
}
