//! A crew card on the bar: the sign of their job, their name, their health
//! in a thick bar with their mood in a thin one under it, and a word only
//! when something is wrong.

use super::{CrewChip, Trouble};
use crate::render::ui::widgets::{self, label, text_width, Look};
use crate::render::ui::{theme, Align, Rect, UiElement};

pub const CARD_H: i32 = 56;
/// The job's picture.
const ICON: i32 = 36;
const PAD: i32 = 8;
/// Where the name and the bars begin.
const LEFT: i32 = PAD + ICON + 8;
/// The bars are no shorter than this, so that a word fits on them.
const LEAST: i32 = 104;
/// Room for the sign of trouble after the name, there or not: a card stays
/// as wide as it is.
const SIGN: i32 = 18;

impl Trouble {
    fn word(self) -> &'static str {
        match self {
            Self::Down => "Down",
            Self::Bleeding => "Bleeding",
            Self::Breakdown => "Breakdown",
        }
    }
}

pub fn card_width(chip: &CrewChip) -> i32 {
    let name = text_width(&chip.name, theme::BODY) + SIGN + 4;
    LEFT + name.max(LEAST) + PAD
}

/// The colour of a health bar: green, yellow from three quarters down, red
/// from two fifths.
pub fn health_color(pct: u8) -> theme::Rgba {
    match pct {
        75.. => theme::GOOD,
        40..=74 => theme::WARN,
        _ => theme::BAD,
    }
}

/// Where the mood on a card in `r` takes clicks: along its bottom.
pub fn mood_strip(r: Rect) -> Rect {
    Rect::new(r.x, r.bottom() - 13, r.w as i32, 13)
}

/// The card in `r`, brighter when `hovered`, its mood when `on_mood`.
pub fn card(chip: &CrewChip, r: Rect, hovered: bool, on_mood: bool) -> Vec<UiElement> {
    let look = Look::on(chip.selected);
    let (fill, edge, color) = look.colors(hovered);
    let worst = match chip.trouble {
        Some(Trouble::Down) => Some(theme::BAD),
        Some(_) => Some(theme::WARN),
        None => None,
    };
    let mut out = vec![widgets::plate(r, fill, worst.unwrap_or(edge))];
    out.extend((look == Look::On).then(|| widgets::on_bar(r, theme::CUT)));
    let icon = Rect::new(r.x + PAD, r.y + (CARD_H - ICON) / 2, ICON, ICON);
    out.extend(widgets::slot(icon, chip.job, None));
    let wide = r.w as i32 - LEFT - PAD;
    let line = |y: i32, h: i32| Rect::new(r.x + LEFT, r.y + y, wide, h);
    let name = chip.name.as_str();
    out.push(label(line(4, 20), Align::Left, theme::BODY, color, name));
    let health = line(26, 14);
    let done = (u64::from(chip.health), 100);
    out.extend(widgets::bar(health, done, health_color(chip.health)));
    if let Some((points, _)) = chip.mood {
        // Thicker under the mouse: it is a button of its own.
        let (y, thick) = if on_mood { (42, 9) } else { (43, 6) };
        let done = (u64::from(points), 100);
        out.extend(widgets::bar(line(y, thick), done, theme::MOOD));
    }
    if let (Some(trouble), Some(color)) = (chip.trouble, worst) {
        let at = Rect::new(line(6, 16).right() - 16, r.y + 6, 16, 16);
        out.extend(widgets::sign(at, trouble == Trouble::Down));
        let w = text_width(trouble.word(), theme::SMALL) + 12;
        let at = Rect::new(health.right() - w, health.y - 1, w, 16);
        out.push(widgets::boxed(at, theme::WELL, color));
        let small = theme::SMALL;
        out.push(label(at, Align::Centre, small, color, trouble.word()));
    }
    out
}
