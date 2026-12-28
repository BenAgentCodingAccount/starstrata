//! The free camera's bar along the bottom of the window: tool buttons
//! (build, mass deconstruct, cancel), then a tab for each grid; above them
//! a chip for each of the player's people, with a dot for how they are.
//! Each group starts a row of its own, wrapping when the window is too
//! narrow. Laid out, drawn and hit-tested here from a [`BarModel`]; what a
//! click does is the window game's.

use crate::game::grid::GridId;
use crate::game::view::{Condition, MoodBand};
use crate::render::ui::widgets::{self, label, Look};
use crate::render::ui::{
    filled, mood_color, theme, Align, Rect, UiElement, PRODUCTION_TAB, SKILLS_TAB,
};

/// Space to the window's edges and between rows.
const MARGIN: u32 = theme::SCREEN_MARGIN as u32;
/// Space between two buttons of a row, and between two rows.
const GAP: u32 = theme::GAP as u32;
/// Space between two kinds of button in one row.
const APART: i32 = 18;
/// How tall each button is.
const HEIGHT: u32 = 38;
/// The strip behind the buttons.
const BACKING: theme::Rgba = (13, 15, 23, 170);
/// The crew chips' dot.
const DOT: u32 = 10;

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
    /// The mood along the bottom of a crew chip, by `PersistId`: shows what
    /// is on their mind.
    Mood(u64),
    Grid(GridId),
    /// Opens or closes the skills panel (K).
    Skills,
    /// Opens or closes the resource readout's menu (R).
    Resources,
    /// Opens the system map (M).
    Map,
    /// Opens the list of production machines (comma).
    Production,
    /// Raises the alarm, or calls it off (U).
    Alarm,
    /// Opens the window of the ship being built in view.
    Ship,
    /// Opens the trade window (J); there with a trader docked.
    Trade,
}

/// One of the player's people on the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrewChip {
    /// Their `PersistId`.
    pub id: u64,
    pub name: String,
    pub condition: Condition,
    pub selected: bool,
    /// Their mood, 0 to 100, and how good that is.
    pub mood: Option<(u8, MoodBand)>,
}

/// What the bar shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BarModel {
    /// The tool in hand, lit.
    pub tool: Option<BarTool>,
    pub crew: Vec<CrewChip>,
    /// `(grid, name, in view)`.
    pub grids: Vec<(GridId, String, bool)>,
    /// Whether the skills panel is open (its button lit).
    pub skills_open: bool,
    /// Whether the resource readout's menu is open (its button lit).
    pub resources_open: bool,
    /// Whether the alarm is on (its button red).
    pub alarm: bool,
    /// Whether the grid in view is a ship not launched yet.
    pub ship: bool,
    /// Whether a trader is docked.
    pub trader: bool,
}

/// A tool's name and its key.
fn tool_label(tool: BarTool) -> (&'static str, &'static str) {
    match tool {
        BarTool::Build => ("Build", "B"),
        BarTool::Deconstruct => ("Deconstruct", "V"),
        BarTool::Cancel => ("Cancel", "C"),
    }
}

/// One button: what it is, its text and key, its look and how whose it is
/// stands, for its dot.
struct Item {
    button: BarButton,
    text: String,
    key: &'static str,
    look: Look,
    dot: Option<Condition>,
    /// A crew chip's mood, and whose.
    mood: Option<(u64, u8, MoodBand)>,
    /// Starts a new kind of button, a little apart from the last.
    apart: bool,
}

impl Item {
    fn new(button: BarButton, text: impl Into<String>, look: Look) -> Self {
        Self {
            button,
            text: text.into(),
            key: "",
            look,
            dot: None,
            mood: None,
            apart: false,
        }
    }

    fn key(self, key: &'static str) -> Self {
        Self { key, ..self }
    }
}

/// The colour of a crew chip's dot.
pub fn condition_color(condition: Condition) -> theme::Rgba {
    match condition {
        Condition::Well => theme::GOOD,
        Condition::Hurt => theme::WARN,
        Condition::Down => theme::BAD,
    }
}

/// The bar's groups, bottom row first: tools and grid tabs, crew.
fn groups(model: &BarModel) -> Vec<Vec<Item>> {
    let tools = [BarTool::Build, BarTool::Deconstruct, BarTool::Cancel].map(|t| {
        let (text, key) = tool_label(t);
        let look = Look::on(model.tool == Some(t));
        Item::new(BarButton::Tool(t), text, look).key(key)
    });
    let mut skills = Item::new(BarButton::Skills, SKILLS_TAB, Look::on(model.skills_open)).key("K");
    skills.apart = true;
    let open = Look::on(model.resources_open);
    let resources = Item::new(BarButton::Resources, "Resources", open).key("R");
    let map = Item::new(BarButton::Map, "Map", Look::Normal).key("M");
    let (text, key) = PRODUCTION_TAB;
    let machines = Item::new(BarButton::Production, text, Look::Normal).key(key);
    let (text, look) = match model.alarm {
        true => ("All clear", Look::Danger),
        false => ("Alarm", Look::Normal),
    };
    let alarm = Item::new(BarButton::Alarm, text, look).key("U");
    let trade = Item::new(BarButton::Trade, "Trade", Look::On).key("J");
    let trade = model.trader.then_some(trade);
    let ship = Item::new(BarButton::Ship, "Launch ship", Look::On);
    let ship = model.ship.then_some(ship);
    let tabs = model
        .grids
        .iter()
        .enumerate()
        .map(|(i, (id, name, on))| Item {
            apart: i == 0,
            ..Item::new(BarButton::Grid(*id), name, Look::on(*on))
        });
    let crew = model.crew.iter().map(|c| Item {
        dot: Some(c.condition),
        mood: c.mood.map(|(points, band)| (c.id, points, band)),
        ..Item::new(BarButton::Crew(c.id), &c.name, Look::on(c.selected))
    });
    vec![
        tools
            .into_iter()
            .chain([skills, resources, machines, map, alarm])
            .chain(trade)
            .chain(ship)
            .chain(tabs)
            .collect(),
        crew.collect(),
    ]
}

