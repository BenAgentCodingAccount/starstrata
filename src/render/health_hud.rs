//! The health doll (`docs/design/medical.md`, decisions 15 and 22): a
//! small body in the window's bottom-right corner, each part coloured by
//! its damage, the target zone outlined (a click on a part picks it), the
//! health readout above it and status words to its left. The terminal
//! shows one line instead ([`health_line`]).

use crate::game::medical::{BodyPart, Stage};
use crate::game::view::{HealthStatus, HealthView, PartHealth};
use crate::render::ui::widgets::{Ink, Rich};
use crate::render::ui::{theme, widgets, Anchor, Rect, UiElement};

/// Space between the doll's panel and the window's right and bottom edges.
const MARGIN: u32 = theme::SCREEN_MARGIN as u32;
/// The doll's panel, in pixels.
const PANEL_W: u32 = 96;
const PANEL_H: u32 = 166;
pub const DOLL_W: i32 = PANEL_W as i32;
pub const DOLL_H: i32 = PANEL_H as i32;
/// How round its parts are.
const ROUND: u32 = 5;
const TEXT_SIZE: u32 = theme::BODY;
/// Space between the doll and the text beside and above it.
const GAP: u32 = 6;
/// How tall the readout over the doll is, with a little to spare.
const READOUT_H: u32 = 36;

/// Each part's rectangle inside the panel: `(x, y, w, h)`.
fn part_rect(part: BodyPart) -> (u32, u32, u32, u32) {
    match part {
        BodyPart::Head => (36, 12, 24, 24),
        BodyPart::Chest => (30, 39, 36, 50),
        // The doll faces you: its left arm is on your right.
        BodyPart::RightArm => (15, 39, 12, 50),
        BodyPart::LeftArm => (69, 39, 12, 50),
        BodyPart::RightLeg => (30, 92, 17, 60),
        BodyPart::LeftLeg => (49, 92, 17, 60),
    }
}

/// A part's colour: green unhurt, through yellow and orange, to red; grey
/// once at its most.
pub fn part_colour(part: &PartHealth) -> (u8, u8, u8, u8) {
    match part.permille() {
        0 => (70, 190, 90, 255),
        1..=249 => (170, 200, 70, 255),
        250..=499 => (230, 200, 60, 255),
        500..=749 => (235, 140, 45, 255),
        750..=999 => (215, 55, 45, 255),
        _ => (110, 110, 110, 255),
    }
}

/// The word for a status beside the doll.
pub fn status_word(status: HealthStatus, view: &HealthView) -> String {
    match status {
        HealthStatus::Dead => "DEAD".into(),
        HealthStatus::Critical => "CRITICAL".into(),
        HealthStatus::KnockedDown => "KNOCKED DOWN".into(),
        HealthStatus::Bleeding => "BLEEDING".into(),
        HealthStatus::Pale => "LOW BLOOD".into(),
        HealthStatus::Overdose => "OVERDOSE".into(),
        HealthStatus::NoBreath => "NO AIR".into(),
        HealthStatus::Vacuum => "LOW PRESSURE".into(),
        HealthStatus::Cold => "COLD".into(),
        HealthStatus::Hot => "HOT".into(),
        HealthStatus::Internals => match view.tank_permille {
            Some(p) => format!("INTERNALS {}%", p / 10),
            None => "INTERNALS".into(),
        },
        HealthStatus::Adrift => "ADRIFT".into(),
        HealthStatus::Thrusters => "ADRIFT, THRUSTERS ON".into(),
        HealthStatus::Blind => "BLIND".into(),
        HealthStatus::Blurred => "BLURRED".into(),
        HealthStatus::Hungry => "HUNGRY".into(),
        HealthStatus::Weak => "WEAK WITH HUNGER".into(),
        HealthStatus::Starving => "STARVING".into(),
        HealthStatus::Energetic => "ENERGETIC".into(),
        HealthStatus::Mending => "MENDING".into(),
        HealthStatus::Steady => "STEADY HANDS".into(),
    }
}

/// How bad a status is: red for what kills, amber for what will if it goes
/// on.
pub fn status_ink(status: HealthStatus) -> Ink {
    match status {
        HealthStatus::Dead
        | HealthStatus::Critical
        | HealthStatus::Overdose
        | HealthStatus::Starving
        | HealthStatus::NoBreath
        | HealthStatus::Vacuum => Ink::Bad,
        HealthStatus::KnockedDown
        | HealthStatus::Bleeding
        | HealthStatus::Pale
        | HealthStatus::Blind
        | HealthStatus::Hungry
        | HealthStatus::Weak
        | HealthStatus::Blurred
        | HealthStatus::Adrift => Ink::Warn,
        HealthStatus::Cold => Ink::Cold,
        HealthStatus::Hot => Ink::Hot,
        HealthStatus::Internals | HealthStatus::Thrusters => Ink::Air,
        HealthStatus::Energetic | HealthStatus::Mending | HealthStatus::Steady => Ink::Good,
    }
}

