//! The free camera's bar along the bottom of the window: tool buttons
//! (build, mass deconstruct, cancel), then a tab for each grid; above them
//! a chip for each of the player's people, with a dot for how they are;
//! above those, a pill for each alert ([`crate::game::view::Alert`]).
//! Each group starts a row of its own, wrapping when the window is too
//! narrow. Laid out, drawn and hit-tested here from a [`BarModel`]; what a
//! click does is the window game's.

use crate::game::grid::GridId;
use crate::game::view::{AlertKind, Condition};
use crate::render::ui::Rect;
use crate::render::ui::UiElement;

/// Space to the window's edges and between rows.
const MARGIN: u32 = 10;
/// Space between two buttons of a row, and between two groups.
const GAP: u32 = 4;
/// How tall each button is.
const HEIGHT: u32 = 24;
/// About how wide a character of the buttons' text is, and the padding
/// round it.
const CHAR_W: u32 = 8;
const PAD: u32 = 16;
/// The crew chips' dot, and the room left for it.
const DOT: u32 = 8;
const TEXT_SIZE: u32 = 1300;

/// A tool the bar picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarTool {
    /// Open the build palette.
    Build,
    /// Mass deconstruct a dragged rectangle.
    Deconstruct,
    /// Cancel the blueprints and sites in a dragged rectangle.
    Cancel,
}

/// Something on the bar a click lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarButton {
    Tool(BarTool),
    /// A crew chip, by `PersistId`.
    Crew(u64),
    Grid(GridId),
    /// An alert pill, by its place in [`BarModel::alerts`].
    Alert(usize),
    /// Opens or closes the skills panel (K).
    Skills,
    /// Opens or closes the resource readout's menu (R).
    Resources,
}

/// What the bar shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BarModel {
    /// The tool in hand, lit.
    pub tool: Option<BarTool>,
    /// `(PersistId, name, condition, selected)`.
    pub crew: Vec<(u64, String, Condition, bool)>,
    /// `(grid, name, in view)`.
    pub grids: Vec<(GridId, String, bool)>,
    pub alerts: Vec<AlertKind>,
    /// Whether the skills panel is open (its button lit).
    pub skills_open: bool,
    /// Whether the resource readout's menu is open (its button lit).
    pub resources_open: bool,
}

/// The text on an alert's pill.
pub fn alert_label(kind: AlertKind) -> &'static str {
    match kind {
        AlertKind::ReactorFault => "REACTOR FAULT",
        AlertKind::LowFuel => "LOW FUEL",
        AlertKind::Vacuum => "VACUUM",
        AlertKind::HighCo2 => "HIGH CO2",
        AlertKind::Hostiles => "HOSTILES",
        AlertKind::CrewDown => "CREW DOWN",
    }
}

fn tool_label(tool: BarTool) -> &'static str {
    match tool {
        BarTool::Build => "Build (B)",
        BarTool::Deconstruct => "Deconstruct",
        BarTool::Cancel => "Cancel",
    }
}

/// One button: what it is, its text, its fill and its dot colour.
struct Item {
    button: BarButton,
    text: String,
    fill: (u8, u8, u8, u8),
    dot: Option<(u8, u8, u8, u8)>,
}

const FILL: (u8, u8, u8, u8) = (24, 28, 40, 225);
const LIT: (u8, u8, u8, u8) = (54, 84, 150, 240);
const ALERT: (u8, u8, u8, u8) = (170, 50, 40, 240);

/// The colour of a crew chip's dot.
pub fn condition_color(condition: Condition) -> (u8, u8, u8, u8) {
    match condition {
        Condition::Well => (80, 200, 100, 255),
        Condition::Hurt => (230, 170, 40, 255),
        Condition::Down => (220, 60, 50, 255),
    }
}

