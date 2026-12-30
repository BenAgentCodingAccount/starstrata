//! Game engine core: deterministic tick-based simulation with bevy_ecs.
//!
//! Pure simulation layer — no rendering, no input libraries, no delta time.
//! See AGENTS.md Rule #1 and #2.
//!
//! Determinism: `HashMap` and `HashSet` are for lookups only. Their
//! iteration order changes from run to run, so iterating one is a clippy
//! error in this module tree (`iter_over_hash_type`). Iterate a `BTreeMap`,
//! a `BTreeSet` or a sorted `Vec` instead. Likewise, `Query::iter` order is
//! not stable across save and load: sort by `PersistId` (or position)
//! before order can change the result.

#![deny(clippy::iter_over_hash_type)]

pub mod action;
pub mod activity;
pub mod ai;
pub mod airlock;
pub mod alert_log;
pub mod allegiance;
pub mod atmosphere;
pub mod attack;
pub mod blueprint;
pub mod breach;
pub mod building;
pub mod clock;
pub mod collapse;
pub mod collision;
pub mod construction;
pub(crate) mod controls;
pub mod crafting;
pub mod defence;
pub mod defs;
pub mod demo_levels;
pub mod demo_scene;
pub mod dock;
pub mod engine;
pub mod equipment;
pub mod fabricator;
pub mod facing;
pub mod farming;
pub mod fast_hash;
pub mod fire;
pub mod fixtures;
pub mod front;
pub mod fun;
pub mod grid;
pub mod guns;
pub mod heading;
pub mod home;
pub mod items;
pub mod jobs;
pub mod laid_nets;
pub mod left_alone;
pub mod level;
pub mod lighting;
pub mod look;
pub mod looting;
pub mod machine_log;
pub mod medical;
pub mod melee;
pub mod meteoroids;
pub mod mining;
pub mod mood;
pub mod morale;
pub mod names;
pub mod objects;
pub mod orders;
pub mod pathfinding;
pub mod pawn_orders;
pub mod people;
pub(crate) mod persist_index;
pub mod persistence;
pub mod pipes;
pub mod power;
pub mod pull;
pub mod raid;
pub mod read;
pub mod refining;
pub mod remains;
pub mod repair;
pub mod reservations;
pub mod rng;
pub mod routine;
mod scene;
pub mod schedule;
pub mod sector;
pub mod sensors;
pub mod shipyard;
pub mod sight;
pub mod signals;
pub mod skills;
pub mod sleep;
pub mod sound;
pub mod spacewalk;
pub mod spacing;
pub mod spots;
pub mod state;
pub mod stocking;
pub mod storage;
pub mod structure_damage;
pub mod subfloor;
pub mod survivors;
pub mod switching;
pub mod systems;
pub mod test_room;
#[cfg(test)]
pub(crate) mod test_support;
pub mod thrust;
mod tile_set;
pub mod trade;
pub mod traits;
pub mod trig;
pub mod turrets;
pub mod vertical;
pub mod view;
pub mod visitors;
pub mod workplace;
pub mod world;
pub mod worth;

// Re-export core types for convenient imports.
pub use action::{PlayerAction, PlayerActionKind};
pub use construction::{ConstructionSite, SiteAction, Structure};
pub use defs::{Defs, Stat, StatOverrides, Use};
pub use demo_scene::{
    setup_demo_scene, DemoScene, STATION_MAX_X, STATION_MAX_Y, STATION_MIN_X, STATION_MIN_Y,
};
pub use engine::GameEngine;
pub use grid::{Grid, GridId, GridTransform, GridVelocity, Grids, TRANSFORM_UNITS_PER_TILE};
pub use items::{item_kind, item_of_kind};
pub use look::{LookCrew, LookDecoration, LookItem, LookNetwork, TileLook};
pub use orders::{ActorCommand, TickCommands};
pub use schedule::TickCount;
pub use state::{ComponentRecord, EntityRecord, ItemRecord, PlaceRecord, SimState};
pub use test_room::{setup_test_room, Crew, Player};
pub use world::{
    discriminant_to_tile, Decoration, Heading, Item, MoveIntent, PersistId, PlayerCommand,
    Position, TileKind, TileMap, TileState, WorkingOn,
};

/// Spawn an entity with a `PersistId` assigned from the `NextPersistId` resource.
///
/// This is the preferred way to spawn entities that need persistent identity
/// across save/load cycles. The entity will be assigned the next available
/// `PersistId`, and the counter will be incremented.
///
/// Requires the `NextPersistId` resource to be present in the world (inserted
/// by `GameEngine::new`).
pub fn spawn_with_id(
    world: &mut bevy_ecs::world::World,
    bundle: impl bevy_ecs::bundle::Bundle,
) -> bevy_ecs::entity::Entity {
    let next_id = {
        let mut next_id = world
            .get_resource_mut::<crate::game::engine::NextPersistId>()
            .expect("NextPersistId resource not found");
        let id = next_id.0;
        next_id.0 += 1;
        id
    };
    let entity = world
        .spawn((bundle, crate::game::world::PersistId(next_id)))
        .id();
    persist_index::note(world, next_id, entity);
    entity
}
