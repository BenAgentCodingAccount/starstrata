//! The keyboard cursor: moving between the paperdoll's slots and the
//! panes' rows with the arrows (or WASD), and keeping it on something that
//! still exists as the inventory changes.

use super::paperdoll;
use super::view::InventoryView;
use super::Spot;
use crate::game::equipment::EquipSlot;

/// The pane lines in order, header (`None`) then rows, every pane in turn.
fn pane_lines(view: &InventoryView) -> Vec<Spot> {
    view.panes
        .iter()
        .flat_map(|p| {
            std::iter::once(None)
                .chain((0..p.rows.len()).map(Some))
                .map(move |row| Spot::Pane {
                    container: p.container,
                    row,
                })
        })
        .collect()
}

/// The slot the cursor goes to when it leaves the panes leftwards: the
/// paperdoll's rightmost hand.
const FROM_PANES: EquipSlot = EquipSlot::LeftHand;

/// The cursor moved one step `(dx, dy)` from `from`.
///
/// On the paperdoll it goes to the nearest box that way; past its right
/// edge into the first pane. In the panes up and down walk headers and
/// rows through every pane (wrapping), and left goes back to the
/// paperdoll.
pub fn step(view: &InventoryView, from: Spot, (dx, dy): (i8, i8)) -> Spot {
    match from {
        Spot::Slot(slot) => match paperdoll::neighbour(slot, (dx, dy)) {
            Some(next) => Spot::Slot(next),
            None if dx > 0 => pane_lines(view).first().copied().unwrap_or(from),
            None => from,
        },
        Spot::Pane { .. } => {
            if dx < 0 {
                return Spot::Slot(FROM_PANES);
            }
            let lines = pane_lines(view);
            let Some(at) = lines.iter().position(|s| *s == from) else {
                return from;
            };
            let n = lines.len() as i32;
            let next = (at as i32 + i32::from(dy)).rem_euclid(n);
            lines[next as usize]
        }
    }
}

/// `spot`, or the nearest spot that still exists: the last row of its
/// pane, the pane's header, or the active hand once the pane is gone.
pub fn keep(view: &InventoryView, spot: Spot) -> Spot {
    match spot {
        Spot::Slot(_) => spot,
        Spot::Pane { container, row } => match view.pane(container) {
            None => Spot::Slot(view.active.slot()),
            Some(pane) => Spot::Pane {
                container,
                row: row.and_then(|r| pane.rows.len().checked_sub(1).map(|last| r.min(last))),
            },
        },
    }
}

/// Row `n` of the pane the cursor is in (or the first pane): the number
/// keys.
pub fn row_n(view: &InventoryView, cursor: Spot, n: usize) -> Option<Spot> {
    let pane = match cursor {
        Spot::Pane { container, .. } => view.pane(container),
        Spot::Slot(_) => view.panes.first(),
    }?;
    (n < pane.rows.len()).then_some(Spot::Pane {
        container: pane.container,
        row: Some(n),
    })
}
