//! Load checks: a save that breaks an invariant the game relies on is
//! refused with a [`LoadError`] instead of loading into a state that panics
//! or quietly goes wrong later. The game never writes such a save; these
//! catch hand edits and corruption that the zstd and RON layers let through.

use std::fmt;

use crate::game::state::SimState;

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
