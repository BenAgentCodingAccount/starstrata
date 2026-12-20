//! The speed buttons in the window's top-right corner: "Pause", "1x", "2x"
//! and "3x". The speed the game runs at is lit, so they are the readout too.

use crate::render::ui::{Rect, UiElement};

/// Space to the window's top and right edges.
const MARGIN: u32 = 10;
/// How tall the buttons are.
const HEIGHT: u32 = 24;
/// Space between two of them.
const GAP: u32 = 3;
/// Each button's speed (0 pauses) and width, left to right.
const BUTTONS: [(u32, u32); 4] = [(0, 72), (1, 34), (2, 34), (3, 34)];
const TEXT_SIZE: u32 = 1300;

/// The bottom edge of the row: what else is in the corner goes below it.
pub const BOTTOM: u32 = MARGIN + HEIGHT;

/// Each button's speed and box, in a window `win_w` wide.
fn buttons(win_w: u32) -> [(u32, Rect); 4] {
    let all: u32 = BUTTONS.iter().map(|&(_, w)| w + GAP).sum::<u32>() - GAP;
    let mut x = win_w as i32 - (MARGIN + all) as i32;
    BUTTONS.map(|(speed, w)| {
        let rect = Rect {
            x,
            y: MARGIN as i32,
            w,
            h: HEIGHT,
        };
        x += (w + GAP) as i32;
        (speed, rect)
    })
}

/// The speed of the button at pixel `(x, y)` of a window `win_w` wide, if
/// one is there; 0 is the pause button.
pub fn speed_at(win_w: u32, (x, y): (i32, i32)) -> Option<u32> {
    let mut all = buttons(win_w).into_iter();
    all.find(|(_, r)| r.contains(x, y)).map(|(speed, _)| speed)
}

/// The buttons, with the one of `speed` (0 while paused) lit and the one
/// under `cursor` brighter.
pub fn speed_buttons(speed: u32, win_w: u32, cursor: Option<(i32, i32)>) -> Vec<UiElement> {
    let under = cursor.and_then(|at| speed_at(win_w, at));
    let draw = |(of, r): (u32, Rect)| {
        let fill = match (of == speed, of) {
            (true, 0) => (170, 70, 40, 240),
            (true, _) => (54, 84, 150, 240),
            (false, _) if under == Some(of) => (58, 64, 86, 240),
            (false, _) => (24, 28, 40, 225),
        };
        let (text, inset) = match (of, of == speed) {
            (0, true) => ("PAUSED".to_string(), 9),
            (0, false) => ("Pause".to_string(), 17),
            (n, _) => (format!("{n}x"), 10),
        };
        [
            UiElement::Panel {
                x: r.x,
                y: r.y as u32,
                w: r.w,
                h: r.h,
                fill,
            },
            UiElement::Text {
                x: r.x + inset,
                y: r.y as u32 + 4,
                size: TEXT_SIZE,
                color: (230, 235, 255, 255),
                text,
            },
        ]
    };
    buttons(win_w).into_iter().flat_map(draw).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_button_is_clicked_where_it_is_drawn() {
        let drawn = speed_buttons(1, 800, None);
        let found: Vec<_> = drawn
            .iter()
            .filter_map(|e| match *e {
                UiElement::Panel { x, y, w, h, .. } => {
                    let middle = (x + w as i32 / 2, (y + h / 2) as i32);
                    Some(speed_at(800, middle))
                }
                _ => None,
            })
            .collect();
        assert_eq!(found, [Some(0), Some(1), Some(2), Some(3)]);
        assert_eq!(speed_at(800, (789, 20)), Some(3), "up to the margin");
        assert_eq!(speed_at(800, (791, 20)), None);
        assert_eq!(speed_at(800, (780, BOTTOM as i32)), None);
        assert_eq!(speed_at(800, (400, 20)), None);
    }

    #[test]
    fn only_the_speed_now_is_lit_and_pausing_says_so() {
        let look = |speed| {
            let (mut fills, mut texts) = (Vec::new(), Vec::new());
            for e in speed_buttons(speed, 800, None) {
                match e {
                    UiElement::Panel { fill, .. } => fills.push(fill),
                    UiElement::Text { text, .. } => texts.push(text),
                    _ => {}
                }
            }
            let plain = fills[if speed == 3 { 2 } else { 3 }];
            let lit: Vec<_> = (0..4).filter(|&i| fills[i] != plain).collect();
            (lit, texts.join(" "))
        };
        assert_eq!(look(0), (vec![0], "PAUSED 1x 2x 3x".to_string()));
        assert_eq!(look(1), (vec![1], "Pause 1x 2x 3x".to_string()));
        assert_eq!(look(3), (vec![3], "Pause 1x 2x 3x".to_string()));
    }
}
