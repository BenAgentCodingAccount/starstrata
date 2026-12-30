//! Which of the four fonts a line is in: words in the first, figures, keys
//! and tags in the second, where every sign is as wide as any other, so
//! that figures stand under one another and don't shift as they change, and
//! what a machine shows on its own panel in the third, and a slanted aside in
//! the last.

/// One of the game's fonts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Face {
    /// Chakra Petch.
    #[default]
    Words,
    /// JetBrains Mono.
    Mono,
    /// Starstrata Plate: heavy capitals, only where a widget asks for them
    /// (`widgets::machine`).
    Machine,
    /// Chakra Petch slanted: a remark beside what is said (`widgets::note`).
    Note,
}

/// The longest unit written after a figure ("45 min", "3 t").
const UNIT: usize = 3;

impl Face {
    /// The face `text` is in when nobody says: figures, with no more than
    /// short units among them, are [`Face::Mono`].
    pub fn of(text: &str) -> Self {
        let mut run = 0;
        let mut longest = 0;
        for c in text.chars() {
            run = if c.is_alphabetic() { run + 1 } else { 0 };
            longest = longest.max(run);
        }
        // "3 t" is a figure; "Level 3" and "MK 2" are words with one in.
        let first = text.chars().find(|c| c.is_alphanumeric());
        if first.is_some_and(|c| c.is_ascii_digit()) && longest <= UNIT {
            Face::Mono
        } else {
            Face::Words
        }
    }
}

/// How wide `text` is in [`Face::Mono`] at `size` (hundredths of a pixel):
/// every sign is six tenths of it.
pub fn mono_text_width(text: &str, size: u32) -> i32 {
    (text.chars().count() as u64 * u64::from(size) * 6).div_ceil(1000) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_and_their_units_are_mono() {
        for text in ["60", "1,250 / 3,000", "47%", "45 min", "−10", "002°", "1x"] {
            assert_eq!(Face::of(text), Face::Mono, "{text}");
        }
        for text in ["", "–", "Steel Sheet 7", "20 power", "Day 1", "Level 0"] {
            assert_eq!(Face::of(text), Face::Words, "{text}");
        }
    }
}