/// How bad it is to have `percent` of something the body needs.
pub fn share_ink(percent: i64) -> Ink {
    match percent {
        75.. => Ink::Good,
        40..=74 => Ink::Warn,
        _ => Ink::Bad,
    }
}

/// Health as a whole percent (below 0 while critical).
pub fn health_percent(view: &HealthView) -> i32 {
    view.health * 100 / view.max.max(1) as i32
}

/// The top edge of the health display, its readout over the doll, in a
/// window `win`.
pub fn top_edge(win: (u32, u32)) -> i32 {
    origin(win).1.saturating_sub(2 * GAP + READOUT_H) as i32
}

/// The doll panel's top-left corner in a window `win_w` × `win_h`.
fn origin((win_w, win_h): (u32, u32)) -> (i32, u32) {
    (
        win_w.saturating_sub(MARGIN + PANEL_W) as i32,
        win_h.saturating_sub(MARGIN + PANEL_H),
    )
}

/// The body part of the doll at framebuffer pixel `(x, y)` in a window
/// `win`, if there is one (a click there picks the target zone).
pub fn part_at(win: (u32, u32), (x, y): (i32, i32)) -> Option<BodyPart> {
    let (x0, y0) = origin(win);
    let (px, py) = (x - x0, y - y0 as i32);
    BodyPart::ALL.into_iter().find(|&part| {
        let (rx, ry, w, h) = part_rect(part);
        let (rx, ry) = (rx as i32, ry as i32);
        px >= rx && px < rx + w as i32 && py >= ry && py < ry + h as i32
    })
}

/// One piece of a [`doll`]: the part it is, where, and its picture.
pub type DollPiece = (Option<BodyPart>, Rect, Option<UiElement>);

/// A small body, its panel's corner at `(x0, y0)`, `scale` percent of its
/// usual size: `parts` in their colours, `target` with a white edge, drawn
/// beneath it as a piece of no part.
pub fn doll(
    (x0, y0): (i32, i32),
    scale: i32,
    parts: impl Iterator<Item = (BodyPart, theme::Rgba)>,
    target: Option<BodyPart>,
) -> Vec<DollPiece> {
    let placed = |part: BodyPart| {
        let (x, y, w, h) = part_rect(part);
        let [x, y, w, h] = [x, y, w, h].map(|n| n as i32 * scale / 100);
        Rect::new(x0 + x, y0 + y, w, h)
    };
    let solid = |rect: Rect, fill, cut| UiElement::Frame {
        rect,
        fill,
        edge: fill,
        cut,
        raised: false,
    };
    let edge = target.map(|part| {
        let rect = placed(part).inset(-2, -2);
        (None, rect, Some(solid(rect, theme::TEXT, ROUND + 2)))
    });
    let parts = parts.map(|(part, fill)| {
        let rect = placed(part);
        (Some(part), rect, Some(solid(rect, fill, ROUND)))
    });
    edge.into_iter().chain(parts).collect()
}

/// The doll, its readout and statuses for a window `win`, `target`
/// outlined.
pub fn health_doll(view: &HealthView, win: (u32, u32), target: BodyPart) -> Vec<UiElement> {
    let (x0, y0) = origin(win);
    let panel = Rect {
        x: x0,
        y: y0 as i32,
        w: PANEL_W,
        h: PANEL_H,
    };
    let mut out = vec![widgets::readout(panel)];
    let colours = view.parts.iter().map(|part| match view.stage {
        Stage::Dead => (part.part, (60, 60, 60, 255)),
        _ => (part.part, part_colour(part)),
    });
    let drawn = doll((x0, y0 as i32), 100, colours, Some(target));
    out.extend(drawn.into_iter().flat_map(|(_, _, picture)| picture));
    // The readout above the doll, its right edge on the doll's.
    out.push(UiElement::TextBlock {
        anchor: Anchor::BottomRight,
        x: x0 + PANEL_W as i32,
        y: y0.saturating_sub(GAP),
        lines: vec![Rich::from("Health ").ink(
            share_ink(health_percent(view).into()),
            &format!("{}%", health_percent(view)),
        )],
        size: TEXT_SIZE,
    });
    // What is wrong, to the doll's left, level with its feet.
    if !view.statuses.is_empty() {
        out.push(UiElement::TextBlock {
            anchor: Anchor::BottomRight,
            x: x0 - GAP as i32,
            y: y0 + PANEL_H,
            lines: view
                .statuses
                .iter()
                .map(|s| Rich::inked(status_word(*s, view), status_ink(*s)))
                .collect(),
            size: TEXT_SIZE,
        });
    }
    out
}

