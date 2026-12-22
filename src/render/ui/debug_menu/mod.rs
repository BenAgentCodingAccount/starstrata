//! The debug menu (F1): every debug view and action of the window in one
//! clickable list, each with a plain name, a line on what it does, whether
//! it is on, and the key that does the same. Laid out, drawn and
//! hit-tested here; what a click does is the window game's
//! (`src/app/graphics/debug_menu/`). A new debug tool is a new
//! [`DebugTool`].

use super::inventory::{Rect, MARGIN};
use super::{filled, line, UiElement};

/// The menu's width.
pub const DEBUG_MENU_W: u32 = 460;
/// Where it starts: under the badges in the top-right corner.
const TOP: i32 = 126;
const PAD: i32 = 12;
const TITLE_H: i32 = 32;
const HEADING_H: i32 = 22;
const ROW_H: i32 = 38;
const CHAR_W: i32 = 8;
const TEXT: (u8, u8, u8, u8) = (230, 235, 255, 255);
const DIM: (u8, u8, u8, u8) = (160, 170, 195, 255);
const OFF: (u8, u8, u8, u8) = (110, 118, 140, 255);
const ON: (u8, u8, u8, u8) = (110, 210, 130, 255);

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
    pub const ACTIONS: [DebugTool; 5] = [
        DebugTool::NextGrid,
        DebugTool::Hurt,
        DebugTool::Heal,
        DebugTool::Raiders,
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
            Self::Fire => (
                "Start a fire",
                "A burning box ahead of who you possess, or your first crew",
                "F11",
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

/// The menu's box in a window of `win`: down the right side, moved up in a
/// window too short for it.
pub fn debug_menu_rect((win_w, win_h): (u32, u32)) -> Rect {
    let rows = (DebugTool::VIEWS.len() + DebugTool::ACTIONS.len()) as i32;
    let h = TITLE_H + 2 * HEADING_H + rows * ROW_H + PAD;
    Rect {
        x: (win_w as i32 - DEBUG_MENU_W as i32 - MARGIN).max(0),
        y: TOP.min(win_h as i32 - h).max(0),
        w: DEBUG_MENU_W,
        h: h as u32,
    }
}

/// The top of the two headings, and every row's box.
fn layout(win: (u32, u32)) -> ([i32; 2], Vec<(DebugTool, Rect)>) {
    let r = debug_menu_rect(win);
    let mut y = r.y + TITLE_H;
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
                x: r.x + 4,
                y,
                w: DEBUG_MENU_W - 8,
                h: ROW_H as u32 - 2,
            };
            rows.push((tool, rect));
            y += ROW_H;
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
    let mut out = vec![
        filled(r, (18, 22, 34, 240)),
        line((r.x + PAD, r.y + 9), 1500, TEXT, "Debug menu  (F1 closes)"),
    ];
    for (y, title) in headings
        .into_iter()
        .zip(["Views: click to switch", "Actions: click to do"])
    {
        out.push(line((r.x + PAD, y + 4), 1200, DIM, title));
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
    let fill = match (on, hovered && usable) {
        (true, false) => (40, 62, 110, 240),
        (true, true) => (54, 84, 150, 240),
        (false, true) => (58, 64, 86, 240),
        (false, false) => (28, 32, 46, 240),
    };
    let (name_color, about_color) = if usable { (TEXT, DIM) } else { (OFF, OFF) };
    let state = match (DebugTool::VIEWS.contains(&tool), on) {
        (true, true) => Some(("ON", ON)),
        (true, false) => Some(("off", OFF)),
        (false, _) => None,
    };
    let right = |text: &str| r.right() - 8 - text.len() as i32 * CHAR_W;
    let about = if usable {
        text.about
    } else {
        "Possess someone first (double-click them)"
    };
    let mut out = vec![
        filled(r, fill),
        line((r.x + 8, r.y + 3), 1400, name_color, text.name),
        line((r.x + 8, r.y + 20), 1100, about_color, about),
        line((right(text.key), r.y + 20), 1100, DIM, text.key),
    ];
    if let Some((word, color)) = state {
        out.push(line((right(word), r.y + 3), 1300, color, word));
    }
    out
}

#[cfg(test)]
mod tests;
