//! The carried-mass bar: how much is carried against the soft limit
//! (where steps start to slow) and the hard limit (no pick-up past it),
//! with the slowdown it costs now.

use super::view::kilo;
use crate::game::view::LoadView;
use crate::render::ui::{theme, Rect, UiElement};

/// `part` of `whole` as a share of `w` pixels (`w` at or past `whole`).
fn share(part: u64, whole: u64, w: u32) -> u32 {
    if whole == 0 {
        return w;
    }
    (part.min(whole) * u64::from(w) / whole) as u32
}

/// The bar in `rect`: the track, the fill (the full width is the hard
/// limit) and a mark at each limit.
pub fn bar_elements(rect: Rect, load: &LoadView) -> Vec<UiElement> {
    let hard = u64::from(load.hard_g);
    let fill = if load.mass_g > u64::from(load.soft_g) {
        theme::WARN
    } else {
        theme::GOOD
    };
    let mark = |at: u32, fill| UiElement::Panel {
        x: rect.x + at.min(rect.w.saturating_sub(2)) as i32,
        y: (rect.y - 3).max(0) as u32,
        w: 2,
        h: rect.h + 6,
        fill,
    };
    vec![
        UiElement::Frame {
            rect,
            fill: theme::TRACK,
            edge: theme::TRACK,
            radius: 4,
            raised: false,
        },
        UiElement::Frame {
            rect: Rect {
                w: share(load.mass_g, hard, rect.w),
                ..rect
            },
            fill,
            edge: fill,
            radius: 4,
            raised: false,
        },
        mark(share(u64::from(load.soft_g), hard, rect.w), theme::TEXT),
        mark(rect.w, theme::BAD),
    ]
}

/// `Carried 9.4 kg (slower past 20.0 kg, limit 50.0 kg)`.
pub fn mass_line(load: &LoadView) -> String {
    format!(
        "Carried {} kg (slower past {} kg, limit {} kg)",
        kilo(load.mass_g),
        kilo(u64::from(load.soft_g)),
        kilo(u64::from(load.hard_g))
    )
}

/// The slowdown now: none, or the extra ticks each step takes.
pub fn slowdown_line(load: &LoadView) -> String {
    match load.extra_step_ticks {
        0 => "No slowdown".to_string(),
        1 => "Slowdown: +1 tick per step".to_string(),
        n => format!("Slowdown: +{n} ticks per step"),
    }
}
