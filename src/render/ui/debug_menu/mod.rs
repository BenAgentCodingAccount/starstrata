//! The debug menu (F1): every debug view and action of the window in one
//! clickable list, each with a plain name, a line on what it does, whether
//! it is on, and the key that does the same. Laid out, drawn and
//! hit-tested here; what a click does is the window game's
//! (`src/app/graphics/debug_menu/`). A new debug tool is a new
//! [`DebugTool`].

use super::widgets::{self, boxed, heading, label, titled_window, Look};
use super::{theme, Align, Rect, UiElement};

/// The menu's width.
pub const DEBUG_MENU_W: u32 = 560;
/// Where it starts: under the badges in the top-right corner.
const TOP: i32 = 140;
const PAD: i32 = theme::PAD;
const HEADING_H: i32 = 32;
/// How tall a row is at least and at most, the space under it included:
/// less where the window is short.
const ROW_H: (i32, i32) = (42, 54);

/// Something the debug menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugTool {
    Readout,
    CrewPaths,
    Pressure,
    Temperature,
    Subfloor,
    Lighting,
    NextGrid,
    Hurt,
    Heal,
    Raiders,
    RaidShip,
    Meteoroids,
    Fire,
}

/// A row's words: its name, what it does, and its shortcut key.
pub struct DebugText {
    pub name: &'static str,
    pub about: &'static str,
    pub key: &'static str,
}

impl DebugTool {
    /// The views, which are on or off.
    pub const VIEWS: [DebugTool; 6] = [
        DebugTool::Readout,
        DebugTool::CrewPaths,
        DebugTool::Pressure,
        DebugTool::Temperature,
        DebugTool::Subfloor,
        DebugTool::Lighting,
    ];

    /// The actions, which change the game once a click.
    pub const ACTIONS: [DebugTool; 7] = [
        DebugTool::NextGrid,
        DebugTool::Hurt,
        DebugTool::Heal,
        DebugTool::Raiders,
        DebugTool::RaidShip,
        DebugTool::Meteoroids,
        DebugTool::Fire,
    ];

    /// What its row says.
    pub fn text(self) -> DebugText {
        let (name, about, key) = match self {
            Self::Readout => (
                "Debug readout",
                "Text with position, power networks and air; fuller tooltips",
                "F3",
            ),
            Self::CrewPaths => (
                "Crew paths",
                "Dots along the route each crew member is walking",
                "F4",
            ),
            Self::Pressure => (
                "Air pressure overlay",
                "Tints tiles: blue is normal, red is thin, dark is vacuum",
                "F5",
            ),
            Self::Temperature => (
                "Air temperature overlay",
                "Tints tiles: blue is cold, green is comfortable, red is hot",
                "F5 twice",
            ),
            Self::Subfloor => (
                "Cables under floors",
                "Shows the cables laid under every floor",
                "F2",
            ),
            Self::Lighting => (
                "Lighting and line of sight",
                "Off: everything is fully lit and nothing is hidden",
                "F6",
            ),
            Self::NextGrid => (
                "Move to the next ship or station",
                "Puts the person you possess aboard the next one",
                "F7",
            ),
            Self::Hurt => (
                "Hurt yourself",
                "10 brute damage to a random part of who you possess",
                "F8",
            ),
            Self::Heal => (
                "Heal yourself",
                "Heals the person you possess completely",
                "F9",
            ),
            Self::Raiders => (
                "Spawn raiders",
                "Three armed raiders arrive 8 to 14 tiles from your people",
                "F10",
            ),
            Self::RaidShip => (
                "Send a raider ship",
                "Four raiders come to dock, or drift over in suits",
                "F12",
            ),
            Self::Meteoroids => (
                "Send micrometeoroids",
                "One to three stones hit the station in 20 seconds",
                "",
            ),
            Self::Fire => (
                "Start a fire",
                "A burning box ahead of who you possess, or your first crew",
                "Ins",
            ),
        };
        DebugText { name, about, key }
    }

    /// Whether it acts on the possessed person, and so needs one.
    pub fn needs_body(self) -> bool {
        matches!(self, Self::NextGrid | Self::Hurt | Self::Heal)
    }
}

/// What the menu shows: which views are on, and whether someone is
/// possessed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DebugMenuView {
    pub on: Vec<DebugTool>,
    pub possessed: bool,
}

/// How tall a row is in a window `win_h` tall, and all of the menu.
fn heights(win_h: u32) -> (i32, i32) {
    let rows = (DebugTool::VIEWS.len() + DebugTool::ACTIONS.len()) as i32;
    let rest = theme::TITLE_H + 2 * HEADING_H + PAD;
    let room = win_h as i32 - 2 * theme::SCREEN_MARGIN - rest;
    let row = (room / rows).clamp(ROW_H.0, ROW_H.1);
    (row, rest + rows * row)
}

