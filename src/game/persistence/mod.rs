//! Saving, loading and hashing an engine: `GameEngine::sim_state`,
//! `GameEngine::from_sim_state`, `GameEngine::canonical_hash`, and the
//! grid and level save records (`grids`). Derived state (power, light) is rebuilt after a
//! load, never saved.

use bevy_ecs::world::World;
pub use commands::CommandRecord;

use crate::game::crafting::ItemVariants;
use crate::game::engine::{GameEngine, NextPersistId, PossessedActor};
use crate::game::grid::Grids;
use crate::game::lighting::LightState;
use crate::game::orders::TickCommands;
use crate::game::rng::SimRng;
use crate::game::schedule::{default_schedule, with_grids, TickCount};
use crate::game::systems::PowerState;

mod carried;
mod commands;
mod components;
mod grids;
mod hash;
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
    /// state: FNV-1a over the raw fields of `sim_state()` (entities, tiles,
    /// tile states, input buffer, tick count and the rest), streamed with no
    /// text in between ([`hash::hash_of`]). Covers exactly what a save keeps.
    pub fn canonical_hash(&self) -> u64 {
        hash::hash_of(&self.sim_state())
    }

    /// Returns the canonical simulation state for hashing and saving.
    ///
    /// This includes all entities with PersistId, sorted by id ascending.
    pub fn sim_state(&self) -> crate::game::state::SimState {
        use crate::game::state::{EntityRecord, SimState};
        use crate::game::world::PersistId;

        // Every entity with a PersistId, by id ascending, with each saved
        // component its codec writes.
        let mut entities: Vec<EntityRecord> = crate::game::read::with::<PersistId>(&self.ecs)
            .map(|(entity, id)| EntityRecord {
                id: id.0,
                components: components::save_components(&self.ecs, &entity),
            })
            .collect();
        entities.sort_unstable_by_key(|e| e.id);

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
            input_buffer: self
                .orders
                .iter()
                .map(|(actor, command)| CommandRecord { actor, command })
                .collect(),
            activity: self.activity().clone(),
            alerts: self.alert_log().clone(),
            system_map: self.sector_map().clone(),
            alarm: self.alarm(),
            item_variants: self.ecs.resource::<ItemVariants>().clone(),
            trade: self.ecs.resource::<crate::game::trade::Trade>().clone(),
            first_free_grid: self.grids().first_free,
            meteoroids: self
                .ecs
                .resource::<crate::game::meteoroids::Meteoroids>()
                .clone(),
            raids: self
                .ecs
                .get_resource::<crate::game::raid::Raids>()
                .cloned()
                .unwrap_or_default(),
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

        if let Some(why) = state.system_map.fault() {
            return Err(validate::bad(why));
        }
        let mut grids = Grids::new();
        grids.first_free = state.first_free_grid;
        for record in &state.grids {
            grids
                .insert(grid_from_record(record, &state.defs, &state.system_map)?)
                .map_err(|e| validate::bad(format!("{e} {}", record.id)))?;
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
            if grids.sector_of(parent) != grids.sector_of(child) {
                return Err(validate::bad(format!(
                    "grids {} and {} are docked, but in different sectors",
                    parent.0, child.0
                )));
            }
            grids.docks.add(*link).map_err(|why| {
                validate::bad(format!("dock of grid {} to {}: {why}", child.0, parent.0))
            })?;
        }
        crate::game::dock::drop_broken_links(&mut grids);
        validate::check_entities(state)?;
        validate::check_variants(state)?;
        carried::check_carried(state)?;

        let schedule = default_schedule();

        let mut ecs = World::new();
        ecs.insert_resource(state.defs.clone());
        ecs.insert_resource(state.system_map.clone());
        ecs.insert_resource(crate::game::defence::Alarm(state.alarm));
        ecs.insert_resource(state.raids.clone());
        ecs.insert_resource(state.meteoroids.clone());
        ecs.insert_resource(state.trade.clone());
        ecs.insert_resource(state.item_variants.clone());
        ecs.insert_resource(NextPersistId(state.next_persist_id));
        ecs.insert_resource(SimRng::new(state.rng_state));

        let mut player_entity = None;

        // Every entity first, so a record can name any other (`Contents`,
        // `Equipment`).
        let ids: std::collections::BTreeMap<u64, bevy_ecs::entity::Entity> = state
            .entities
            .iter()
            .map(|record| (record.id, ecs.spawn(PersistId(record.id)).id()))
            .collect();
        for (&id, &entity) in &ids {
            crate::game::persist_index::note(&mut ecs, id, entity);
        }
        let ctx = components::LoadContext {
            grids: &grids,
            defs: &state.defs,
            sectors: &state.system_map,
            ids: &ids,
        };
        for record in &state.entities {
            let mut entity = ecs.entity_mut(ids[&record.id]);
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

        crate::game::storage::note_kinds(&mut ecs, &grids);
        ecs.insert_resource(PossessedActor(player_entity));
        ecs.insert_resource(grids);
        ecs.insert_resource(TickCount(state.tick_count));
        ecs.insert_resource(TickCommands::default());
        ecs.insert_resource(state.activity.clone());
        ecs.insert_resource(state.alerts.clone());
        let orders = commands::load_queues(&state.input_buffer, &ids)?;

        let mut engine = Self {
            ecs,
            orders,
            schedule,
            debug: false,
            view: None,
        };

        crate::game::controls::restore(&mut engine.ecs);
        engine.rebuild_power_status();
        engine.rebuild_light_map();
        Ok(engine)
    }
}

#[cfg(test)]
mod tests;