fn width(item: &Item) -> u32 {
    let text = match (item.key, item.dot) {
        ("", None) => widgets::button_width(&item.text),
        ("", Some(_)) => widgets::button_width(&item.text) + (DOT + 8) as i32,
        (key, _) => widgets::key_button_width(&item.text, key),
    };
    text as u32
}

/// Where the mood on a crew chip in `r` takes clicks: along its bottom.
fn mood_strip(r: Rect) -> Rect {
    Rect::new(r.x, r.bottom() - 11, r.w as i32, 11)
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
            if item.apart && x > MARGIN as i32 {
                x += APART;
            }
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

/// What the buttons stand on: a see-through strip behind each row, no wider
/// than the row, and a hairline between two kinds of button.
fn backing(placed: &[(Item, Rect)]) -> Vec<UiElement> {
    // Two rows' strips meet and never overlap.
    let pad = GAP as i32 / 2;
    let mut out = Vec::new();
    for row in placed.chunk_by(|a, b| a.1.y == b.1.y) {
        let (first, last) = (row[0].1, row[row.len() - 1].1);
        let wide = last.right() - first.x + 2 * pad;
        let high = HEIGHT as i32 + 2 * pad;
        let strip = Rect::new(first.x - pad, first.y - pad, wide, high);
        out.push(filled(strip, BACKING));
        let apart = row.iter().skip(1).filter(|(item, _)| item.apart);
        out.extend(apart.map(|(_, r)| {
            let x = r.x - (APART + GAP as i32) / 2;
            filled(Rect::new(x, r.y + 6, 1, HEIGHT as i32 - 12), theme::EDGE)
        }));
    }
    out
}

/// Every button's box, in a window `win_w` by `win_h`.
pub fn bar_rects(model: &BarModel, win_w: u32, win_h: u32) -> Vec<Rect> {
    let all = placed(model, win_w, win_h).into_iter();
    all.map(|(_, r)| r).collect()
}

/// The button at pixel `(x, y)`, if one is there.
pub fn button_at(
    model: &BarModel,
    win_w: u32,
    win_h: u32,
    (x, y): (i32, i32),
) -> Option<BarButton> {
    let mut all = placed(model, win_w, win_h).into_iter();
    let (item, r) = all.find(|(_, r)| r.contains(x, y))?;
    let mood = item.mood.filter(|_| mood_strip(r).contains(x, y));
    Some(mood.map_or(item.button, |(id, ..)| BarButton::Mood(id)))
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
    let placed = placed(model, win_w, win_h);
    let mut out = backing(&placed);
    for (item, r) in placed {
        let on_mood = item
            .mood
            .is_some_and(|m| under == Some(BarButton::Mood(m.0)));
        let hovered = under == Some(item.button) || on_mood;
        if !item.key.is_empty() {
            let button = widgets::key_button(r, &item.text, item.key, item.look, hovered);
            out.extend(button);
            continue;
        }
        let Some(dot) = item.dot else {
            out.extend(widgets::button(r, &item.text, item.look, hovered));
            continue;
        };
        let (fill, edge, color) = item.look.colors(hovered);
        let (how, dot) = (dot, condition_color(dot));
        // Someone hurt or down has the line round their chip say so too.
        let edge = if dot == theme::GOOD { edge } else { dot };
        out.push(widgets::plate(r, fill, edge));
        out.extend((item.look == Look::On).then(|| widgets::on_bar(r, theme::CUT)));
        let inner = r.inset(12, 0);
        let across = DOT as i32;
        let round = Rect::new(inner.x, inner.centre().1 - across / 2, across, across);
        // Its shape says it too: round, a triangle, a square.
        out.push(match how {
            Condition::Hurt => {
                let around = round.inset(-4, -4);
                label(around, Align::Centre, theme::BODY, dot, "▲")
            }
            _ => UiElement::Frame {
                rect: round,
                fill: dot,
                edge: dot,
                cut: if how == Condition::Well { DOT / 2 } else { 0 },
                raised: false,
            },
        });
        let words = Rect::new(
            round.right() + 8,
            r.y,
            inner.right() - round.right() - 8,
            r.h as i32,
        );
        out.push(label(words, Align::Left, theme::BODY, color, item.text));
        if let Some((_, points, band)) = item.mood {
            // Thicker under the mouse: it is a button of its own.
            let (up, thick) = if on_mood { (10, 8) } else { (8, 5) };
            let strip = Rect::new(inner.x, r.bottom() - up, inner.w as i32, thick);
            let done = (u64::from(points), 100);
            out.extend(widgets::bar(strip, done, mood_color(band)));
        }
    }
    out
}

#[cfg(test)]
mod tests;