/// The menu's box in a window of `win`: down the right side, moved up in a
/// window too short for it.
pub fn debug_menu_rect((win_w, win_h): (u32, u32)) -> Rect {
    let h = heights(win_h).1;
    let margin = theme::SCREEN_MARGIN;
    Rect {
        x: (win_w as i32 - DEBUG_MENU_W as i32 - margin).max(0),
        y: TOP.min(win_h as i32 - margin - h).max(0),
        w: DEBUG_MENU_W,
        h: h as u32,
    }
}

/// The top of the two headings, and every row's box.
fn layout(win: (u32, u32)) -> ([i32; 2], Vec<(DebugTool, Rect)>) {
    let r = debug_menu_rect(win);
    let row_h = heights(win.1).0;
    let mut y = r.y + theme::TITLE_H;
    let mut headings = [0; 2];
    let mut rows = Vec::new();
    for (heading, tools) in headings
        .iter_mut()
        .zip([&DebugTool::VIEWS[..], &DebugTool::ACTIONS[..]])
    {
        *heading = y;
        y += HEADING_H;
        for &tool in tools {
            let rect = Rect {
                x: r.x + PAD,
                y,
                w: DEBUG_MENU_W - 2 * PAD as u32,
                h: row_h as u32 - 6,
            };
            rows.push((tool, rect));
            y += row_h;
        }
    }
    (headings, rows)
}

/// Every row's box, top to bottom.
pub fn debug_menu_rows(win: (u32, u32)) -> Vec<(DebugTool, Rect)> {
    layout(win).1
}

/// The row at framebuffer pixel `(x, y)`.
pub fn debug_tool_at(win: (u32, u32), (x, y): (i32, i32)) -> Option<DebugTool> {
    let mut rows = debug_menu_rows(win).into_iter();
    rows.find(|(_, r)| r.contains(x, y)).map(|(tool, _)| tool)
}

/// The menu drawn, the row under `cursor` brighter.
pub fn debug_menu_elements(
    view: &DebugMenuView,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let r = debug_menu_rect(win);
    let (headings, rows) = layout(win);
    let mut out = titled_window(r, crate::render::ui::Dept::None, "Debug menu", cursor);
    let inside = r.inset(PAD, 0);
    for (y, title) in headings
        .into_iter()
        .zip(["Views: click to switch", "Actions: click to do"])
    {
        let line = Rect::new(inside.x, y, inside.w as i32, HEADING_H);
        out.extend(heading(line, title));
    }
    let under = cursor.and_then(|at| debug_tool_at(win, at));
    for (tool, rect) in rows {
        out.extend(row(tool, rect, view, under == Some(tool)));
    }
    out
}

/// One tool's row in `r`.
fn row(tool: DebugTool, r: Rect, view: &DebugMenuView, hovered: bool) -> Vec<UiElement> {
    let text = tool.text();
    let on = view.on.contains(&tool);
    let usable = view.possessed || !tool.needs_body();
    let look = if usable { Look::on(on) } else { Look::Off };
    let (fill, edge, color) = look.colors(hovered && usable);
    let state = match (DebugTool::VIEWS.contains(&tool), on) {
        (true, true) => Some(("ON", theme::TEXT)),
        (true, false) => Some(("off", theme::TEXT_OFF)),
        (false, _) => None,
    };
    let (about, about_color) = match (usable, on) {
        (true, true) => (text.about, theme::TEXT),
        (true, false) => (text.about, theme::TEXT_DIM),
        (false, _) => ("Possess someone first (double-click them)", theme::TEXT_OFF),
    };
    let half = r.h as i32 / 2;
    let line = |y: i32| Rect::new(r.x + 12, r.y + y, r.w as i32 - 24, half - 1);
    let (upper, lower) = (line(2), line(half - 1));
    let small = theme::SMALL;
    let words = Rect {
        w: lower.w - widgets::text_width(text.key, small) as u32 - 10,
        ..lower
    };
    let mut out = vec![
        boxed(r, fill, edge),
        label(upper, Align::Left, theme::BODY, color, text.name),
        label(words, Align::Left, small, about_color, about),
        label(lower, Align::Right, small, about_color, text.key),
    ];
    if let Some((word, color)) = state {
        out.push(label(upper, Align::Right, small, color, word));
    }
    out
}

#[cfg(test)]
mod tests;
