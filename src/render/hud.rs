//! Small HUD readouts drawn every frame, outside menus.

use crate::render::speed_buttons;
use crate::render::ui::{Anchor, UiElement};

/// Gap between the readouts and the window's edges, and the level readout
/// and the speed buttons over it.
const LEVEL_MARGIN: u32 = 10;

/// About how tall a one-line text block at size 16 is, padding included.
const ONE_LINE_HEIGHT: u32 = 34;

/// The level readout's bottom edge.
const LEVEL_BOTTOM: u32 = speed_buttons::BOTTOM + LEVEL_MARGIN / 2 + ONE_LINE_HEIGHT;

/// The name of level `z`: `"Level 0"`, `"Level +1"`, `"Level -2"`.
pub fn level_label(z: i16) -> String {
    if z > 0 {
        format!("Level +{z}")
    } else {
        format!("Level {z}")
    }
}

/// The readout of the player's level, under the speed buttons in the
/// top-right corner of a window `win_w` pixels wide.
pub fn level_badge(z: i16, win_w: u32) -> UiElement {
    UiElement::TextBlock {
        anchor: Anchor::BottomRight,
        x: win_w.saturating_sub(LEVEL_MARGIN) as i32,
        y: LEVEL_BOTTOM,
        lines: vec![level_label(z)],
        size: 1600,
    }
}

/// Which way the game is played now, at the top of a window `win_w` wide:
/// as the possessed person, by their `role`, or over everyone with nobody
/// possessed.
pub fn mode_badge(role: Option<&str>, win_w: u32) -> UiElement {
    let text = match role {
        Some(role) => format!("CONTROLLING: {role} [Tab to exit]"),
        None => "RTS VIEW".to_string(),
    };
    UiElement::TextBlock {
        anchor: Anchor::Center,
        x: (win_w / 2) as i32,
        y: LEVEL_MARGIN + ONE_LINE_HEIGHT / 2,
        lines: vec![text],
        size: 1600,
    }
}

/// The tool in hand in the free camera's build mode (`text`), under the
/// mode badge at the top of a window `win_w` wide, for as long as it is.
pub fn tool_badge(text: String, win_w: u32) -> UiElement {
    UiElement::TextBlock {
        anchor: Anchor::Center,
        x: (win_w / 2) as i32,
        y: LEVEL_MARGIN + ONE_LINE_HEIGHT + ONE_LINE_HEIGHT / 2,
        lines: vec![text],
        size: 1400,
    }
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
        y: LEVEL_BOTTOM + count * ONE_LINE_HEIGHT,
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
    fn the_mode_names_who_is_controlled_and_how_to_stop() {
        let text = |role| match mode_badge(role, 800) {
            UiElement::TextBlock { lines, .. } => lines.join(" "),
            _ => String::new(),
        };
        assert_eq!(text(None), "RTS VIEW");
        assert_eq!(
            text(Some("Engineer")),
            "CONTROLLING: Engineer [Tab to exit]"
        );
    }

    #[test]
    fn the_level_sits_under_the_speed_buttons() {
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
        assert_eq!(y, 73);
        assert_eq!(lines, vec!["Level -1".to_string()]);
    }
}
