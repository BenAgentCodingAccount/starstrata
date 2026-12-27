//! Load checks: a save that breaks an invariant the game relies on is
//! refused with a [`LoadError`] instead of loading into a state that panics
//! or quietly goes wrong later. The game never writes such a save; these
//! catch hand edits and corruption that the zstd and RON layers let through.

use std::fmt;

use crate::game::fabricator::Pick;
use crate::game::state::{ComponentRecord, SimState};

/// Why a save can't be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadError(pub String);

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid save: {}", self.0)
    }
}

impl std::error::Error for LoadError {}

/// A [`LoadError`] saying `what`.
pub(super) fn bad(what: impl Into<String>) -> LoadError {
    LoadError(what.into())
}

/// Checks the entity records as a whole: ids strictly ascending (so
/// unique) and below `next_persist_id` (so a later spawn can't reuse one),
/// each entity's components in [`ComponentRecord`] order and each at most
/// once, and the designated player one of the entities. Each component's
/// payload is checked as it loads (`ComponentRecord::insert`).
///
/// [`ComponentRecord`]: crate::game::state::ComponentRecord
pub(super) fn check_entities(state: &SimState) -> Result<(), LoadError> {
    let mut last = None;
    for record in &state.entities {
        let id = record.id;
        if last.is_some_and(|last| id <= last) {
            return Err(bad(format!("entity {id} is out of id order or repeated")));
        }
        last = Some(id);
        if id >= state.next_persist_id {
            return Err(bad(format!(
                "entity id {id} is not below next_persist_id {}",
                state.next_persist_id
            )));
        }
        let kinds = record.components.iter().map(|c| c.kind());
        if !kinds.clone().zip(kinds.skip(1)).all(|(a, b)| a < b) {
            return Err(bad(format!(
                "entity {id}: components out of order or repeated"
            )));
        }
    }
    match state.player {
        Some(player)
            if state
                .entities
                .binary_search_by_key(&player, |e| e.id)
                .is_err() =>
        {
            Err(bad(format!(
                "the player, entity {player}, is not in the save"
            )))
        }
        _ => Ok(()),
    }
}

/// Checks the variants, and that every item that says it is one, loose or
/// in a fabricator, is a kind that can be, and so with fitted parts.
pub(super) fn check_variants(state: &SimState) -> Result<(), LoadError> {
    let variants = &state.item_variants;
    if !variants.is_valid(&state.defs) {
        return Err(bad("a variant of an item can't be, or is there twice"));
    }
    let parts = state.entities.iter().flat_map(|e| &e.components);
    let items = parts.filter_map(|c| match c {
        ComponentRecord::Item(i) => Some((i.item_type_id, i.variant)),
        _ => None,
    });
    let levels = state.grids.iter().flat_map(|g| &g.levels);
    let loaded = levels
        .flat_map(|l| l.fabricators.values())
        .flat_map(|f| f.wares())
        .map(|w| (w.item, w.variant));
    let levels = state.grids.iter().flat_map(|g| &g.levels);
    let refining = levels.flat_map(|l| l.refining.values());
    let refining = refining.map(|r| (r.ore, r.variant));
    let here = state.trade.here.iter().flat_map(|t| &t.goods);
    let goods = here.map(|g| (g.ware.item, g.ware.variant));
    let parts = state.entities.iter().flat_map(|e| &e.components);
    let planned = parts.filter_map(|c| match c {
        ComponentRecord::Blueprint(b) => Some(&b.needs),
        _ => None,
    });
    let planned = planned.flatten().filter_map(|n| match n.pick {
        Pick::This(ware) => Some((ware.item, ware.variant)),
        Pick::Any(_) => None,
    });
    let items = items.chain(planned);
    let mut items = items.chain(loaded).chain(refining).chain(goods);
    if let Some((item, v)) = items.find(|&(item, v)| !variants.fits(item, v)) {
        return Err(bad(format!("an item of type {item} can't be {v:?}")));
    }
    let parts = state.entities.iter().flat_map(|e| &e.components);
    let on_things = parts.filter_map(|c| match c {
        ComponentRecord::InstalledParts(p) => Some(p),
        _ => None,
    });
    let levels = state.grids.iter().flat_map(|g| &g.levels);
    let on_tiles = levels.flat_map(|l| l.installed_parts.values());
    let mut fitted = on_things.chain(on_tiles);
    if !fitted.all(|p| p.is_valid(&state.defs, variants)) {
        return Err(bad("a machine has parts that can't be"));
    }
    let parts = state.entities.iter().flat_map(|e| &e.components);
    let things = parts.filter_map(|c| match c {
        ComponentRecord::MadeOf(made) => Some(made),
        _ => None,
    });
    let levels = state.grids.iter().flat_map(|g| &g.levels);
    let mut made = levels.flat_map(|l| l.tile_made.values()).chain(things);
    match made.all(|m| m.is_valid(&state.defs, variants)) {
        true => Ok(()),
        false => Err(bad("something is built of what it can't be")),
    }
}
