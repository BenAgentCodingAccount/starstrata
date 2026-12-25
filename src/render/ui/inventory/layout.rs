//! Where everything on the inventory screen is, in framebuffer pixels:
//! the paperdoll, the panes, the mass bar and the info lines, and which
//! spot a pixel lands on. Layout rules live here, not in defs; they need no
//! font, so drawing and clicks agree without one.

use super::panes::{pane_layouts, PaneLayout};
use super::paperdoll;
use super::tab;
use super::view::InventoryView;
use super::Spot;
use crate::render::ui::widgets::{close_button, title_bar};
use crate::render::ui::{theme, Rect};

/// Margin from the window's edges to the screen's panel, where it starts.
pub const MARGIN: i32 = theme::SCREEN_MARGIN;
/// Padding inside the screen's panel.
pub const PAD: i32 = theme::PAD;
/// Space between the paperdoll and the first pane column.
pub const SPLIT: i32 = 20;
/// Height of the mass bar.
pub const BAR_H: u32 = 14;
/// Height of one text line below the paperdoll.
pub const LINE_H: i32 = 23;
/// What stays free at the window's right side, for the log and the skills.
const RIGHT_SIDE: i32 = 490;
/// How much of the panel stays on screen when dragged off an edge.
pub const KEEP_ON_SCREEN: i32 = 60;

/// The inventory screen laid out for one window size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The background panel around everything.
    pub panel: Rect,
    /// The strip along the panel's top: dragging it moves the panel.
    pub title_bar: Rect,
    /// The collapse button at the title bar's right end.
    pub collapse: Rect,
    /// The paperdoll grid's top-left corner.
    pub doll: (i32, i32),
    /// The open panes, in the view's order.
    pub panes: Vec<PaneLayout>,
    /// The carried-mass bar.
    pub bar: Rect,
    /// Where the first text line under the bar starts (mass label, then
    /// the info and refusal lines, one [`LINE_H`] apart).
    pub lines: (i32, i32),
}

/// Text lines under the mass bar: mass, slowdown, info, refusal.
const TEXT_LINES: i32 = 4;

impl Layout {
    /// Lay out `view` in a `win` sized window where it opens by default:
    /// at the left, its bottom just above the inventory tab.
    pub fn new(view: &InventoryView, win: (u32, u32)) -> Self {
        let first = Self::at(view, win, (MARGIN, MARGIN));
        let top = tab::tab_rect(win).y - tab::TAB_GAP - first.panel.h as i32;
        Self::at(view, win, (MARGIN, top.max(0)))
    }

    /// Lay out `view` in a `win` sized window with the panel's top-left
    /// corner at `origin`. Where the panel is never changes its shape (the
    /// panes wrap at a height set by the window), so moving it only moves
    /// everything by the same amount.
    pub fn at(view: &InventoryView, win: (u32, u32), (ox, oy): (i32, i32)) -> Self {
        let left = ox + PAD;
        let doll = (left, oy + theme::TITLE_H + PAD);
        let (doll_w, doll_h) = paperdoll::size();
        let bar = Rect {
            x: left,
            y: doll.1 + doll_h as i32 + PAD,
            w: doll_w,
            h: BAR_H,
        };
        let lines = (left, bar.bottom() + 8);
        let left_bottom = lines.1 + TEXT_LINES * LINE_H;
        let panes_x = left + doll_w as i32 + SPLIT;
        // Below the title bar, level with the paperdoll. Side by side while
        // there is room, so that the window stays low and leaves the person
        // in view; else down to where the window ends.
        let to = |floor| pane_layouts(&view.panes, (panes_x, doll.1), floor);
        let low = to(left_bottom);
        let room = win.0 as i32 - MARGIN - RIGHT_SIDE;
        let fits = low.iter().all(|p| p.rect.right() + PAD - ox <= room);
        let panes = match fits {
            true => low,
            false => to((oy + max_height(win) - PAD).max(left_bottom)),
        };
        let right = panes
            .iter()
            .map(|p| p.rect.right())
            .max()
            .unwrap_or(left + doll_w as i32);
        let bottom = panes
            .iter()
            .map(|p| p.rect.bottom())
            .max()
            .unwrap_or(0)
            .max(left_bottom);
        let panel = Rect {
            x: ox,
            y: oy,
            w: (right + PAD - ox) as u32,
            h: (bottom + PAD - oy) as u32,
        };
        Self {
            panel,
            title_bar: title_bar(panel),
            collapse: close_button(panel),
            doll,
            panes,
            bar,
            lines,
        }
    }

    /// Whether pixel `(px, py)` is on the title bar's drag strip (not its
    /// collapse button).
    pub fn on_title_bar(&self, px: i32, py: i32) -> bool {
        self.title_bar.contains(px, py) && !self.collapse.contains(px, py)
    }

    /// The spot under pixel `(px, py)`: a slot box, a pane's row or its
    /// header (anywhere else on a pane counts as its header: put into it).
    pub fn spot_at(&self, px: i32, py: i32) -> Option<Spot> {
        if let Some(slot) = paperdoll::slot_at(self.doll, px, py) {
            return Some(Spot::Slot(slot));
        }
        self.panes.iter().find_map(|p| p.spot_at(px, py))
    }

    /// The box or row of `spot`, if it is laid out.
    pub fn rect_of(&self, spot: Spot) -> Option<Rect> {
        match spot {
            Spot::Slot(slot) => Some(paperdoll::slot_rect(self.doll, slot)),
            Spot::Pane { container, row } => {
                let pane = self.panes.iter().find(|p| p.container == container)?;
                match row {
                    None => Some(pane.header),
                    Some(i) => pane.rows.get(i).copied(),
                }
            }
        }
    }
}

/// The tallest the panel gets in a window `win_h` high: from [`MARGIN`]
/// below the top to just above the inventory tab.
fn max_height((_, win_h): (u32, u32)) -> i32 {
    tab::tab_rect((0, win_h)).y - tab::TAB_GAP - MARGIN
}

/// `origin` moved so at least [`KEEP_ON_SCREEN`] pixels of a `w` wide
/// panel's title bar stay in a `win` sized window.
pub fn clamp_origin((x, y): (i32, i32), w: u32, (win_w, win_h): (u32, u32)) -> (i32, i32) {
    let min_x = KEEP_ON_SCREEN - w as i32;
    let max_x = (win_w as i32 - KEEP_ON_SCREEN).max(min_x);
    let max_y = (win_h as i32 - theme::TITLE_H).max(0);
    (x.clamp(min_x, max_x), y.clamp(0, max_y))
}
