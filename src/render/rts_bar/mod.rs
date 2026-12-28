//! The free camera's bar along the bottom of the window: its buttons in
//! named groups by what they are about ([`groups`]), and above them a card
//! for each of the player's people ([`card`]). The places to look at are a
//! row of their own at the top of the window. Rows wrap when the window is
//! too narrow, a group whole. Laid out, drawn and hit-tested here from a
//! [`BarModel`]; what a click does is the window game's.

use crate::game::grid::GridId;
use crate::game::view::MoodBand;
use crate::render::snapshot::SpriteId;
use crate::render::ui::widgets::{self, label, Look};
use crate::render::ui::{filled, theme, Align, Rect, UiElement, PRODUCTION_TAB};

mod card;
pub use card::health_color;
use card::{card, card_width, mood_strip, CARD_H};

/// Space to the window's edges and between rows.
const MARGIN: i32 = theme::SCREEN_MARGIN;
/// Space between two buttons of a row, and between two rows.
const GAP: i32 = theme::GAP;
/// Space between two groups in one row.
const APART: i32 = 18;
/// How tall each button is, and the name of its group over it.
const HEIGHT: i32 = 38;
const NAME_H: i32 = 17;
/// The strip behind the buttons.
const BACKING: theme::Rgba = (13, 15, 23, 200);
/// Where the row of places begins, under the badge at the top, and how tall
/// it is.
const PLACES_TOP: i32 = 52;
const PLACE_H: i32 = 30;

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
    /// A crew card, by `PersistId`.
    Crew(u64),
    /// The mood along the bottom of a crew card, by `PersistId`: shows what
    /// is on their mind.
    Mood(u64),
    Grid(GridId),
    /// Opens or closes the crew panel (K).
    Skills,
    /// Opens or closes everyone's hours.
    Schedule,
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
    /// Opens the trade window (J), with a trader docked.
    Trade,
}

/// What is wrong with someone, the worst first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trouble {
    Down,
    Bleeding,
    Breakdown,
}

/// One of the player's people on the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrewChip {
    /// Their `PersistId`.
    pub id: u64,
    pub name: String,
    /// The picture that stands for their job.
    pub job: Option<SpriteId>,
    /// Their health, 0 to 100.
    pub health: u8,
    pub trouble: Option<Trouble>,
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
    /// Whether the crew panel is open, at someone or at everyone's hours
    /// (its button lit).
    pub skills_open: bool,
    pub schedule_open: bool,
    /// Whether the resource readout's menu is open (its button lit).
    pub resources_open: bool,
    /// Whether the alarm is on (its button red).
    pub alarm: bool,
    /// Whether the grid in view is a ship not launched yet.
    pub ship: bool,
    /// Whether a trader is docked.
    pub trader: bool,
}

/// One button: what it is, its text and key, and its look.
struct Item {
    button: BarButton,
    text: String,
    key: &'static str,
    look: Look,
}

impl Item {
    fn new(button: BarButton, text: &str, key: &'static str, look: Look) -> Self {
        Self {
            button,
            text: text.to_string(),
            key,
            look,
        }
    }

    fn width(&self) -> i32 {
        match self.key {
            "" => widgets::button_width(&self.text),
            key => widgets::key_button_width(&self.text, key),
        }
    }
}

