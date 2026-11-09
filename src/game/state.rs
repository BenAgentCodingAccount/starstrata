//! Canonical simulation state for hashing and saving.
//!
//! This module contains the `SimState` struct which represents the complete
//! canonical state of the simulation. It is used for both hashing and
//! save/load operations.

use serde::{Deserialize, Serialize};

/// Record of an entity in the simulation state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EntityRecord {
    /// Persistent entity identifier.
    pub id: u64,
    /// Entity position, if it has a Position component.
    pub position: Option<(u16, u16)>,
    /// Whether this entity is the designated player.
    pub player: bool,
    /// Whether this entity is a crew member.
    pub crew: bool,
    /// Item data if this entity is an item.
    pub item: Option<ItemRecord>,
    /// Inventory contents if this entity has an inventory.
    pub inventory: Option<Vec<Option<ItemRecord>>>,
    /// Render layer (0=bottom, 1=middle, 2=top).
    pub layer: u8,
}

/// Record of an item in the simulation state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ItemRecord {
    /// Item type identifier.
    pub item_type_id: u16,
    /// Stack count.
    pub stack_count: u16,
    /// Maximum stack size.
    pub max_stack: u16,
}

/// Canonical simulation state for hashing and saving.
///
/// This struct contains the complete state of the simulation that is
/// relevant for determinism. It is used by both `canonical_hash()` and
/// the save/load system.
///
/// **Important**: Any new simulation component must be added here, or it
/// won't be hashed or saved. See #71 and #72 for future extensions.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SimState {
    /// Current simulation tick count.
    pub tick_count: u64,
    /// Next PersistId to assign.
    pub next_persist_id: u64,
    /// PersistId of the designated player entity, if any.
    pub player: Option<u64>,
    /// Tile map width in tiles.
    pub map_width: u16,
    /// Tile map height in tiles.
    pub map_height: u16,
    /// Tile discriminants row-major (y outer, x inner).
    pub tiles: Vec<u8>,
    /// All entities with PersistId, sorted by id ascending.
    pub entities: Vec<EntityRecord>,
    /// Queued move intents (dx, dy).
    pub input_buffer: Vec<(i16, i16)>,
}

impl SimState {
    /// Current save format version.
    pub const VERSION: u32 = 2;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sim_state_serialization_roundtrip() {
        let state = SimState {
            tick_count: 100,
            next_persist_id: 5,
            player: Some(1),
            map_width: 10,
            map_height: 10,
            tiles: vec![0; 100],
            entities: vec![
                EntityRecord {
                    id: 1,
                    position: Some((5, 5)),
                    player: true,
                    crew: false,
                    item: None,
                    inventory: None,
                    layer: 2,
                },
                EntityRecord {
                    id: 2,
                    position: Some((6, 5)),
                    player: false,
                    crew: true,
                    item: None,
                    inventory: None,
                    layer: 1,
                },
                EntityRecord {
                    id: 3,
                    position: Some((7, 5)),
                    player: false,
                    crew: false,
                    item: Some(ItemRecord {
                        item_type_id: 1,
                        stack_count: 5,
                        max_stack: 10,
                    }),
                    inventory: None,
                    layer: 0,
                },
            ],
            input_buffer: vec![(1, 0), (0, 1)],
        };

        let ron = ron::ser::to_string(&state).unwrap();
        let parsed: SimState = ron::de::from_str(&ron).unwrap();
        assert_eq!(state, parsed);
    }
}
