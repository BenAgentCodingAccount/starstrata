//! The container panes right of the paperdoll: one per open container,
//! stacked down a column and wrapping into a new column at the window's
//! bottom. Layout only.

use super::view::Pane;
use super::Spot;
use crate::render::ui::Rect;

/// Width of a pane.
pub const PANE_W: u32 = 280;
/// Height of a pane's header.
pub const HEADER_H: u32 = 32;
/// Height of one row.
pub const ROW_H: u32 = 30;
/// Space between panes.
pub const PANE_GAP: i32 = 12;

/// Where one pane and its rows are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneLayout {
    /// The container's `PersistId`.
    pub container: u64,
    /// The whole pane.
    pub rect: Rect,
    /// The header line.
    pub header: Rect,
    /// One rect per row (an empty pane has room for one "(empty)" line).
    pub rows: Vec<Rect>,
}

impl PaneLayout {
    /// The spot under pixel `(px, py)` on this pane: a row, else the header.
    pub fn spot_at(&self, px: i32, py: i32) -> Option<Spot> {
        if !self.rect.contains(px, py) {
            return None;
        }
        let row = self.rows.iter().position(|r| r.contains(px, py));
        Some(Spot::Pane {
            container: self.container,
            row,
        })
    }
}

/// The height of a pane with `rows` rows (at least one line).
fn pane_height(rows: usize) -> u32 {
    HEADER_H + ROW_H * rows.max(1) as u32 + 4
}

/// Lay out `panes` from `(x, top)` down, starting a new column right of
/// the last when one would pass `floor`.
pub fn pane_layouts(panes: &[Pane], (x, top): (i32, i32), floor: i32) -> Vec<PaneLayout> {
    let (mut cx, mut cy) = (x, top);
    panes
        .iter()
        .map(|pane| {
            let h = pane_height(pane.rows.len());
            if cy > top && cy + h as i32 > floor {
                cx += PANE_W as i32 + PANE_GAP;
                cy = top;
            }
            let rect = Rect {
                x: cx,
                y: cy,
                w: PANE_W,
                h,
            };
            let header = Rect {
                h: HEADER_H,
                ..rect
            };
            let rows = (0..pane.rows.len())
                .map(|i| Rect {
                    x: cx,
                    y: cy + (HEADER_H + ROW_H * i as u32) as i32,
                    w: PANE_W,
                    h: ROW_H,
                })
                .collect();
            cy += h as i32 + PANE_GAP;
            PaneLayout {
                container: pane.container,
                rect,
                header,
                rows,
            }
        })
        .collect()
}