/// The buttons in groups, by what they are about. Every one is always there,
/// so none moves: what can't be used now is dim.
fn groups(model: &BarModel) -> [(&'static str, Vec<Item>); 4] {
    let tool = |t, text, key| {
        let look = Look::on(model.tool == Some(t));
        Item::new(BarButton::Tool(t), text, key, look)
    };
    let now = |there: bool| if there { Look::On } else { Look::Off };
    let (alarm, ringing) = match model.alarm {
        true => ("All clear", Look::Danger),
        false => ("Alarm", Look::Normal),
    };
    let (machines, comma) = PRODUCTION_TAB;
    use BarButton as B;
    [
        (
            "Build",
            vec![
                tool(BarTool::Build, "Build", "B"),
                tool(BarTool::Deconstruct, "Deconstruct", "V"),
                tool(BarTool::Cancel, "Cancel", "C"),
            ],
        ),
        (
            "Crew",
            vec![
                Item::new(B::Skills, "Crew", "K", Look::on(model.skills_open)),
                Item::new(B::Schedule, "Schedule", "", Look::on(model.schedule_open)),
            ],
        ),
        (
            "Station",
            vec![
                Item::new(
                    B::Resources,
                    "Resources",
                    "R",
                    Look::on(model.resources_open),
                ),
                Item::new(B::Production, machines, comma, Look::Normal),
                Item::new(B::Alarm, alarm, "U", ringing),
            ],
        ),
        (
            "Space",
            vec![
                Item::new(B::Map, "Map", "M", Look::Normal),
                Item::new(B::Trade, "Trade", "J", now(model.trader)),
                Item::new(B::Ship, "Ship", "", now(model.ship)),
            ],
        ),
    ]
}

/// A group's name, where it is written, and its buttons.
type PlacedGroup = (&'static str, Rect, Vec<(Item, Rect)>);

/// The groups with their places, in a window `win_w` by `win_h`: along the
/// bottom, on more rows upwards when they don't fit on one.
fn placed(model: &BarModel, win_w: u32, win_h: u32) -> Vec<PlacedGroup> {
    let right = win_w as i32 - MARGIN;
    let mut rows: Vec<Vec<(&'static str, Vec<Item>, i32)>> = vec![Vec::new()];
    let mut x = MARGIN;
    for (name, items) in groups(model) {
        let wide = items.iter().map(|i| i.width() + GAP).sum::<i32>() - GAP;
        if x > MARGIN && x + wide > right {
            rows.push(Vec::new());
            x = MARGIN;
        }
        x += wide + GAP + APART;
        rows.last_mut().expect("one").push((name, items, wide));
    }
    let mut out = Vec::new();
    let mut y = win_h as i32 - MARGIN - HEIGHT;
    for row in rows.into_iter().rev() {
        let mut x = MARGIN;
        for (name, items, wide) in row {
            let head = Rect::new(x, y - NAME_H, wide, NAME_H);
            let mut at = x;
            let put = items.into_iter().map(|item| {
                let r = Rect::new(at, y, item.width(), HEIGHT);
                at = r.right() + GAP;
                (item, r)
            });
            out.push((name, head, put.collect()));
            x += wide + GAP + APART;
        }
        y -= HEIGHT + NAME_H + GAP;
    }
    out
}

/// Every crew card's box, over the buttons.
fn cards(model: &BarModel, win_w: u32, win_h: u32) -> Vec<(&CrewChip, Rect)> {
    let right = win_w as i32 - MARGIN;
    let top = placed(model, win_w, win_h).iter().map(|g| g.1.y).min();
    let mut x = MARGIN;
    let mut row = 0;
    let mut out = Vec::new();
    for chip in &model.crew {
        let w = card_width(chip);
        if x > MARGIN && x + w > right {
            (x, row) = (MARGIN, row + 1);
        }
        out.push((chip, Rect::new(x, row, w, CARD_H)));
        x += w + GAP;
    }
    let bottom = top.unwrap_or(win_h as i32) - GAP;
    for (_, r) in &mut out {
        r.y = bottom - (row + 1 - r.y) * (CARD_H + GAP) + GAP;
    }
    out
}

/// Every place's tab, in the middle at the top; none with only one.
fn places(model: &BarModel, win_w: u32) -> Vec<(GridId, &str, bool, Rect)> {
    if model.grids.len() < 2 {
        return Vec::new();
    }
    let width = |name: &str| widgets::button_width(name);
    let all = model.grids.iter().map(|g| width(&g.1) + GAP).sum::<i32>() - GAP;
    // On more than one line if they need it.
    let most = (win_w as i32 / 2).max(200);
    let left = (win_w as i32 - all.min(most)) / 2;
    let (mut x, mut y) = (left, PLACES_TOP);
    let put = model.grids.iter().map(|(id, name, on)| {
        let w = width(name);
        if x > left && x + w > left + most {
            (x, y) = (left, y + PLACE_H + GAP);
        }
        let r = Rect::new(x, y, w, PLACE_H);
        x += w + GAP;
        (*id, name.as_str(), *on, r)
    });
    put.collect()
}

/// The bottom edge of the row of places, if there is one: what else sits
/// at the top of the window goes under it.
pub fn places_bottom(model: &BarModel, win_w: u32) -> Option<i32> {
    places(model, win_w).last().map(|p| p.3.bottom())
}

/// The top edge of the bar, in a window `win_w` by `win_h`: what sits
/// at the bottom of the window goes above it.
pub fn bar_top(model: &BarModel, win_w: u32, win_h: u32) -> u32 {
    let top = bar_rects(model, win_w, win_h).iter().map(|r| r.y).min();
    top.map_or(win_h, |y| y.max(0) as u32)
}

/// Every box along the bottom, in a window `win_w` by `win_h`.
pub fn bar_rects(model: &BarModel, win_w: u32, win_h: u32) -> Vec<Rect> {
    let groups = placed(model, win_w, win_h).into_iter();
    let groups = groups.map(|(_, head, _)| Rect {
        h: (NAME_H + HEIGHT) as u32,
        ..head
    });
    let cards = cards(model, win_w, win_h).into_iter().map(|c| c.1);
    groups.chain(cards).collect()
}

/// Every button with its box.
fn buttons(model: &BarModel, win_w: u32, win_h: u32) -> Vec<(BarButton, Rect)> {
    let groups = placed(model, win_w, win_h).into_iter().flat_map(|g| g.2);
    let groups = groups.map(|(item, r)| (item.button, r));
    let moods = cards(model, win_w, win_h).into_iter();
    let moods = moods.filter(|(c, _)| c.mood.is_some());
    let moods = moods.map(|(c, r)| (BarButton::Mood(c.id), mood_strip(r)));
    let crew = cards(model, win_w, win_h).into_iter();
    let crew = crew.map(|(c, r)| (BarButton::Crew(c.id), r));
    let places = places(model, win_w).into_iter();
    let places = places.map(|(id, _, _, r)| (BarButton::Grid(id), r));
    // The moods before the cards they are on.
    groups.chain(moods).chain(crew).chain(places).collect()
}

/// The button at pixel `(x, y)`, if one is there.
pub fn button_at(
    model: &BarModel,
    win_w: u32,
    win_h: u32,
    (x, y): (i32, i32),
) -> Option<BarButton> {
    let mut all = buttons(model, win_w, win_h).into_iter();
    all.find(|(_, r)| r.contains(x, y)).map(|(b, _)| b)
}

/// Where `button` is drawn, if it is on the bar.
pub fn button_rect(model: &BarModel, win_w: u32, win_h: u32, button: BarButton) -> Option<Rect> {
    let mut all = buttons(model, win_w, win_h).into_iter();
    all.find(|(b, _)| *b == button).map(|(_, r)| r)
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
    for (name, head, items) in placed(model, win_w, win_h) {
        let pad = GAP / 2;
        let wide = head.w as i32 + 2 * pad;
        let strip = Rect::new(head.x - pad, head.y - 1, wide, NAME_H + HEIGHT + pad + 1);
        out.push(filled(strip, BACKING));
        let (size, color) = (theme::HEADING, theme::TEXT_HEADING);
        let words = widgets::title_words(name);
        out.push(label(head.inset(2, 0), Align::Left, size, color, words));
        for (item, r) in items {
            let hovered = under == Some(item.button) && item.look != Look::Off;
            out.extend(match item.key {
                "" => widgets::button(r, &item.text, item.look, hovered),
                key => widgets::key_button(r, &item.text, key, item.look, hovered),
            });
        }
    }
    for (chip, r) in cards(model, win_w, win_h) {
        let on_mood = under == Some(BarButton::Mood(chip.id));
        let hovered = on_mood || under == Some(BarButton::Crew(chip.id));
        out.extend(card(chip, r, hovered, on_mood));
    }
    for (id, name, on, r) in places(model, win_w) {
        let hovered = under == Some(BarButton::Grid(id));
        out.extend(widgets::button(r, name, Look::on(on), hovered));
    }
    out
}

#[cfg(test)]
mod tests;
