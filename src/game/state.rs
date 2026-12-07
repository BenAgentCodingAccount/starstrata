//! Canonical simulation state for hashing and saving.
//!
//! This module contains the `SimState` struct which represents the complete
//! canonical state of the simulation. It is used for both hashing and
//! save/load operations.

use serde::{Deserialize, Serialize};

/// Record of a tile state (door/airlock) in the simulation state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TileStateRecord {
    /// X coordinate.
    pub x: u16,
    /// Y coordinate.
    pub y: u16,
    /// Kind: 0 = door, 1 = airlock.
    pub kind: u8,
    /// For door: true = open; for airlock: true = unsealed (open).
    pub value: bool,
}

/// Record of an entity in the simulation state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EntityRecord {
    /// Persistent entity identifier.
    pub id: u64,
    /// Entity position as `(grid, x, y, z)`, if it has a Position component.
    /// SAVE_VERSION 16+: holds the level `z`. `None` loads as an entity
    /// with no position: one is never made up.
    pub position: Option<(u16, u16, u16, i16)>,
    /// Whether this entity has the `Player` marker. Loading designates
    /// `SimState::player` instead, which names the same entity.
    pub player: bool,
    /// Whether this entity is a crew member.
    pub crew: bool,
    /// Item data if this entity is an item.
    pub item: Option<ItemRecord>,
    /// Inventory contents if this entity has an inventory.
    pub inventory: Option<Vec<Option<ItemRecord>>>,
    /// Unused: always saved as 0 and ignored on load. Drop it at the next
    /// `SAVE_VERSION` bump.
    pub layer: u8,
    /// Heading, if this entity has one (characters always do).
    /// SAVE_VERSION 15+: a `Heading`, was `(dx, dy)`.
    pub facing: Option<crate::game::heading::Heading>,
    /// Remaining path steps, each `(grid, x, y, z)`, if this entity is a
    /// crew member with a path. SAVE_VERSION 16+: holds the level `z`.
    pub path: Option<Vec<(u16, u16, u16, i16)>>,
    /// Ticks per step if this entity is a crew member.
    pub move_speed: Option<u16>,
    /// Ticks until the crew member's next step is allowed.
    pub step_cooldown: Option<u16>,
    /// Door this crew member opened and must close, if any, as `(grid, x,
    /// y, z)`. SAVE_VERSION 18+: holds the grid and level.
    pub opened_door: Option<Option<(u16, u16, u16, i16)>>,
    /// Crew role, if this entity is a crew member.
    pub crew_role: Option<u8>,
    /// Crew routine state, if this entity is a crew member with a routine.
    pub routine: Option<RoutineRecord>,
    /// Decoration kind if this entity is a decoration (e.g., reactor).
    pub decoration: Option<u16>,
    /// Construction site action (as `u8` encoding) if this entity is a site.
    pub construction_site: Option<u8>,
    /// Construction site progress ticks if this entity is a site.
    pub construction_progress: Option<u16>,
    /// Site the player is working on, if any, as `(grid, x, y, z)`.
    /// SAVE_VERSION 18+: holds the grid and level.
    pub working_on: Option<(u16, u16, u16, i16)>,
    /// The helm the player is flying from, if any, as `(grid, helm z,
    /// helm x, helm y, forward, strafe, turn)`. SAVE_VERSION 12+; the helm's
    /// level since 16.
    pub piloting: Option<(u16, i16, u16, u16, i8, i8, i8)>,
    /// Stats this entity has that differ from its definition, if any.
    /// SAVE_VERSION 13+.
    pub overrides: Option<crate::game::defs::StatOverrides>,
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

/// Record of a crew member's routine state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoutineRecord {
    /// Index into the routine table.
    pub def_index: u8,
    /// Current phase: 0 = Home, 1 = Work.
    pub phase: u8,
    /// Ticks left in the current phase before flipping.
    pub phase_ticks_left: u32,
    /// Ticks left idling at the current spot before wandering.
    pub idle_ticks_left: u32,
    /// Ticks left before replanning after a failed path search.
    pub replan_ticks_left: u32,
}

/// One grid (station or ship) in a save: its place in space and its levels.
///
/// Power and light are derived each tick and are not saved.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GridRecord {
    /// Grid id (`GridId`).
    pub id: u16,
    /// `GridTransform` as `(x, y, angle, world level)`. SAVE_VERSION 16+:
    /// holds the world level.
    pub transform: (i64, i64, u16, i16),
    /// Whether the grid is anchored (cannot move).
    pub anchored: bool,
    /// `GridVelocity` as `(x, y, angle)`. SAVE_VERSION 12+.
    pub velocity: (i64, i64, i16),
    /// The `z` of `levels[0]`. SAVE_VERSION 16+.
    pub lowest: i16,
    /// Every level, lowest first, all the same size. SAVE_VERSION 16+: the
    /// tile fields below were on the grid record before.
    pub levels: Vec<LevelRecord>,
}

