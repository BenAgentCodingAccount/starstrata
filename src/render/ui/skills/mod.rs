//! The skills panel, the same with someone possessed and in the free
//! camera: one row per skill (its name, `level / 10`, a bar of ten
//! segments and what it does for them now), for one person. With several
//! selected, a row of their names along the top picks whose sheet shows.
//! Opened by its tab beside the inventory's (possessed), the free camera
//! bar's Skills button, or K.

use super::inventory::{tab_rect, Rect, MARGIN, TAB_H, TAB_W};
use super::UiElement;
use crate::game::defs::Work;
use crate::game::view::{SkillRow, SkillSheet};

/// The panel's width.
pub const PANEL_W: u32 = 330;
const PAD: i32 = 12;
const TITLE_H: i32 = 30;
const CHOOSER_H: i32 = 30;
const ROW_H: i32 = 48;
const SEGMENT_GAP: i32 = 3;
const CHAR_W: i32 = 8;
const TEXT: (u8, u8, u8, u8) = (230, 235, 255, 255);
const DIM: (u8, u8, u8, u8) = (160, 170, 195, 255);

/// What the panel shows: whose sheets it can show (`PersistId`, name), in
/// order, and the one it shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillsPanelView {
    pub people: Vec<(u64, String)>,
    pub sheet: Option<SkillSheet>,
}

impl SkillsPanelView {
    /// Whether the row of names shows: more than one to choose from.
    pub fn chooses(&self) -> bool {
        self.people.len() > 1
    }
}

/// The panel's box: at the right edge, halfway down.
pub fn panel_rect(view: &SkillsPanelView, (win_w, win_h): (u32, u32)) -> Rect {
    let rows = view.sheet.as_ref().map_or(1, |s| s.rows.len()) as i32;
    let chooser = if view.chooses() { CHOOSER_H } else { 0 };
    let h = TITLE_H + chooser + rows * ROW_H + PAD;
    Rect {
        x: win_w as i32 - PANEL_W as i32 - MARGIN,
        y: ((win_h as i32 - h) / 2).max(40),
        w: PANEL_W,
        h: h as u32,
    }
}

/// Where each name of the row along the top is, with several to choose
/// from; names that would not fit are left off.
pub fn chooser_rects(view: &SkillsPanelView, win: (u32, u32)) -> Vec<(u64, Rect)> {
    if !view.chooses() {
        return Vec::new();
    }
    let panel = panel_rect(view, win);
    let right = panel.x + PANEL_W as i32 - PAD;
    let mut x = panel.x + PAD;
    let mut out = Vec::new();
    for (id, name) in &view.people {
        let w = name.chars().count() as i32 * CHAR_W + 14;
        if x + w > right {
            break;
        }
        let rect = Rect {
            x,
            y: panel.y + TITLE_H,
            w: w as u32,
            h: (CHOOSER_H - 6) as u32,
        };
        out.push((*id, rect));
        x += w + 4;
    }
    out
}

/// The person whose name is at framebuffer pixel `at`, in the row along
/// the top.
pub fn chooser_at(view: &SkillsPanelView, win: (u32, u32), (x, y): (i32, i32)) -> Option<u64> {
    let names = chooser_rects(view, win).into_iter();
    names
        .into_iter()
        .find(|(_, r)| r.contains(x, y))
        .map(|(id, _)| id)
}

/// What a row's skill does for them now, in a few words.
pub fn effect_text(row: &SkillRow) -> String {
    let better = i64::from(row.rate_pct) - 100;
    match row.work {
        Work::Shooting => format!("{better:+}% aim"),
        Work::Surgery => format!("{better:+}% surgery odds"),
        _ => format!(
            "{better:+}% speed, {}.{}% fail",
            row.fail_permille / 10,
            row.fail_permille % 10
        ),
    }
}

fn panel(r: Rect, fill: (u8, u8, u8, u8)) -> UiElement {
    UiElement::Panel {
        x: r.x,
        y: r.y.max(0) as u32,
        w: r.w,
        h: r.h,
        fill,
    }
}

