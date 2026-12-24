//! [`SteadyQuads`]: a frame's quads written over the last frame's, so the
//! ones at the front that did not change stay where they are, and need not
//! be packed or sent to the GPU again.
//!
//! A frame is written piece by piece, back to front. While every piece so
//! far is as it was, the next one starts where it did in the last frame; at
//! the first that differs the rest of the old frame is dropped and what
//! follows is written anew. The space background and the levels below,
//! which seldom change, come first.

use super::Quad;

/// The quads of a frame being laid out.
#[derive(Debug, Default)]
pub(super) struct SteadyQuads {
    /// The new frame's quads up to `same`, then, while `steady`, the rest
    /// of the last frame's.
    quads: Vec<Quad>,
    /// How many are as they were.
    same: usize,
    /// Whether every piece so far is as it was.
    steady: bool,
}

impl SteadyQuads {
    /// Start a frame over the `last` one's quads (none: all is new).
    pub fn over(last: Vec<Quad>) -> Self {
        SteadyQuads {
            steady: !last.is_empty(),
            quads: last,
            same: 0,
        }
    }

    /// Where the next piece goes.
    pub fn at(&self) -> usize {
        match self.steady {
            true => self.same,
            false => self.quads.len(),
        }
    }

    /// Pass over the next piece, `len` quads, if it is where it was in the
    /// last frame, `was_here` as the caller knows. Whether it is.
    pub fn stays(&mut self, len: usize, was_here: bool) -> bool {
        let stays = self.steady && was_here && self.same + len <= self.quads.len();
        if stays {
            self.same += len;
        }
        stays
    }

    /// The list to add the next piece to, which is not as it was.
    pub fn changed(&mut self) -> &mut Vec<Quad> {
        if self.steady {
            self.quads.truncate(self.same);
            self.steady = false;
        }
        &mut self.quads
    }

    /// Add `piece`, unless the same quads are already there.
    pub fn push(&mut self, piece: &[Quad]) {
        let here = self.quads.get(self.same..self.same + piece.len());
        let was_here = self.steady && here == Some(piece);
        if !self.stays(piece.len(), was_here) {
            self.changed().extend_from_slice(piece);
        }
    }

    /// The frame, and how many of its first quads are as they were.
    pub fn done(mut self) -> (Vec<Quad>, usize) {
        self.changed();
        (self.quads, self.same)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::graphics::gpu::batch::{ImageKey, Space};

    fn quads(at: &[f32]) -> Vec<Quad> {
        let quad = |&x: &f32| Quad::image(Space::World, [x; 4], ImageKey::White);
        at.iter().map(quad).collect()
    }

    /// `pieces` written over `last`.
    fn frame(last: &[f32], pieces: &[&[f32]]) -> (Vec<Quad>, usize) {
        let mut frame = SteadyQuads::over(quads(last));
        for piece in pieces {
            frame.push(&quads(piece));
        }
        frame.done()
    }

    #[test]
    fn quads_stay_up_to_the_first_piece_that_changed() {
        let last = [1.0, 2.0, 3.0, 4.0];
        assert_eq!(
            frame(&last, &[&[1.0, 2.0], &[3.0, 4.0]]),
            (quads(&last), 4),
            "all as it was"
        );
        assert_eq!(
            frame(&last, &[&[1.0, 2.0], &[9.0], &[4.0]]),
            (quads(&[1.0, 2.0, 9.0, 4.0]), 2),
            "what follows a change is new, like it or not"
        );
        assert_eq!(frame(&last, &[&[1.0]]), (quads(&[1.0]), 1), "shorter");
        assert_eq!(
            frame(&last, &[&last, &[5.0]]),
            (quads(&[1.0, 2.0, 3.0, 4.0, 5.0]), 4),
            "longer"
        );
        assert_eq!(frame(&[], &[&[1.0]]), (quads(&[1.0]), 0), "the first");
    }

    #[test]
    fn a_piece_known_to_stay_is_not_written() {
        let mut frame = SteadyQuads::over(quads(&[1.0, 2.0]));
        assert!(frame.stays(1, true) && frame.at() == 1);
        assert!(!frame.stays(1, false) && !frame.stays(2, true));
        frame.changed().extend(quads(&[7.0]));
        assert!(!frame.stays(0, true), "nothing stays after a change");
        assert_eq!((frame.at(), frame.done()), (2, (quads(&[1.0, 7.0]), 1)));
    }
}