/// One level of a grid in a save: its tiles and air.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LevelRecord {
    /// Tiles whose stats differ from their definitions. SAVE_VERSION 13+.
    pub tile_overrides: std::collections::BTreeMap<(u16, u16), crate::game::grid::TileOverride>,
    /// Tiles not at the default heading (south), by `(x, y)`. SAVE_VERSION 15+.
    pub tile_headings: std::collections::BTreeMap<(u16, u16), crate::game::heading::Heading>,
    /// Tile map width in tiles.
    pub map_width: u16,
    /// Tile map height in tiles.
    pub map_height: u16,
    /// Tile discriminants row-major (y outer, x inner).
    pub tiles: Vec<u8>,
    /// Level-wide underlay: 0 = Ground, 1 = Space, 2 = Open (SAVE_VERSION 17+).
    pub underlay: u8,
    /// Subfloor flag per tile, row-major, `width * height` long.
    pub subfloor: Vec<bool>,
    /// Atmosphere: per-gas amounts, row-major, `GAS_COUNT * width * height` long.
    /// Each gas has its own contiguous array.
    pub atmos_amounts: Vec<Vec<u32>>,
    /// Atmosphere: temperatures, row-major, `width * height` long.
    /// Kept for display/maths; the authoritative temperature is derived from energy.
    pub atmos_temperatures: Vec<u32>,
    /// Atmosphere: exact energy per tile (E = n * T), row-major, `width * height` long.
    /// This is the stored quantity that makes save/load deterministic for mixed temperatures.
    /// SAVE_VERSION 6+.
    pub atmos_energy: Vec<u64>,
    /// Door and airlock states (sorted by y, then x).
    pub tile_states: Vec<TileStateRecord>,
}

/// Canonical simulation state for hashing and saving.
///
/// This struct contains the complete state of the simulation that is
/// relevant for determinism. It is used by both `canonical_hash()` and
/// the save/load system.
///
/// **Important**: Any new simulation component must be added here, or it
/// won't be hashed or saved.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SimState {
    /// The definitions this game started with (the stats of every kind of
    /// thing): a save keeps them, so editing `assets/defs/` changes new
    /// games only. SAVE_VERSION 13+.
    pub defs: crate::game::defs::Defs,
    /// Current simulation tick count.
    pub tick_count: u64,
    /// Next PersistId to assign.
    pub next_persist_id: u64,
    /// Current state of the simulation RNG (`SimRng`). Part of the canonical
    /// state: hashed by `canonical_hash()` and preserved by save/load so runs
    /// replay identically.
    pub rng_state: u64,
    /// PersistId of the designated player entity, if any.
    pub player: Option<u64>,
    /// Every grid (station or ship), in id order.
    pub grids: Vec<GridRecord>,
    /// Every dock link, sorted by child grid id.
    pub docks: Vec<crate::game::dock::DockLink>,
    /// All entities with PersistId, sorted by id ascending.
    pub entities: Vec<EntityRecord>,
    /// Queued player commands, each as `(code, a, b)`: see
    /// `persistence::commands` for the codes. The numbers are `i64`, so a
    /// `PickUp`'s `u64` item id is kept whole. Saves are RON text, so saves
    /// written with the older `i16` numbers read the same.
    pub input_buffer: Vec<crate::game::persistence::CommandRecord>,
}

impl SimState {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sim_state_serialization_roundtrip() {
        let state = SimState {
            defs: crate::game::defs::Defs::builtin().clone(),
            tick_count: 100,
            next_persist_id: 5,
            rng_state: 0,
            player: Some(1),
            grids: vec![GridRecord {
                id: 0,
                transform: (0, 0, 0, 0),
                anchored: true,
                velocity: (0, 0, 0),
                lowest: 0,
                levels: vec![LevelRecord {
                    tile_overrides: Default::default(),
                    tile_headings: Default::default(),
                    map_width: 10,
                    map_height: 10,
                    tiles: vec![0; 100],
                    underlay: 0,
                    subfloor: vec![false; 100],
                    atmos_amounts: vec![vec![0; 100]; crate::game::atmosphere::GAS_COUNT],
                    atmos_temperatures: vec![0; 100],
                    atmos_energy: vec![0; 100],
                    tile_states: vec![TileStateRecord {
                        x: 3,
                        y: 4,
                        kind: 0,
                        value: true,
                    }],
                }],
            }],
            docks: vec![],
            entities: vec![
                EntityRecord {
                    id: 1,
                    position: Some((0, 5, 5, 0)),
                    player: true,
                    crew: false,
                    item: None,
                    inventory: None,
                    layer: 2,
                    facing: Some(crate::game::heading::Heading::S),
                    path: None,
                    move_speed: None,
                    step_cooldown: None,
                    opened_door: None,
                    crew_role: None,
                    routine: None,
                    decoration: None,
                    construction_site: None,
                    construction_progress: None,
                    working_on: None,
                    piloting: None,
                    overrides: None,
                },
                EntityRecord {
                    id: 2,
                    position: Some((0, 6, 5, 0)),
                    player: false,
                    crew: true,
                    item: None,
                    inventory: None,
                    layer: 1,
                    facing: None,
                    path: None,
                    move_speed: None,
                    step_cooldown: None,
                    opened_door: None,
                    crew_role: None,
                    routine: None,
                    decoration: None,
                    construction_site: None,
                    construction_progress: None,
                    working_on: None,
                    piloting: None,
                    overrides: None,
                },
                EntityRecord {
                    id: 3,
                    position: Some((0, 7, 5, 0)),
                    player: false,
                    crew: false,
                    item: Some(ItemRecord {
                        item_type_id: 1,
                        stack_count: 5,
                        max_stack: 10,
                    }),
                    inventory: None,
                    layer: 0,
                    facing: None,
                    path: None,
                    move_speed: None,
                    step_cooldown: None,
                    opened_door: None,
                    crew_role: None,
                    routine: None,
                    decoration: None,
                    construction_site: None,
                    construction_progress: None,
                    working_on: None,
                    piloting: None,
                    overrides: None,
                },
            ],
            input_buffer: vec![(0, 1, 0), (1, 0, 0), (2, 0, 0), (3, 0, 0)],
        };

        let ron = ron::ser::to_string(&state).unwrap();
        let parsed: SimState = ron::de::from_str(&ron).unwrap();
        assert_eq!(state, parsed);
    }
}
