//! Load checks for carried items: a save keeps the invariants of
//! [`crate::game::equipment`] or is refused. Every item a `Contents` or an
//! `Equipment` names exists, is an item, has no position and is named
//! once; every item with no position is named; and every named item is
//! reached from a holder with a position: a character's `Equipment`, a
//! container on the ground or a storage unit (so no container holds
//! itself).

use std::collections::{BTreeMap, BTreeSet};

use super::validate::{bad, LoadError};
use crate::game::state::{ComponentRecord, EntityRecord, SimState};

/// What one entity record says about carrying.
#[derive(Default)]
struct Carrying<'a> {
    item: bool,
    placed: bool,
    contents: &'a [u64],
    worn: Vec<u64>,
    has_contents: bool,
    has_equipment: bool,
    storage_unit: bool,
    /// Equipment slots strictly ascending (so each once).
    slots_ok: bool,
}

fn carrying(record: &EntityRecord) -> Carrying<'_> {
    let mut c = Carrying {
        slots_ok: true,
        ..Default::default()
    };
    for component in &record.components {
        match component {
            ComponentRecord::Item(_) => c.item = true,
            ComponentRecord::Position(_) => c.placed = true,
            ComponentRecord::StorageUnit => c.storage_unit = true,
            ComponentRecord::Contents(ids) => {
                c.has_contents = true;
                c.contents = ids;
            }
            ComponentRecord::Equipment(e) => {
                c.has_equipment = true;
                c.slots_ok = e.worn.windows(2).all(|w| w[0].0 < w[1].0);
                c.worn = e.worn.iter().map(|&(_, id)| id).collect();
            }
            _ => {}
        }
    }
    c
}

/// Check the carried items of `state` (see the module docs).
pub(super) fn check_carried(state: &SimState) -> Result<(), LoadError> {
    let all: BTreeMap<u64, Carrying> = state.entities.iter().map(|r| (r.id, carrying(r))).collect();
    let mut named: BTreeSet<u64> = BTreeSet::new();
    for (&id, c) in &all {
        check_own(id, c)?;
        for &inner in c.contents.iter().chain(&c.worn) {
            let ok = all.get(&inner).is_some_and(|i| i.item && !i.placed);
            if !ok {
                return Err(bad(format!(
                    "entity {id} carries {inner}, which is not an item without a position"
                )));
            }
            if !named.insert(inner) {
                return Err(bad(format!("item {inner} is carried twice")));
            }
        }
    }
    if let Some((id, _)) = all
        .iter()
        .find(|(id, c)| c.item && !c.placed && !named.contains(id))
    {
        return Err(bad(format!(
            "item {id} has no position and nobody carries it"
        )));
    }
    check_reached(&all, &named)
}

/// One record's own shape: `Contents` only on an item or a storage unit
/// and never empty, a storage unit placed and not an item, `Equipment`
/// only on a non-item, with each slot once.
fn check_own(id: u64, c: &Carrying) -> Result<(), LoadError> {
    let holds = c.item || c.storage_unit;
    if c.has_contents && (!holds || c.contents.is_empty()) {
        return Err(bad(format!(
            "entity {id}: contents on neither an item nor a storage unit, or empty"
        )));
    }
    if c.storage_unit && (c.item || !c.placed) {
        return Err(bad(format!(
            "entity {id}: a storage unit that is an item or has no position"
        )));
    }
    if c.has_equipment && c.item {
        return Err(bad(format!("entity {id}: an item with equipment")));
    }
    if !c.slots_ok {
        return Err(bad(format!(
            "entity {id}: equipment slots out of order or repeated"
        )));
    }
    Ok(())
}

/// Every named item is reached from a placed holder: a character's
/// `Equipment`, or the `Contents` of a container on the ground or of a
/// storage unit.
fn check_reached(all: &BTreeMap<u64, Carrying>, named: &BTreeSet<u64>) -> Result<(), LoadError> {
    let mut reached: BTreeSet<u64> = BTreeSet::new();
    let mut stack: Vec<u64> = all
        .values()
        .flat_map(|c| {
            let placed_contents = if c.placed { c.contents } else { &[] };
            c.worn.iter().chain(placed_contents).copied()
        })
        .collect();
    while let Some(id) = stack.pop() {
        if reached.insert(id) {
            stack.extend(all.get(&id).map_or(&[][..], |c| c.contents));
        }
    }
    match named.difference(&reached).next() {
        Some(id) => Err(bad(format!(
            "item {id} is inside a container nobody carries (or inside itself)"
        ))),
        None => Ok(()),
    }
}
