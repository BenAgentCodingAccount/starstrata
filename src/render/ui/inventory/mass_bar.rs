//! The carried-mass bar: how much is carried against the soft limit
//! (where steps start to slow) and the hard limit (no pick-up past it),
//! with the slowdown it costs now.

use super::layout::Rect;
use super::view::kilo;
use crate::game::view::LoadView;
use crate::render::ui::UiElement;

/// The bar's background.
const TRACK: (u8, u8, u8, u8) = (50, 52, 64, 255);
/// Fill up to the soft limit.
const LIGHT: (u8, u8, u8, u8) = (90, 180, 110, 255);
/// Fill past the soft limit.
const HEAVY: (u8, u8, u8, u8) = (220, 160, 60, 255);
/// The soft limit's mark.
const SOFT_MARK: (u8, u8, u8, u8) = (240, 220, 90, 255);
/// The hard limit's mark.
const HARD_MARK: (u8, u8, u8, u8) = (230, 70, 60, 255);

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
        HEAVY
    } else {
        LIGHT
    };
    let mark = |at: u32, fill| UiElement::Panel {
        x: rect.x + at.min(rect.w.saturating_sub(2)) as i32,
        y: (rect.y - 3).max(0) as u32,
        w: 2,
        h: rect.h + 6,
        fill,
    };
    vec![
        UiElement::Panel {
            x: rect.x,
            y: rect.y.max(0) as u32,
            w: rect.w,
            h: rect.h,
            fill: TRACK,
        },
        UiElement::Panel {
            x: rect.x,
            y: rect.y.max(0) as u32,
            w: share(load.mass_g, hard, rect.w),
            h: rect.h,
            fill,
        },
        mark(share(u64::from(load.soft_g), hard, rect.w), SOFT_MARK),
        mark(rect.w, HARD_MARK),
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
