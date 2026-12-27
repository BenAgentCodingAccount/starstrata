//! The panel's Mood page: how they feel, where it is heading, what it does
//! to their work, and every thought behind it with its number and, for what
//! they remember, the time left.

use super::super::widgets::{bar, label};
use super::super::{theme, Align, Rect, UiElement};
use crate::game::view::{MoodBand, MoodSheet, MoodState, ThoughtRow};

/// From the page's top to its first thought.
const HEAD: i32 = 84;
/// How far apart the thoughts are.
const LINE: i32 = 22;

/// The colour of a mood.
pub fn mood_color(band: MoodBand) -> theme::Rgba {
    match band {
        MoodBand::Bad => theme::BAD,
        MoodBand::Plain => theme::TEXT_HEADING,
        MoodBand::Good => theme::GOOD,
    }
}

/// Where mood is going, in words.
pub fn heading_text(sheet: &MoodSheet) -> String {
    match sheet.heading {
        to if to > sheet.points => format!("{} / 100, rising to {to}", sheet.points),
        to if to < sheet.points => format!("{} / 100, falling to {to}", sheet.points),
        _ => format!("{} / 100, steady", sheet.points),
    }
}

/// How near breaking they are, if at all; and once broken, what to do.
fn state_text(state: &MoodState) -> Option<(String, Option<&'static str>)> {
    match state {
        MoodState::Fine => None,
        MoodState::Near {
            wait: 0,
            pct_a_minute,
        } => Some((
            format!("May break down: {pct_a_minute}% chance a minute"),
            None,
        )),
        MoodState::Near { wait, pct_a_minute } => Some((
            format!("May break down in {wait} s ({pct_a_minute}% a minute)"),
            None,
        )),
        MoodState::Broken { words, left } => Some((
            format!("Broke down: {words} ({})", left_text(*left)),
            Some("Possess someone, face them and press E to talk"),
        )),
    }
}

/// A thought's time left: minutes, or seconds in its last one.
fn left_text(left: u32) -> String {
    match left {
        0..=59 => format!("{left} s"),
        _ => format!("{} min", left.div_ceil(60)),
    }
}

/// The page drawn in `r`.
pub(super) fn mood_page(sheet: &MoodSheet, band: MoodBand, r: Rect) -> Vec<UiElement> {
    let line = |y: i32, h: i32| Rect::new(r.x, r.y + y, r.w as i32, h);
    let (dim, small) = (theme::TEXT_DIM, theme::SMALL);
    let text = |at, align, words: String| label(at, align, theme::BODY, theme::TEXT, words);
    let pace = match i64::from(sheet.work_pct) - 100 {
        0 => "Works at a normal pace".to_string(),
        n => format!("{n:+}% work speed"),
    };
    // Broken down, that comes first, then what to do about it; their pace says
    // nothing while they don't work.
    let (upper, lower) = match state_text(&sheet.state) {
        None => ((dim, pace), None),
        Some((near, None)) => ((dim, pace), Some((theme::BAD, near))),
        Some((broke, Some(todo))) => ((theme::BAD, broke), Some((dim, todo.to_string()))),
    };
    let mut out = vec![
        text(line(0, 22), Align::Left, heading_text(sheet)),
        label(line(44, 20), Align::Left, small, upper.0, upper.1),
    ];
    if let Some((ink, words)) = lower {
        out.push(label(line(62, 18), Align::Left, small, ink, words));
    }
    let done = (u64::from(sheet.points), 100);
    out.extend(bar(line(26, 12), done, mood_color(band)));
    let mut rows = vec![ThoughtRow {
        words: "Plain mood".to_string(),
        points: i32::from(sheet.base),
        left: None,
    }];
    rows.extend(sheet.thoughts.iter().cloned());
    // More than fit: the last line adds up the rest.
    let fit = ((r.h as i32 - HEAD) / LINE).max(2) as usize;
    if rows.len() > fit {
        let rest = rows.split_off(fit - 1);
        rows.push(ThoughtRow {
            words: format!("{} more", rest.len()),
            points: rest.iter().map(|t| t.points).sum(),
            left: None,
        });
    }
    for (i, row) in rows.iter().enumerate() {
        let at = line(HEAD + i as i32 * LINE, LINE);
        let number = Rect::new(at.x, at.y, 44, LINE);
        let color = match row.points {
            n if n < 0 => theme::BAD,
            _ if i == 0 => theme::TEXT,
            _ => theme::GOOD,
        };
        let points = if i == 0 {
            row.points.to_string()
        } else {
            format!("{:+}", row.points)
        };
        out.push(label(number, Align::Right, theme::BODY, color, points));
        let words = Rect::new(at.x + 56, at.y, at.w as i32 - 56 - 70, LINE);
        out.push(text(words, Align::Left, row.words.clone()));
        if let Some(left) = row.left {
            out.push(label(at, Align::Right, small, dim, left_text(left)));
        }
    }
    out
}
