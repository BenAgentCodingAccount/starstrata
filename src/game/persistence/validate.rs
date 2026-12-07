//! Load checks: a save that breaks an invariant the game relies on is
//! refused with a [`LoadError`] instead of loading into a state that panics
//! or quietly goes wrong later. The game never writes such a save; these
//! catch hand edits and corruption that the zstd and RON layers let through.

use std::collections::HashSet;
use std::fmt;

use crate::game::construction::SiteAction;
use crate::game::grid::{GridId, Grids};
use crate::game::routine::DEMO_ROUTINES;
use crate::game::state::{EntityRecord, SimState};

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

/// Checks every entity record against the loaded grids: ids are unique and
/// below `next_persist_id` (so a later spawn can't reuse one), every saved
/// place is on a map, every encoded value decodes, and the designated
/// player is one of the entities.
pub(super) fn check_entities(state: &SimState, grids: &Grids) -> Result<(), LoadError> {
    let mut ids = HashSet::with_capacity(state.entities.len());
    for record in &state.entities {
        let id = record.id;
        if !ids.insert(id) {
            return Err(bad(format!("two entities with id {id}")));
        }
        if id >= state.next_persist_id {
            return Err(bad(format!(
                "entity id {id} is not below next_persist_id {}",
                state.next_persist_id
            )));
        }
        check_places(record, grids)
            .map_err(|what| bad(format!("entity {id}: {what} is not on any map")))?;
        if let Some(action) = record.construction_site {
            if SiteAction::from_u8(action).is_none() {
                return Err(bad(format!("entity {id}: unknown site action {action}")));
            }
        }
        if let Some(routine) = &record.routine {
            if usize::from(routine.def_index) >= DEMO_ROUTINES.len() {
                return Err(bad(format!(
                    "entity {id}: unknown routine {}",
                    routine.def_index
                )));
            }
        }
    }
    match state.player {
        Some(player) if !ids.contains(&player) => Err(bad(format!(
            "the player, entity {player}, is not in the save"
        ))),
        _ => Ok(()),
    }
}

/// Every place an entity record names is a tile of a level of a grid in
/// the save; `Err` names the first that isn't.
fn check_places(record: &EntityRecord, grids: &Grids) -> Result<(), &'static str> {
    let on_map = |(g, x, y, z): (u16, u16, u16, i16)| {
        grids
            .get(GridId(g))
            .and_then(|grid| grid.level(z))
            .is_some_and(|level| level.tile_map.in_bounds(x, y))
    };
    let checks = [
        ("its position", record.position.is_none_or(on_map)),
        (
            "a path step",
            record.path.iter().flatten().all(|&step| on_map(step)),
        ),
        (
            "its opened door",
            record.opened_door.flatten().is_none_or(on_map),
        ),
        ("its work site", record.working_on.is_none_or(on_map)),
        (
            "its helm",
            record
                .piloting
                .is_none_or(|(g, z, x, y, ..)| on_map((g, x, y, z))),
        ),
    ];
    match checks.into_iter().find(|(_, ok)| !ok) {
        Some((what, _)) => Err(what),
        None => Ok(()),
    }
}
