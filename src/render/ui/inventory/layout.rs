//! Where everything on the inventory screen is, in framebuffer pixels:
//! the paperdoll, the panes, the mass bar and the info lines, and which
//! spot a pixel lands on. Layout rules live here, not in defs; they need no
//! font, so drawing and clicks agree without one.

use super::panes::{pane_layouts, PaneLayout};
use super::paperdoll;
use super::view::InventoryView;
use super::Spot;

/// Margin from the window's top-left corner to the screen's panel.
pub const MARGIN: i32 = 24;
/// Padding inside the screen's panel.
pub const PAD: i32 = 12;
/// Height of the title line.
pub const TITLE_H: i32 = 24;
/// Space between the paperdoll and the first pane column.
pub const SPLIT: i32 = 20;
/// Height of the mass bar.
pub const BAR_H: u32 = 12;
/// Height of one text line below the paperdoll.
pub const LINE_H: i32 = 18;

/// A rectangle in framebuffer pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub w: u32,
    /// Height.
    pub h: u32,
}

impl Rect {
    /// Whether pixel `(px, py)` is inside.
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w as i32 && py >= self.y && py < self.y + self.h as i32
    }

    /// Right edge (exclusive).
    pub fn right(&self) -> i32 {
        self.x + self.w as i32
    }

    /// Bottom edge (exclusive).
    pub fn bottom(&self) -> i32 {
        self.y + self.h as i32
    }
}

/// The inventory screen laid out for one window size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The background panel around everything.
    pub panel: Rect,
    /// Where the title starts.
    pub title: (i32, i32),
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
    /// Lay out `view` in a `win_w` x `win_h` window.
    pub fn new(view: &InventoryView, (_win_w, win_h): (u32, u32)) -> Self {
        let left = MARGIN + PAD;
        let top = MARGIN + PAD;
        let doll = (left, top + TITLE_H);
        let (doll_w, doll_h) = paperdoll::size();
        let bar = Rect {
            x: left,
            y: doll.1 + doll_h as i32 + PAD,
            w: doll_w,
            h: BAR_H,
        };
        let lines = (left, bar.bottom() + 6);
        let left_bottom = lines.1 + TEXT_LINES * LINE_H;
        let panes_x = left + doll_w as i32 + SPLIT;
        let floor = (win_h as i32 - MARGIN - PAD).max(left_bottom);
        let panes = pane_layouts(&view.panes, (panes_x, top), floor);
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
        Self {
            panel: Rect {
                x: MARGIN,
                y: MARGIN,
                w: (right + PAD - MARGIN) as u32,
                h: (bottom + PAD - MARGIN) as u32,
            },
            title: (left, top),
            doll,
            panes,
            bar,
            lines,
        }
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