/// The bar's groups, bottom row first: tools and grid tabs, crew, alerts.
fn groups(model: &BarModel) -> Vec<Vec<Item>> {
    let lit = |on: bool| if on { LIT } else { FILL };
    let tools = [BarTool::Build, BarTool::Deconstruct, BarTool::Cancel].map(|t| Item {
        button: BarButton::Tool(t),
        text: tool_label(t).to_string(),
        fill: lit(model.tool == Some(t)),
        dot: None,
    });
    let skills = Item {
        button: BarButton::Skills,
        text: "Skills (K)".to_string(),
        fill: lit(model.skills_open),
        dot: None,
    };
    let resources = Item {
        button: BarButton::Resources,
        text: "Resources (R)".to_string(),
        fill: lit(model.resources_open),
        dot: None,
    };
    let tabs = model.grids.iter().map(|(id, name, on)| Item {
        button: BarButton::Grid(*id),
        text: name.clone(),
        fill: lit(*on),
        dot: None,
    });
    let crew = model.crew.iter().map(|(id, name, condition, on)| Item {
        button: BarButton::Crew(*id),
        text: name.clone(),
        fill: lit(*on),
        dot: Some(condition_color(*condition)),
    });
    let alerts = model.alerts.iter().enumerate().map(|(i, &kind)| Item {
        button: BarButton::Alert(i),
        text: alert_label(kind).to_string(),
        fill: ALERT,
        dot: None,
    });
    vec![
        tools
            .into_iter()
            .chain([skills, resources])
            .chain(tabs)
            .collect(),
        crew.collect(),
        alerts.collect(),
    ]
}

fn width(item: &Item) -> u32 {
    let dot = if item.dot.is_some() { DOT + GAP } else { 0 };
    item.text.chars().count() as u32 * CHAR_W + PAD + dot
}

/// Every button with its box, in a window `win_w` by `win_h`: rows from
/// the bottom up, each group on rows of its own.
fn placed(model: &BarModel, win_w: u32, win_h: u32) -> Vec<(Item, Rect)> {
    let right = win_w.saturating_sub(MARGIN) as i32;
    let mut out = Vec::new();
    let mut bottom = win_h.saturating_sub(MARGIN) as i32;
    for group in groups(model) {
        if group.is_empty() {
            continue;
        }
        let mut x = MARGIN as i32;
        let mut y = bottom - HEIGHT as i32;
        for item in group {
            let w = width(&item);
            if x > MARGIN as i32 && x + w as i32 > right {
                x = MARGIN as i32;
                y -= (HEIGHT + GAP) as i32;
            }
            out.push((item, Rect { x, y, w, h: HEIGHT }));
            x += (w + GAP) as i32;
        }
        bottom = y - GAP as i32;
    }
    out
}

/// The top edge of the bar, in a window `win_w` by `win_h`: what sits
/// at the bottom of the window goes above it.
pub fn bar_top(model: &BarModel, win_w: u32, win_h: u32) -> u32 {
    let top = placed(model, win_w, win_h).iter().map(|(_, r)| r.y).min();
    top.map_or(win_h, |y| y.max(0) as u32)
}

/// The button at pixel `(x, y)`, if one is there.
pub fn button_at(
    model: &BarModel,
    win_w: u32,
    win_h: u32,
    (x, y): (i32, i32),
) -> Option<BarButton> {
    let mut all = placed(model, win_w, win_h).into_iter();
    all.find(|(_, r)| r.contains(x, y))
        .map(|(item, _)| item.button)
}

/// Where `button` is drawn, if it is on the bar.
pub fn button_rect(model: &BarModel, win_w: u32, win_h: u32, button: BarButton) -> Option<Rect> {
    let mut all = placed(model, win_w, win_h).into_iter();
    all.find(|(item, _)| item.button == button).map(|(_, r)| r)
}

/// The bar drawn, the button under `cursor` brighter.
pub fn bar_elements(
    model: &BarModel,
    win_w: u32,
    win_h: u32,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let under = cursor.and_then(|at| button_at(model, win_w, win_h, at));
    let mut out = Vec::new();
    for (item, r) in placed(model, win_w, win_h) {
        let fill = if under == Some(item.button) {
            let (r, g, b, a) = item.fill;
            (
                r.saturating_add(34),
                g.saturating_add(36),
                b.saturating_add(46),
                a,
            )
        } else {
            item.fill
        };
        out.push(UiElement::Panel {
            x: r.x,
            y: r.y.max(0) as u32,
            w: r.w,
            h: r.h,
            fill,
        });
        let mut text_x = r.x + (PAD / 2) as i32;
        if let Some(color) = item.dot {
            out.push(UiElement::Panel {
                x: text_x,
                y: (r.y + ((HEIGHT - DOT) / 2) as i32).max(0) as u32,
                w: DOT,
                h: DOT,
                fill: color,
            });
            text_x += (DOT + GAP) as i32;
        }
        out.push(UiElement::Text {
            x: text_x,
            y: (r.y + 4).max(0) as u32,
            size: TEXT_SIZE,
            color: (230, 235, 255, 255),
            text: item.text,
        });
    }
    out
}

#[cfg(test)]
mod tests;
