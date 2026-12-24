//! The paperdoll: every slot's box on a grid shaped like a person facing
//! the viewer (so their right hand and pocket are on the screen's left, as
//! in tg). Layout only; what a box shows is drawn in `elements.rs`.
//!
//! ```text
//!            Glasses   Head      Ears
//! Back       Mask      Neck      ID
//! R hand     Suit      Jumpsuit  Suit st.  L hand
//! Gloves     R pocket  Belt      L pocket  Handcuffs
//!                      Shoes               Legcuffs
//! ```

use crate::game::equipment::EquipSlot;
use crate::render::ui::Rect;

/// Width of one slot box, in pixels.
pub const BOX_W: u32 = 158;
/// Height of one slot box.
pub const BOX_H: u32 = 54;
/// Space between boxes.
pub const GAP: u32 = 6;
/// Columns of the grid.
pub const COLS: u8 = 5;
/// Rows of the grid.
pub const ROWS: u8 = 5;

/// Every slot's `(column, row)` on the grid.
pub const DOLL: [(EquipSlot, u8, u8); 19] = {
    use EquipSlot as S;
    [
        (S::Glasses, 1, 0),
        (S::Head, 2, 0),
        (S::Ears, 3, 0),
        (S::Back, 0, 1),
        (S::Mask, 1, 1),
        (S::Neck, 2, 1),
        (S::Id, 3, 1),
        (S::RightHand, 0, 2),
        (S::OuterSuit, 1, 2),
        (S::Jumpsuit, 2, 2),
        (S::SuitStorage, 3, 2),
        (S::LeftHand, 4, 2),
        (S::Gloves, 0, 3),
        (S::RightPocket, 1, 3),
        (S::Belt, 2, 3),
        (S::LeftPocket, 3, 3),
        (S::Handcuffs, 4, 3),
        (S::Shoes, 2, 4),
        (S::Legcuffs, 4, 4),
    ]
};

/// The grid cell of `slot`.
pub fn cell(slot: EquipSlot) -> (u8, u8) {
    DOLL.iter()
        .find(|(s, _, _)| *s == slot)
        .map(|&(_, c, r)| (c, r))
        .expect("DOLL places every slot")
}

/// The whole grid's size.
pub fn size() -> (u32, u32) {
    let n = |count: u8, each: u32| u32::from(count) * (each + GAP) - GAP;
    (n(COLS, BOX_W), n(ROWS, BOX_H))
}

/// The box of `slot` with the grid's top-left at `(x, y)`.
pub fn slot_rect((x, y): (i32, i32), slot: EquipSlot) -> Rect {
    let (c, r) = cell(slot);
    Rect {
        x: x + i32::from(c) * (BOX_W + GAP) as i32,
        y: y + i32::from(r) * (BOX_H + GAP) as i32,
        w: BOX_W,
        h: BOX_H,
    }
}

/// The slot whose box holds pixel `(px, py)`, with the grid at `origin`.
pub fn slot_at(origin: (i32, i32), px: i32, py: i32) -> Option<EquipSlot> {
    DOLL.iter()
        .map(|&(slot, _, _)| slot)
        .find(|&slot| slot_rect(origin, slot).contains(px, py))
}

/// The nearest slot from `from` in direction `(dx, dy)` (one of them 0),
/// or `None` at the grid's edge that way. A step across counts twice a
/// step along (so a box on the same row or column wins over a nearer one
/// off it), then the closest across, then lower column or row.
pub fn neighbour(from: EquipSlot, (dx, dy): (i8, i8)) -> Option<EquipSlot> {
    let (c, r) = cell(from);
    let (c, r) = (i32::from(c), i32::from(r));
    DOLL.iter()
        .filter_map(|&(slot, sc, sr)| {
            let (ox, oy) = (i32::from(sc) - c, i32::from(sr) - r);
            let along = ox * i32::from(dx) + oy * i32::from(dy);
            let across = (ox * i32::from(dy)).abs() + (oy * i32::from(dx)).abs();
            (along > 0).then_some(((along + 2 * across, across, sc, sr), slot))
        })
        .min_by_key(|(key, _)| *key)
        .map(|(_, slot)| slot)
}
