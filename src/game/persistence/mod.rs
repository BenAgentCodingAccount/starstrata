//! Saving, loading and hashing an engine: `GameEngine::sim_state`,
//! `GameEngine::from_sim_state`, `GameEngine::canonical_hash`, and the
//! grid and level save records (`grids`). Derived state (power, light) is rebuilt after a
//! load, never saved.

use bevy_ecs::world::World;
pub use commands::CommandRecord;
use commands::{command_from_record, command_record};

use crate::game::engine::{DesignatedPlayer, GameEngine, NextPersistId};
use crate::game::grid::{GridId, Grids};
use crate::game::lighting::LightState;
use crate::game::rng::SimRng;
use crate::game::schedule::{default_schedule, with_grids, TickCommands, TickCount};
use crate::game::systems::PowerState;

mod commands;
mod components;
mod grids;
mod validate;

pub use validate::LoadError;

use grids::{grid_from_record, grid_record};

impl GameEngine {
    /// Rebuild every level's `PowerStatus` from its tiles and decorations.
    pub(super) fn rebuild_power_status(&mut self) {
        // The same rules as every tick, docks included.
        with_grids(&mut self.ecs, |world, grids| {
            PowerState::new().run(world, grids)
        });
    }

    /// Recompute every level's derived `LightMap` from its tiles, power,
    /// reactors and (on the player's level) the player's position, by the
    /// same rules as every tick.
    pub(super) fn rebuild_light_map(&mut self) {
        with_grids(&mut self.ecs, |world, grids| {
            LightState::new().run(world, grids)
        });
    }

    /// Canonical deterministic 64-bit hash of the engine's simulation-relevant
    /// state.
    ///
    /// Computes FNV-1a hash of the RON serialization of `sim_state()`.
    /// This ensures the hash covers all canonical simulation state including
    /// entities, tiles, tile states, input buffer, and tick count.
    ///
    /// Requires mutable access for ECS query creation (does not mutate state).
    pub fn canonical_hash(&mut self) -> u64 {
        const FNV_OFFSET: u64 = 14695981039346656037;
        const FNV_PRIME: u64 = 1099511628211;

        let mut hash: u64 = FNV_OFFSET;

        let feed = |hash: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *hash ^= b as u64;
                *hash = hash.wrapping_mul(FNV_PRIME);
            }
        };

        let sim_state = self.sim_state();
        let ron_bytes = ron::ser::to_string(&sim_state)
            .expect("SimState serialization failed")
            .into_bytes();
        feed(&mut hash, &ron_bytes);

        hash
    }

    /// Returns the canonical simulation state for hashing and saving.
    ///
    /// This includes all entities with PersistId, sorted by id ascending.
    pub fn sim_state(&mut self) -> crate::game::state::SimState {
        use crate::game::state::{EntityRecord, SimState};
        use crate::game::world::PersistId;

        // Every entity with a PersistId, by id ascending, with each saved
        // component its codec writes.
        let mut ids: Vec<(u64, bevy_ecs::entity::Entity)> = self
            .ecs
            .query::<(bevy_ecs::entity::Entity, &PersistId)>()
            .iter(&self.ecs)
            .map(|(entity, id)| (id.0, entity))
            .collect();
        ids.sort_unstable_by_key(|&(id, _)| id);
        let entities = ids
            .into_iter()
            .map(|(id, entity)| EntityRecord {
                id,
                components: components::save_components(&self.ecs.entity(entity)),
            })
            .collect();

        let grids = self.grids().iter().map(grid_record).collect();

        let next_persist_id = self
            .ecs
            .get_resource::<NextPersistId>()
            .map(|r| r.0)
            .unwrap_or(1);
        let rng_state = self
            .ecs
            .get_resource::<SimRng>()
            .map(|r| r.state())
            .unwrap_or(0);
        let player_id = self
            .player()
            .and_then(|e| self.ecs.get::<crate::game::world::PersistId>(e))
            .map(|p| p.0);

        SimState {
            defs: self.defs().clone(),
            tick_count: self.tick_count(),
            next_persist_id,
            rng_state,
            player: player_id,
            grids,
            docks: self.grids().docks.links().to_vec(),
            entities,
            input_buffer: self.input_buffer.iter().map(command_record).collect(),
        }
    }

    /// Reconstruct a GameEngine from a SimState.
    ///
    /// This rebuilds the engine exactly from the canonical state, including
    /// entity components, designated player, NextPersistId, tiles, tile states,
    /// command queue, and tick count.
    ///
    /// Fails with a [`LoadError`] when the state breaks an invariant the game
    /// relies on (see [`validate`]). A dock link whose port is gone is
    /// dropped, not refused: a save made in the tick a docked airlock was
    /// deconstructed still has it, and the next tick would drop it anyway.
    pub fn from_sim_state(state: &crate::game::state::SimState) -> Result<Self, LoadError> {
        use crate::game::world::PersistId;

        let mut grids = Grids::new();
        for record in &state.grids {
            if grids.get(GridId(record.id)).is_some() {
                return Err(validate::bad(format!("two grids with id {}", record.id)));
            }
            grids.insert(grid_from_record(record)?);
        }
        if grids.is_empty() {
            return Err(validate::bad("the save has no grids"));
        }
        for link in &state.docks {
            let (parent, child) = (link.parent.grid, link.child.grid);
            if grids.get(parent).is_none() || grids.get(child).is_none() {
                return Err(validate::bad(format!(
                    "a dock names grid {} or {}, which the save does not have",
                    parent.0, child.0
                )));
            }
            grids.docks.add(*link).map_err(|why| {
                validate::bad(format!("dock of grid {} to {}: {why}", child.0, parent.0))
            })?;
        }
        crate::game::dock::drop_broken_links(&mut grids);
        validate::check_entities(state)?;

        let schedule = default_schedule();

        let mut ecs = World::new();
        ecs.insert_resource(state.defs.clone());
        ecs.insert_resource(NextPersistId(state.next_persist_id));
        ecs.insert_resource(SimRng::new(state.rng_state));

        let mut player_entity = None;

        let ctx = components::LoadContext {
            grids: &grids,
            defs: &state.defs,
        };
        for record in &state.entities {
            let mut entity = ecs.spawn(PersistId(record.id));
            for component in &record.components {
                component
                    .insert(&mut entity, &ctx)
                    .map_err(|what| validate::bad(format!("entity {}: {what}", record.id)))?;
            }
            // The player is the entity `state.player` names, and only it
            // gets the marker.
            if state.player == Some(record.id) {
                entity.insert(crate::game::test_room::Player);
                player_entity = Some(entity.id());
            }
        }

        ecs.insert_resource(DesignatedPlayer(player_entity));
        ecs.insert_resource(grids);
        ecs.insert_resource(TickCount(state.tick_count));
        ecs.insert_resource(TickCommands::default());

        let mut engine = Self {
            ecs,
            input_buffer: state
                .input_buffer
                .iter()
                .filter_map(command_from_record)
                .collect(),
            schedule,
            debug: false,
        };

        engine.rebuild_power_status();
        engine.rebuild_light_map();
        Ok(engine)
    }
}

#[cfg(test)]
mod tests;
