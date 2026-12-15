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
//! - **Covering.** Building a floor over it keeps it: the plate hides it,
//!   and taking the plate up (deconstructing the floor) bares it again.
//! - **Taking up.** On a tile it could be laid on, a thing laid there
//!   offers `TakeUp`, which refunds its cost. The subfloor can't be
//!   deconstructed while anything lies on it ([`holds_subfloor`]); should
//!   it go anyway, what lay on it goes too, refunded ([`clear_if_bare`]).
//!
//! Pure simulation: no rendering.

use crate::game::construction::SiteAction;
use crate::game::defs::Defs;
use crate::game::world::{SubfloorKind, SubfloorSet, TileMap};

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

/// Whether what is laid on tile `(x, y)` keeps its subfloor from being
/// deconstructed: anything laid on a bare subfloor must be taken up first.
pub fn holds_subfloor(map: &TileMap, x: u16, y: u16) -> bool {
    map.tile(x, y)
        .is_some_and(crate::game::world::subfloor_exposed)
        && !map.laid(x, y).is_empty()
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
) -> Vec<(u16, u16)> {
    let laid = map.laid(x, y);
    match action {
        SiteAction::Lay(kind) => {
            let _ = map.set_laid(x, y, laid.with(kind));
            Vec::new()
        }
        SiteAction::TakeUp(kind) if laid.contains(kind) => {
            let _ = map.set_laid(x, y, laid.without(kind));
            defs.subfloor(kind).cost.clone()
        }
        _ => Vec::new(),
    }
}

/// Take up everything laid on tile `(x, y)` when it has no subfloor left
/// to lie on, returning the refund: the cost of each thing taken up.
pub fn clear_if_bare(defs: &Defs, map: &mut TileMap, x: u16, y: u16) -> Vec<(u16, u16)> {
    let laid = map.laid(x, y);
    if map.has_subfloor(x, y) || laid.is_empty() {
        return Vec::new();
    }
    let _ = map.set_laid(x, y, SubfloorSet::EMPTY);
    laid.kinds()
        .flat_map(|kind| defs.subfloor(kind).cost.iter().copied())
        .collect()
}

#[cfg(test)]
mod tests;