fn text(x: i32, y: i32, size: u32, color: (u8, u8, u8, u8), s: String) -> UiElement {
    UiElement::Text {
        x,
        y: y.max(0) as u32,
        size,
        color,
        text: s,
    }
}

/// The panel drawn; the name under `cursor` brighter.
pub fn skills_elements(
    view: &SkillsPanelView,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let r = panel_rect(view, win);
    let mut out = vec![panel(r, (18, 22, 34, 235))];
    let title = match &view.sheet {
        Some(sheet) => format!("Skills: {}  (K)", sheet.name),
        None => "Skills  (K)".to_string(),
    };
    out.push(text(r.x + PAD, r.y + 8, 1400, TEXT, title));
    let shown = view.sheet.as_ref().map(|s| s.id);
    for (id, chip) in chooser_rects(view, win) {
        let on = cursor.is_some_and(|(x, y)| chip.contains(x, y));
        let fill = match (Some(id) == shown, on) {
            (true, _) => (54, 84, 150, 240),
            (false, true) => (58, 64, 86, 240),
            (false, false) => (32, 36, 52, 240),
        };
        out.push(panel(chip, fill));
        let name = view.people.iter().find(|p| p.0 == id).map(|p| p.1.clone());
        out.push(text(
            chip.x + 7,
            chip.y + 4,
            1200,
            TEXT,
            name.unwrap_or_default(),
        ));
    }
    let top = r.y + TITLE_H + if view.chooses() { CHOOSER_H } else { 0 };
    let Some(sheet) = &view.sheet else {
        let hint = "Select someone to see their skills".to_string();
        out.push(text(r.x + PAD, top + 8, 1200, DIM, hint));
        return out;
    };
    for (i, row) in sheet.rows.iter().enumerate() {
        out.extend(row_elements(row, r.x, top + i as i32 * ROW_H));
    }
    out
}

/// One skill's row with its top-left at `(x, y)` in the panel.
fn row_elements(row: &SkillRow, x: i32, y: i32) -> Vec<UiElement> {
    let width = PANEL_W as i32 - 2 * PAD;
    let level = format!("{} / {}", row.level, row.max);
    let level_x = x + PAD + width - level.len() as i32 * CHAR_W;
    let mut out = vec![
        text(x + PAD, y, 1300, TEXT, format!("{:?}", row.skill)),
        text(level_x, y, 1300, TEXT, level),
    ];
    let segments = i32::from(row.max.max(1));
    let seg_w = (width - (segments - 1) * SEGMENT_GAP) / segments;
    for i in 0..segments {
        let fill = if i < i32::from(row.level) {
            (110, 190, 120, 255)
        } else {
            (44, 50, 66, 255)
        };
        let seg = Rect {
            x: x + PAD + i * (seg_w + SEGMENT_GAP),
            y: y + 19,
            w: seg_w as u32,
            h: 7,
        };
        out.push(panel(seg, fill));
    }
    out.push(text(x + PAD, y + 29, 1100, DIM, effect_text(row)));
    out
}

/// The skills tab: beside the inventory tab, at the window's bottom-left.
pub fn skills_tab_rect(win: (u32, u32)) -> Rect {
    let inventory = tab_rect(win);
    Rect {
        x: inventory.x + TAB_W as i32 + 6,
        y: inventory.y,
        w: 110,
        h: TAB_H,
    }
}

/// The tab's look: brighter while the panel is open or the mouse is on it.
pub fn skills_tab_elements(win: (u32, u32), open: bool, hovered: bool) -> Vec<UiElement> {
    let r = skills_tab_rect(win);
    let fill = match (open, hovered) {
        (true, _) => (54, 84, 150, 240),
        (false, true) => (58, 64, 86, 240),
        (false, false) => (24, 28, 40, 225),
    };
    let label = if open {
        "Skills (K)  -"
    } else {
        "Skills (K)  +"
    };
    vec![
        panel(r, fill),
        text(r.x + 10, r.y + 5, 1300, TEXT, label.to_string()),
    ]
}

#[cfg(test)]
mod tests;
