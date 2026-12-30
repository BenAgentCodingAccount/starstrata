//! Emblems and words painted over several floor plates. Each plate keeps
//! the piece of it that is on it, as it keeps the rest of its paint
//! ([`super::Paint`]): what stands there hides that piece only, and taking
//! the plate up takes it along.

use serde::{Deserialize, Serialize};

use super::Heading;
use crate::game::defs::{EmblemId, PaintColorId, PaintDefs};

/// Every letter there is to paint, in the order they stand in the picture
/// `tiles/paint/letters.png` (`art/draw/emblems.py`).
pub const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-.,:&/+!'#";

/// The most letters painted at once.
pub const MOST_LETTERS: usize = 24;

/// Whether `letter` can be painted, or is the gap between words.
pub fn is_letter(letter: u8) -> bool {
    letter == b' ' || LETTERS.contains(&letter)
}

/// The piece of an emblem or of some words on one plate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FloorArt {
    pub piece: ArtPiece,
    /// Which way its top is.
    pub turn: Heading,
    pub color: PaintColorId,
}

/// Which piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ArtPiece {
    /// The plate `at` (across, down) of an emblem.
    Emblem { id: EmblemId, at: (u8, u8) },
    /// Two letters side by side.
    Small([u8; 2]),
    /// The upper or lower half of one letter.
    Large { letter: u8, lower: bool },
}

/// How many quarter turns clockwise from upright something with its top
/// `turn`ed is.
pub fn quarters(turn: Heading) -> u8 {
    (4 + turn.quarter_turns() - Heading::N.quarter_turns()) % 4
}

/// Something to paint over several plates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art<'a> {
    Emblem(EmblemId),
    /// Words, one plate high, or two.
    Words {
        words: &'a str,
        large: bool,
    },
}

impl Art<'_> {
    /// Its pieces, each with how far right and down of the middle plate it
    /// goes when its top is to the north.
    fn pieces(self, defs: &PaintDefs) -> Vec<((i32, i32), ArtPiece)> {
        let (size, pieces) = match self {
            Art::Emblem(id) => {
                let (w, h) = defs.emblem(id).map_or((0, 0), |d| d.size);
                let at = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
                let piece = |at: (u8, u8)| {
                    let on = (i32::from(at.0), i32::from(at.1));
                    (on, ArtPiece::Emblem { id, at })
                };
                ((i32::from(w), i32::from(h)), at.map(piece).collect())
            }
            Art::Words { words, large } => {
                let letters = letters_of(words);
                let mut pieces = Vec::new();
                if large {
                    for (x, &letter) in (0..).zip(&letters).filter(|(_, &l)| l != b' ') {
                        for (y, lower) in [(0, false), (1, true)] {
                            pieces.push(((x, y), ArtPiece::Large { letter, lower }));
                        }
                    }
                    ((letters.len() as i32, 2), pieces)
                } else {
                    for (x, pair) in (0..).zip(letters.chunks(2)) {
                        let pair = [pair[0], pair.get(1).copied().unwrap_or(b' ')];
                        if pair != [b' '; 2] {
                            pieces.push(((x, 0), ArtPiece::Small(pair)));
                        }
                    }
                    ((letters.len().div_ceil(2) as i32, 1), pieces)
                }
            }
        };
        let (left, up) = ((size.0 - 1) / 2, (size.1 - 1) / 2);
        let mut pieces: Vec<((i32, i32), ArtPiece)> = pieces;
        for ((x, y), _) in &mut pieces {
            (*x, *y) = (*x - left, *y - up);
        }
        pieces
    }

    /// What goes on each plate, by how far right and down of the middle one
    /// it is, with its top `turn`ed and in `color`.
    pub fn laid(
        self,
        defs: &PaintDefs,
        turn: Heading,
        color: PaintColorId,
    ) -> Vec<((i32, i32), FloorArt)> {
        let turned = |(mut x, mut y): (i32, i32)| {
            for _ in 0..quarters(turn) {
                (x, y) = (-y, x);
            }
            (x, y)
        };
        let pieces = self.pieces(defs).into_iter();
        pieces
            .map(|(at, piece)| (turned(at), FloorArt { piece, turn, color }))
            .collect()
    }
}

/// `words` as they can be painted: in capitals, without what there is no
/// letter for, no longer than [`MOST_LETTERS`].
pub fn letters_of(words: &str) -> Vec<u8> {
    let capitals = words.bytes().map(|b| b.to_ascii_uppercase());
    let mut letters: Vec<u8> = capitals.filter(|&b| is_letter(b)).collect();
    letters.truncate(MOST_LETTERS);
    letters
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Defs;

    const RED: PaintColorId = PaintColorId(5);

    fn laid(art: Art, turn: Heading) -> Vec<((i32, i32), ArtPiece)> {
        let all = art.laid(&Defs::builtin().paint, turn, RED);
        all.into_iter().map(|(at, a)| (at, a.piece)).collect()
    }

    #[test]
    fn small_words_take_a_plate_for_two_letters() {
        let art = Art::Words {
            words: "bay 4~",
            large: false,
        };
        let on = |x, pair: &[u8; 2]| ((x, 0), ArtPiece::Small(*pair));
        let all = [on(-1, b"BA"), on(0, b"Y "), on(1, b"4 ")];
        assert_eq!(laid(art, Heading::N), all);
    }

    #[test]
    fn large_words_are_two_plates_high_and_turn_about_the_middle() {
        let art = Art::Words {
            words: "A B",
            large: true,
        };
        let at = |turn| {
            let mut at: Vec<_> = laid(art, turn).into_iter().map(|(at, _)| at).collect();
            at.sort_unstable();
            at
        };
        assert_eq!(at(Heading::N), [(-1, 0), (-1, 1), (1, 0), (1, 1)]);
        assert_eq!(at(Heading::E), [(-1, -1), (-1, 1), (0, -1), (0, 1)]);
    }

    #[test]
    fn an_emblem_covers_its_plates_once_whichever_way_it_is_turned() {
        for def in &Defs::builtin().paint.emblems {
            let all = usize::from(def.size.0) * usize::from(def.size.1);
            for turn in [Heading::N, Heading::E, Heading::S, Heading::W] {
                let laid = laid(Art::Emblem(def.id), turn);
                let on: std::collections::BTreeSet<_> = laid.iter().map(|p| p.0).collect();
                assert_eq!((laid.len(), on.len()), (all, all), "{}", def.name);
            }
        }
    }
}
