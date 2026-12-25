//! The free camera's bar along the bottom of the window: tool buttons
//! (build, mass deconstruct, cancel), then a tab for each grid; above them
//! a chip for each of the player's people, with a dot for how they are;
//! above those, a pill for each alert ([`crate::game::view::Alert`]).
//! Each group starts a row of its own, wrapping when the window is too
//! narrow. Laid out, drawn and hit-tested here from a [`BarModel`]; what a
//! click does is the window game's.

use crate::game::grid::GridId;
use crate::game::view::{AlertKind, Condition};
use crate::render::ui::widgets::{self, boxed, label, Look};
use crate::render::ui::{theme, Align, Rect, UiElement};

/// Space to the window's edges and between rows.
const MARGIN: u32 = theme::SCREEN_MARGIN as u32;
/// Space between two buttons of a row, and between two rows.
const GAP: u32 = theme::GAP as u32;
/// Space between two kinds of button in one row.
const APART: i32 = 18;
/// How tall each button is.
const HEIGHT: u32 = 38;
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
    Grid(GridId),
    /// An alert pill, by its place in [`BarModel::alerts`].
    Alert(usize),
    /// Opens or closes the skills panel (K).
    Skills,
    /// Opens or closes the resource readout's menu (R).
    Resources,
    /// Opens the system map (M).
    Map,
    /// Raises the alarm, or calls it off (U).
    Alarm,
    /// Opens the window of the ship being built in view.
    Ship,
    /// Opens the trade window (J); there with a trader docked.
    Trade,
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
    /// Whether the alarm is on (its button red).
    pub alarm: bool,
    /// Whether the grid in view is a ship not launched yet.
    pub ship: bool,
    /// Whether a trader is docked.
    pub trader: bool,
}

/// The text on an alert's pill.
pub fn alert_label(kind: AlertKind) -> &'static str {
    match kind {
        AlertKind::Fire => "FIRE",
        AlertKind::ReactorFault => "REACTOR FAULT",
        AlertKind::LowFuel => "LOW FUEL",
        AlertKind::Vacuum => "VACUUM",
        AlertKind::LowOxygen => "LOW OXYGEN",
        AlertKind::HighCo2 => "HIGH CO2",
        AlertKind::LowFood => "LOW FOOD",
        AlertKind::Hunger => "HUNGER",
        AlertKind::Hostiles => "HOSTILES",
        AlertKind::RaidComing => "RAID COMING",
        AlertKind::CrewDown => "CREW DOWN",
    }
}

/// How an alert's pill looks: red for what kills now, amber for what will
/// if nobody sees to it.
pub fn alert_look(kind: AlertKind) -> Look {
    match kind {
        AlertKind::Fire
        | AlertKind::ReactorFault
        | AlertKind::Vacuum
        | AlertKind::LowOxygen
        | AlertKind::Hunger
        | AlertKind::Hostiles
        | AlertKind::CrewDown => Look::Danger,
        AlertKind::RaidComing | AlertKind::LowFuel | AlertKind::HighCo2 | AlertKind::LowFood => {
            Look::Caution
        }
    }
}

/// A tool's name and its key.
fn tool_label(tool: BarTool) -> (&'static str, &'static str) {
    match tool {
        BarTool::Build => ("Build", "B"),
        BarTool::Deconstruct => ("Deconstruct", "V"),
        BarTool::Cancel => ("Cancel", "C"),
    }
}

/// One button: what it is, its text and key, its look and its dot colour.
struct Item {
    button: BarButton,
    text: String,
    key: &'static str,
    look: Look,
    dot: Option<theme::Rgba>,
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

/// The bar's groups, bottom row first: tools and grid tabs, crew, alerts.
fn groups(model: &BarModel) -> Vec<Vec<Item>> {
    let tools = [BarTool::Build, BarTool::Deconstruct, BarTool::Cancel].map(|t| {
        let (text, key) = tool_label(t);
        let look = Look::on(model.tool == Some(t));
        Item::new(BarButton::Tool(t), text, look).key(key)
    });
    let mut skills = Item::new(BarButton::Skills, "Skills", Look::on(model.skills_open)).key("K");
    skills.apart = true;
    let open = Look::on(model.resources_open);
    let resources = Item::new(BarButton::Resources, "Resources", open).key("R");
    let map = Item::new(BarButton::Map, "Map", Look::Normal).key("M");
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
    let crew = model.crew.iter().map(|(id, name, condition, on)| Item {
        dot: Some(condition_color(*condition)),
        ..Item::new(BarButton::Crew(*id), name, Look::on(*on))
    });
    let alerts = model.alerts.iter().enumerate();
    let alerts = alerts
        .map(|(i, &kind)| Item::new(BarButton::Alert(i), alert_label(kind), alert_look(kind)));
    vec![
        tools
            .into_iter()
            .chain([skills, resources, map, alarm])
            .chain(trade)
            .chain(ship)
            .chain(tabs)
            .collect(),
        crew.collect(),
        alerts.collect(),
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
        let hovered = under == Some(item.button);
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
        // Someone hurt or down has the line round their chip say so too.
        let edge = if dot == theme::GOOD { edge } else { dot };
        out.push(boxed(r, fill, edge));
        let inner = r.inset(12, 0);
        let across = DOT as i32;
        let round = Rect::new(inner.x, inner.centre().1 - across / 2, across, across);
        out.push(UiElement::Frame {
            rect: round,
            fill: dot,
            edge: dot,
            cut: DOT / 2,
            raised: false,
        });
        let words = Rect::new(
            round.right() + 8,
            r.y,
            inner.right() - round.right() - 8,
            r.h as i32,
        );
        out.push(label(words, Align::Left, theme::BODY, color, item.text));
    }
    out
}

#[cfg(test)]
mod tests;
