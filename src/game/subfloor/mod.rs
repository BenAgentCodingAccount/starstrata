//! Rules of the subfloor layer: laying things (cables) on a tile's bare
//! subfloor, taking them up, and what happens to them when the subfloor
//! itself goes.
//!
//! The data lives in the tile map ([`crate::game::world::subfloor`],
//! [`TileMap::laid`]); the stats in `assets/defs/subfloor.ron`.
//!
//! - **Laying.** A thing is laid on a tile its definition `lays_on` (bare
//!   subfloor), one of each kind per tile, through a `Lay` site that costs
//!   its materials ([`options`], [`finish`]).
//! - **Through the plate.** Crew told to can also lay it or take it up
//!   under whatever stands on the subfloor, reaching in beneath: planned
//!   ([`under_cover`]), and at half the speed.
//! - **Covering.** Building a floor over it keeps it: the plate hides it,
//!   and taking the plate up (deconstructing the floor) bares it again.
//! - **Taking up.** On a tile it could be laid on, a thing laid there
//!   offers `TakeUp`, which refunds its cost. Deconstructing the subfloor
//!   takes up what lies on it too, refunded ([`clear_if_bare`]).
//!
//! Pure simulation: no rendering.

use crate::game::building::{paid, Layer, MadeOf, Wares};
use crate::game::construction::SiteAction;
use crate::game::defs::Defs;
use crate::game::world::{subfloor_exposed, SubfloorKind, SubfloorSet, TileMap};

/// The subfloor site actions for tile `(x, y)`, in kind order: `TakeUp`
/// for each kind laid there, `Lay` for each kind not laid there that can
/// be laid on the tile. Only on a tile a kind `lays_on`: under a floor
/// plate nothing is offered. Off the map, nothing.
pub fn options(defs: &Defs, map: &TileMap, x: u16, y: u16) -> Vec<SiteAction> {
    let Some(tile) = map.tile(x, y) else {
        return Vec::new();
    };
    let laid = map.laid(x, y);
    SubfloorKind::ALL
        .into_iter()
        .filter(|&kind| defs.subfloor(kind).lays_on.contains(&tile))
        .map(|kind| match laid.contains(kind) {
            true => SiteAction::TakeUp(kind),
            false => SiteAction::Lay(kind),
        })
        .collect()
}

/// Whether `action` lays or takes up something beneath what covers the
/// subfloor of tile `(x, y)`: a plan can say so, though nothing offers it.
pub fn under_cover(map: &TileMap, x: u16, y: u16, action: SiteAction) -> bool {
    let covered = map.has_subfloor(x, y) && !map.tile(x, y).is_none_or(subfloor_exposed);
    covered
        && match action {
            SiteAction::Lay(kind) => !map.laid(x, y).contains(kind),
            SiteAction::TakeUp(kind) => map.laid(x, y).contains(kind),
            _ => false,
        }
}

/// What everything laid on tile `(x, y)` cost.
pub fn laid_cost(defs: &Defs, map: &TileMap, x: u16, y: u16) -> Wares {
    let laid = map.laid(x, y).kinds();
    laid.flat_map(|kind| laid_of(defs, map, (x, y), kind))
        .collect()
}

/// What the thing of `kind` laid on tile `(x, y)` was built from.
pub fn laid_of(defs: &Defs, map: &TileMap, (x, y): (u16, u16), kind: SubfloorKind) -> Wares {
    paid(map.made(x, y, Layer::Laid(kind)), &defs.subfloor(kind).cost)
}

/// Finish a `Lay` or `TakeUp` site on tile `(x, y)`, returning the refund:
/// a thing taken up gives back its cost. Any other action changes nothing
/// and refunds nothing.
pub fn finish(
    defs: &Defs,
    map: &mut TileMap,
    x: u16,
    y: u16,
    action: SiteAction,
    made: &MadeOf,
) -> Wares {
    let laid = map.laid(x, y);
    match action {
        SiteAction::Lay(kind) => {
            let _ = map.set_laid(x, y, laid.with(kind));
            let _ = map.set_made((x, y, Layer::Laid(kind)), made.clone());
            Vec::new()
        }
        SiteAction::TakeUp(kind) if laid.contains(kind) => {
            let back = laid_of(defs, map, (x, y), kind);
            let _ = map.set_laid(x, y, laid.without(kind));
            back
        }
        _ => Vec::new(),
    }
}

/// Take up everything laid on tile `(x, y)` when it has no subfloor left
/// to lie on, returning the refund: the cost of each thing taken up.
pub fn clear_if_bare(defs: &Defs, map: &mut TileMap, x: u16, y: u16) -> Wares {
    if map.has_subfloor(x, y) || map.laid(x, y).is_empty() {
        return Vec::new();
    }
    let refund = laid_cost(defs, map, x, y);
    let _ = map.set_laid(x, y, SubfloorSet::EMPTY);
    refund
}

#[cfg(test)]
mod tests;