/// The terminal's one line: health, then what is wrong.
pub fn health_line(view: &HealthView) -> String {
    let mut line = format!("Health {}%", health_percent(view));
    for status in &view.statuses {
        line.push_str(" | ");
        line.push_str(&status_word(*status, view));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(damage: [u32; 6], statuses: Vec<HealthStatus>) -> HealthView {
        HealthView {
            health: 10000 - damage.iter().sum::<u32>() as i32,
            max: 10000,
            stage: Stage::Fine,
            parts: BodyPart::ALL
                .iter()
                .zip(damage)
                .map(|(&part, damage)| PartHealth {
                    part,
                    damage,
                    max_damage: 5000,
                })
                .collect(),
            statuses,
            tank_permille: Some(760),
        }
    }

    #[test]
    fn parts_go_from_green_to_red_then_grey() {
        let colours: Vec<_> = [0, 1000, 2000, 3000, 4500, 5000]
            .into_iter()
            .map(|damage| {
                part_colour(&PartHealth {
                    part: BodyPart::Chest,
                    damage,
                    max_damage: 5000,
                })
            })
            .collect();
        let mut distinct = colours.clone();
        distinct.dedup();
        assert_eq!(distinct.len(), 6, "{colours:?}");
        assert_eq!(colours[0], (70, 190, 90, 255));
        assert_eq!(colours[5], (110, 110, 110, 255));
    }

    #[test]
    fn the_doll_sits_in_the_bottom_right_corner_with_every_part() {
        let elements = health_doll(&view([0; 6], vec![]), (800, 600), BodyPart::Chest);
        let UiElement::Frame { rect, .. } = elements[0] else {
            panic!("the panel first");
        };
        assert_eq!((rect.right(), rect.bottom()), (788, 588));
        let parts = elements[1..]
            .iter()
            .filter(|e| matches!(e, UiElement::Frame { .. }))
            .count();
        assert_eq!(parts, 7, "six parts and the target's outline");
    }

    #[test]
    fn a_click_on_a_part_finds_it_and_the_target_is_outlined() {
        let win = (800, 600);
        let (x0, y0) = origin(win);
        for part in BodyPart::ALL {
            let (x, y, w, h) = part_rect(part);
            let centre = (x0 + (x + w / 2) as i32, (y0 + y + h / 2) as i32);
            assert_eq!(part_at(win, centre), Some(part));
        }
        assert_eq!(part_at(win, (x0, y0 as i32)), None, "the panel's corner");
        assert_eq!(part_at(win, (5, 5)), None);
        let elements = health_doll(&view([0; 6], vec![]), win, BodyPart::LeftLeg);
        let UiElement::Frame { rect, fill, .. } = elements[1] else {
            panic!("the outline after the panel");
        };
        let (lx, ly, lw, lh) = part_rect(BodyPart::LeftLeg);
        assert_eq!(
            rect,
            Rect {
                x: x0 + lx as i32 - 2,
                y: (y0 + ly) as i32 - 2,
                w: lw + 4,
                h: lh + 4
            }
        );
        assert_eq!(fill, theme::TEXT);
    }

    #[test]
    fn statuses_read_as_words_and_the_line_lists_them() {
        let v = view(
            [2000, 0, 0, 0, 0, 0],
            vec![HealthStatus::NoBreath, HealthStatus::Internals],
        );
        assert_eq!(health_line(&v), "Health 80% | NO AIR | INTERNALS 76%");
        let blocks = health_doll(&v, (800, 600), BodyPart::Chest)
            .into_iter()
            .filter_map(|e| match e {
                UiElement::TextBlock { lines, .. } => Some(lines),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            blocks,
            vec![
                vec!["Health 80%".to_string()],
                vec!["NO AIR".into(), "INTERNALS 76%".into()]
            ]
        );
        let doll = health_doll(&v, (800, 600), BodyPart::Chest);
        let said: Vec<_> = doll.iter().flat_map(UiElement::inked).collect();
        let want = [
            (Ink::Good, "80%"),
            (Ink::Bad, "NO AIR"),
            (Ink::Air, "INTERNALS 76%"),
        ];
        assert_eq!(said, want);
        let quiet = health_doll(&view([0; 6], vec![]), (800, 600), BodyPart::Chest);
        let blocks = quiet
            .iter()
            .filter(|e| matches!(e, UiElement::TextBlock { .. }));
        assert_eq!(blocks.count(), 1, "no status block when all is well");
    }
}
