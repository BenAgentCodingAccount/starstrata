//! The shape of a person for shots (`hitbox.ron`,
//! `docs/design/projectiles.md`, decision 9): a box per body part, as seen
//! from the front, the back and the side.

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::medical::BodyPart;

/// One part's box, in hundredths of a tile from the top-left of the tile
/// the person stands on (y down; above the tile is below 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartBox {
    /// The part.
    pub part: BodyPart,
    /// Left edge.
    pub left: i32,
    /// Top edge.
    pub top: i32,
    /// Right edge.
    pub right: i32,
    /// Bottom edge.
    pub bottom: i32,
}

/// A standing person's boxes, each way they can be seen. Where boxes
/// overlap the first listed wins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HitboxDef {
    /// Facing south, towards the viewer.
    pub front: Vec<PartBox>,
    /// Facing north.
    pub back: Vec<PartBox>,
    /// Facing east; mirrored, with left and right swapped, for west.
    pub side: Vec<PartBox>,
}

impl Defs {
    /// Check `hitbox.ron`: every view has boxes, none empty, each within a
    /// tile of the person's own.
    pub(super) fn validate_hitbox(&self) -> Result<(), String> {
        let h = &self.hitbox;
        for (view, boxes) in [("front", &h.front), ("back", &h.back), ("side", &h.side)] {
            if boxes.is_empty() {
                return Err(format!("hitbox.ron: {view} has no boxes"));
            }
            for b in boxes {
                let near = [b.left, b.top, b.right, b.bottom]
                    .iter()
                    .all(|v| (-100..=200).contains(v));
                if b.left >= b.right || b.top >= b.bottom || !near {
                    return Err(format!("hitbox.ron: {view} {:?} is not a box", b.part));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_turned_round_boxes_are_refused() {
        let mut defs = Defs::builtin().clone();
        assert!(defs.validate_hitbox().is_ok());
        defs.hitbox.side[0].right = defs.hitbox.side[0].left;
        assert!(defs.validate_hitbox().is_err());
        defs.hitbox.side.clear();
        assert!(defs.validate_hitbox().is_err());
    }
}
