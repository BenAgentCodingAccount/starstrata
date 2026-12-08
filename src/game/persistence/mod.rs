//! Saving, loading and hashing an engine: `GameEngine::sim_state`,
//! `GameEngine::from_sim_state`, `GameEngine::canonical_hash`, and the
//! grid and level save records (`grids`). Derived state (power, light) is rebuilt after a
//! load, never saved.

use bevy_ecs::world::World;
pub use commands::CommandRecord;
use commands::{command_from_record, command_record};

use crate::game::construction::{ConstructionSite, SiteAction};
use crate::game::engine::{DesignatedPlayer, GameEngine, NextPersistId};
use crate::game::grid::{GridId, Grids};
use crate::game::lighting::LightState;
use crate::game::rng::SimRng;
use crate::game::schedule::{default_schedule, with_grids, TickCommands, TickCount};
use crate::game::state::RoutineRecord;
use crate::game::systems::PowerState;
use crate::game::world::{
    Decoration, MoveSpeed, OpenedDoor, Path, Position, Routine, StepCooldown, WorkingOn,
};

mod commands;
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
        use crate::game::state::{EntityRecord, ItemRecord, SimState};
        use crate::game::world::{
            Heading, Item, ItemContainer, MoveSpeed, OpenedDoor, Path, PersistId, Position,
            StepCooldown,
        };

        // Every entity with a PersistId. bevy_ecs takes at most 15 elements
        // per `QueryData` tuple, so the rest are in a nested tuple.
        let mut query = self.ecs.query::<(
            (
                &PersistId,
                Option<&Position>,
                Option<&crate::game::test_room::Player>,
                Option<&crate::game::test_room::Crew>,
                Option<&Item>,
                Option<&Heading>,
                Option<&Path>,
                Option<&MoveSpeed>,
                Option<&StepCooldown>,
                Option<&OpenedDoor>,
                Option<&crate::game::world::CrewRole>,
                Option<&Routine>,
                Option<&crate::game::world::Decoration>,
                Option<&crate::game::construction::ConstructionSite>,
                Option<&WorkingOn>,
            ),
            (
                Option<&ItemContainer>,
                Option<&crate::game::world::Piloting>,
                Option<&crate::game::defs::StatOverrides>,
            ),
        )>();
        let mut entity_records: Vec<_> = query
            .iter(&self.ecs)
            .map(
                |(
                    (
                        persist_id,
                        position,
                        player,
                        crew,
                        item,
                        facing,
                        path,
                        move_speed,
                        step_cooldown,
                        opened_door,
                        crew_role,
                        routine,
                        decoration,
                        construction_site,
                        working_on,
                    ),
                    (container, piloting, overrides),
                )| {
                    let pos = position.map(|p| (p.grid.0, p.x, p.y, p.z));
                    let is_player = player.is_some();
                    let is_crew = crew.is_some();
                    let item_record = item.map(|i| ItemRecord {
                        item_type_id: i.item_type_id,
                        stack_count: i.stack_count,
                        max_stack: i.max_stack,
                    });
                    // Check for inventory
                    let inventory = container.map(|container| {
                        container
                            .inventory
                            .slots
                            .iter()
                            .map(|slot| {
                                slot.map(|i| ItemRecord {
                                    item_type_id: i.item_type_id,
                                    stack_count: i.stack_count,
                                    max_stack: i.max_stack,
                                })
                            })
                            .collect()
                    });
                    let facing_record = facing.copied();
                    let path_record =
                        path.map(|p| p.0.iter().copied().map(position_record).collect());
                    let move_speed_record = move_speed.map(|m| m.ticks_per_step);
                    let step_cooldown_record = step_cooldown.map(|s| s.0);
                    let opened_door_record = opened_door.map(|o| o.0.map(position_record));
                    let crew_role_record = crew_role.map(|r| r.0 as u8);
                    let routine_record = routine.map(|r| RoutineRecord {
                        def_index: r.def_index,
                        phase: match r.phase {
                            crate::game::routine::Phase::Home => 0,
                            crate::game::routine::Phase::Work => 1,
                        },
                        phase_ticks_left: r.phase_ticks_left,
                        idle_ticks_left: r.idle_ticks_left,
                        replan_ticks_left: r.replan_ticks_left,
                    });
                    let decoration_record = decoration.map(|d| d.kind);
                    let construction_site_record = construction_site.map(|s| s.action.as_u8());
                    let construction_progress_record = construction_site.map(|s| s.progress);
                    let working_on_record = working_on.map(|w| position_record(w.0));
                    let piloting = piloting.map(|p| {
                        (
                            p.grid.0, p.z, p.helm.0, p.helm.1, p.forward, p.strafe, p.turn,
                        )
                    });
                    let overrides = overrides.cloned();

                    EntityRecord {
                        id: persist_id.0,
                        position: pos,
                        player: is_player,
                        crew: is_crew,
                        item: item_record,
                        inventory,
                        facing: facing_record,
                        path: path_record,
                        move_speed: move_speed_record,
                        step_cooldown: step_cooldown_record,
                        opened_door: opened_door_record,
                        crew_role: crew_role_record,
                        routine: routine_record,
                        decoration: decoration_record,
                        construction_site: construction_site_record,
                        construction_progress: construction_progress_record,
                        working_on: working_on_record,
                        piloting,
                        overrides,
                    }
                },
            )
            .collect();

        // Sort by id ascending
        entity_records.sort_by_key(|e| e.id);
        let entities = entity_records;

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
        use crate::game::world::{CrewRole, Item, ItemContainer, PersistId, Position, Routine};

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
        validate::check_entities(state, &grids)?;

        let schedule = default_schedule();

        let mut ecs = World::new();
        ecs.insert_resource(state.defs.clone());
        ecs.insert_resource(NextPersistId(state.next_persist_id));
        ecs.insert_resource(SimRng::new(state.rng_state));

        let mut player_entity = None;

        for entity_record in &state.entities {
            // An entity saved with no position (one held, not placed) gets
            // none back: it is never put on a map.
            let entity = match entity_record.position {
                Some((grid, x, y, z)) => ecs.spawn(Position::new(GridId(grid), x, y, z)).id(),
                None => ecs.spawn_empty().id(),
            };

            // Add PersistId
            ecs.entity_mut(entity).insert(PersistId(entity_record.id));

            // The player is the entity `state.player` names, and only it
            // gets the marker (`entity_record.player` says the same thing).
            if state.player == Some(entity_record.id) {
                ecs.entity_mut(entity)
                    .insert(crate::game::test_room::Player);
                player_entity = Some(entity);
            }

            // Add Crew marker
            if entity_record.crew {
                ecs.entity_mut(entity).insert(crate::game::test_room::Crew);
            }

            // Add Item
            if let Some(item_record) = &entity_record.item {
                ecs.entity_mut(entity).insert(Item {
                    item_type_id: item_record.item_type_id,
                    stack_count: item_record.stack_count,
                    max_stack: item_record.max_stack,
                });
            }

            // Add Inventory if present
            if let Some(inventory) = &entity_record.inventory {
                let mut item_container = ItemContainer::new(inventory.len());
                for (i, slot) in inventory.iter().enumerate() {
                    if let Some(item_record) = slot {
                        item_container.inventory.slots[i] = Some(Item {
                            item_type_id: item_record.item_type_id,
                            stack_count: item_record.stack_count,
                            max_stack: item_record.max_stack,
                        });
                    }
                }
                ecs.entity_mut(entity).insert(item_container);
            }

            // Add Heading
            if let Some(heading) = entity_record.facing {
                ecs.entity_mut(entity).insert(heading);
            }

            // Add Decoration
            if let Some(overrides) = &entity_record.overrides {
                ecs.entity_mut(entity).insert(overrides.clone());
            }
            if let Some(kind) = entity_record.decoration {
                ecs.entity_mut(entity).insert(Decoration { kind });
            }

            // Add ConstructionSite
            // Checked by `check_entities`.
            if let Some(action) = entity_record
                .construction_site
                .and_then(SiteAction::from_u8)
            {
                let progress = entity_record.construction_progress.unwrap_or(0);
                ecs.entity_mut(entity)
                    .insert(ConstructionSite { action, progress });
            }

            // Add WorkingOn
            if let Some(site) = entity_record.working_on {
                ecs.entity_mut(entity)
                    .insert(WorkingOn(position_from_record(site)));
            }
            if let Some((grid, z, hx, hy, forward, strafe, turn)) = entity_record.piloting {
                ecs.entity_mut(entity).insert(crate::game::world::Piloting {
                    grid: GridId(grid),
                    z,
                    helm: (hx, hy),
                    forward,
                    strafe,
                    turn,
                });
            }

            // Add Path
            if let Some(path) = &entity_record.path {
                let steps = path.iter().copied().map(position_from_record).collect();
                ecs.entity_mut(entity).insert(Path(steps));
            }
            // Add MoveSpeed
            if let Some(ticks_per_step) = entity_record.move_speed {
                ecs.entity_mut(entity).insert(MoveSpeed { ticks_per_step });
            }
            // Add StepCooldown
            if let Some(cooldown) = entity_record.step_cooldown {
                ecs.entity_mut(entity).insert(StepCooldown(cooldown));
            }
            // Add OpenedDoor
            if let Some(opened_door) = entity_record.opened_door {
                ecs.entity_mut(entity)
                    .insert(OpenedDoor(opened_door.map(position_from_record)));
            }
            // Add CrewRole
            if let Some(role) = entity_record.crew_role {
                let role = match role {
                    0 => crate::game::routine::CrewRole::Engineer,
                    _ => crate::game::routine::CrewRole::Quartermaster,
                };
                ecs.entity_mut(entity).insert(CrewRole(role));
            }
            // Add Routine
            if let Some(r) = entity_record.routine.as_ref() {
                let phase = match r.phase {
                    0 => crate::game::routine::Phase::Home,
                    _ => crate::game::routine::Phase::Work,
                };
                ecs.entity_mut(entity).insert(Routine {
                    def_index: r.def_index,
                    phase,
                    phase_ticks_left: r.phase_ticks_left,
                    idle_ticks_left: r.idle_ticks_left,
                    replan_ticks_left: r.replan_ticks_left,
                });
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

/// A position in the save: `(grid, x, y, z)`.
fn position_record(p: Position) -> (u16, u16, u16, i16) {
    (p.grid.0, p.x, p.y, p.z)
}

/// The position a save record holds ([`position_record`] backwards).
fn position_from_record((g, x, y, z): (u16, u16, u16, i16)) -> Position {
    Position::new(GridId(g), x, y, z)
}

#[cfg(test)]
mod tests;
