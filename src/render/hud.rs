//! Small HUD readouts drawn every frame, outside menus.

use crate::render::ui::{Anchor, UiElement};

/// Gap between the level readout and the window's top and right edges.
const LEVEL_MARGIN: u32 = 10;

/// About how tall a one-line text block at size 16 is, padding included.
const ONE_LINE_HEIGHT: u32 = 34;

/// The name of level `z`: `"Level 0"`, `"Level +1"`, `"Level -2"`.
pub fn level_label(z: i16) -> String {
    if z > 0 {
        format!("Level +{z}")
    } else {
        format!("Level {z}")
    }
}

/// The readout of the player's level, in the top-right corner of a window
/// `win_w` pixels wide.
pub fn level_badge(z: i16, win_w: u32) -> UiElement {
    UiElement::TextBlock {
        anchor: Anchor::BottomRight,
        x: win_w.saturating_sub(LEVEL_MARGIN) as i32,
        y: LEVEL_MARGIN + ONE_LINE_HEIGHT,
        lines: vec![level_label(z)],
        size: 1600,
    }
}

/// How fast the game runs, at the top of a window `win_w` wide: "Paused" at
/// 0, "2x" and up; `None` at the normal speed.
pub fn speed_badge(speed: u32, win_w: u32) -> Option<UiElement> {
    let text = match speed {
        0 => "Paused".to_string(),
        1 => return None,
        n => format!("{n}x"),
    };
    Some(UiElement::TextBlock {
        anchor: Anchor::Center,
        x: (win_w / 2) as i32,
        y: LEVEL_MARGIN + ONE_LINE_HEIGHT / 2,
        lines: vec![text],
        size: 1600,
    })
}

/// What the player is doing, under the level badge in a window `win_w`
/// wide: "Lying down" while they rest, "Pulling <name>" (`pulling`).
/// `None` when neither.
pub fn doing_badge(resting: bool, pulling: Option<&str>, win_w: u32) -> Option<UiElement> {
    let mut lines = Vec::new();
    if resting {
        lines.push("Lying down".to_string());
    }
    if let Some(name) = pulling {
        lines.push(format!("Pulling {name}"));
    }
    let count = lines.len() as u32;
    (count > 0).then(|| UiElement::TextBlock {
        anchor: Anchor::BottomRight,
        x: win_w.saturating_sub(LEVEL_MARGIN) as i32,
        y: LEVEL_MARGIN + (1 + count) * ONE_LINE_HEIGHT,
        lines,
        size: 1600,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_named_with_their_sign() {
        assert_eq!(level_label(0), "Level 0");
        assert_eq!(level_label(1), "Level +1");
        assert_eq!(level_label(-2), "Level -2");
    }

    #[test]
    fn the_speed_shows_unless_it_is_normal() {
        let text = |speed| match speed_badge(speed, 800) {
            Some(UiElement::TextBlock { lines, .. }) => lines.join(" "),
            _ => String::new(),
        };
        assert_eq!([0, 1, 2, 3].map(text), ["Paused", "", "2x", "3x"]);
    }

    #[test]
    fn the_badge_sits_in_the_top_right_corner() {
        let UiElement::TextBlock {
            anchor,
            x,
            y,
            lines,
            ..
        } = level_badge(-1, 800)
        else {
            panic!("the badge is a text block");
        };
        assert_eq!(anchor, Anchor::BottomRight);
        assert_eq!(x, 790);
        assert_eq!(y, 44);
        assert_eq!(lines, vec!["Level -1".to_string()]);
    }
}
