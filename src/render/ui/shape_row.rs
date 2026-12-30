//! The row of shapes a wall or a window can have ([`TileShape`]): the whole
//! tile first, then each form, drawn the way it is turned. Under the tool in
//! hand, and in the build window's details.

use super::widgets::{plate, Look};
use super::{theme, Rect, UiElement};
use crate::game::world::{ShapeForm, TileShape, PARTS};

/// How many there are: the whole tile and every form.
pub const SHAPES: usize = ShapeForm::ALL.len() + 1;
/// A button's side, and what is between two.
pub const SHAPE_SIDE: i32 = 32;
const GAP: i32 = 4;
/// How wide the row is.
pub const SHAPE_ROW_W: i32 = SHAPES as i32 * (SHAPE_SIDE + GAP) - GAP;

/// Which of the row `shape` is.
fn place_of(shape: Option<TileShape>) -> usize {
    let form = |s: TileShape| ShapeForm::ALL.iter().position(|&f| f == s.form());
    shape.and_then(form).map_or(0, |i| i + 1)
}

/// The `i`th of the row, turned as `now` is.
pub fn shape_picked(i: usize, now: Option<TileShape>) -> Option<TileShape> {
    let form = *ShapeForm::ALL.get(i.checked_sub(1)?)?;
    let (turn, flipped) = now.map_or((0, false), |s| (s.turn(), s.is_flipped()));
    Some(TileShape::new(form, turn, flipped))
}

/// The one after `now` in the row, round to the first.
pub fn next_shape(now: Option<TileShape>) -> Option<TileShape> {
    shape_picked((place_of(now) + 1) % SHAPES, now)
}

fn button_rect(i: usize, (x, y): (i32, i32)) -> Rect {
    Rect::new(x + i as i32 * (SHAPE_SIDE + GAP), y, SHAPE_SIDE, SHAPE_SIDE)
}

/// Which of the row at `at` pixel `(x, y)` is on.
pub fn shape_row_hit(at: (i32, i32), (x, y): (i32, i32)) -> Option<usize> {
    (0..SHAPES).find(|&i| button_rect(i, at).contains(x, y))
}

/// The row, its left top at `at`, with `now` picked and what is under
/// `cursor` brighter.
pub fn shape_row(
    at: (i32, i32),
    now: Option<TileShape>,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let on = place_of(now);
    let under = cursor.and_then(|c| shape_row_hit(at, c));
    let one = |i| {
        let r = button_rect(i, at);
        let (fill, edge, color) = Look::on(i == on).colors(under == Some(i));
        let mut out = vec![plate(r, fill, edge)];
        out.extend(outline(r.inset(6, 6), shape_picked(i, now), color));
        out
    };
    (0..SHAPES).flat_map(one).collect()
}

/// What of a tile is solid, in `r`: a strip for each run of pixels.
fn outline(r: Rect, shape: Option<TileShape>, color: theme::Rgba) -> Vec<UiElement> {
    let Some(shape) = shape else {
        return vec![super::widgets::boxed(r, color, color)];
    };
    let (w, h) = (r.w as i32, r.h as i32);
    let part = |v: i32, of: i32| (2 * v + 1) * PARTS / (2 * of);
    let strip = |y: i32| {
        let solid = |x: &i32| shape.is_solid_at(part(*x, w), part(y, h));
        let from = (0..w).find(solid)?;
        let to = (0..w).rev().find(solid)?;
        let strip = Rect::new(r.x + from, r.y + y, to - from + 1, 1);
        Some(super::widgets::boxed(strip, color, color))
    };
    (0..h).filter_map(strip).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_goes_round_and_keeps_the_turn() {
        let mut now = shape_picked(1, None).map(|s| s.turned(3));
        assert_eq!(place_of(now), 1);
        for i in 2..SHAPES {
            now = next_shape(now);
            assert_eq!(place_of(now), i);
            assert_eq!(now.unwrap().turn(), 3);
        }
        assert_eq!(next_shape(now), None);
        assert_eq!(place_of(next_shape(None)), 1);
    }

    #[test]
    fn each_is_clicked_where_it_is_drawn() {
        for i in 0..SHAPES {
            let at = button_rect(i, (10, 20)).centre();
            assert_eq!(shape_row_hit((10, 20), at), Some(i));
        }
        assert_eq!(shape_row_hit((10, 20), (9, 20)), None);
        assert!(shape_row((0, 0), None, None).len() > SHAPES);
    }
}
