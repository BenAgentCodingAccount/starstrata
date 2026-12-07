//! The interact system: doors, airlocks and machines.

use std::collections::VecDeque;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::construction::ConstructionSite;
use crate::game::engine::DesignatedPlayer;
use crate::game::grid::Grids;
use crate::game::schedule::TickSystem;
use crate::game::systems::Notice;
use crate::game::world::{
    Facing, Piloting, PlayerCommand, Position, TileKind, TileState, WorkingOn,
};

/// Interaction system: processes `PlayerCommand::Interact`.
///
/// Looks at the tile at player position + facing:
/// - Door: toggles open/closed (cannot close if entity on tile)
/// - Airlock: toggles sealed/unsealed (cannot seal if entity on tile)
/// - Helm (on the player's own grid): takes it (`Piloting`)
/// - Other: no effect
pub struct InteractSystem;

impl TickSystem for InteractSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        match input_buffer.pop_front() {
            Some(PlayerCommand::Interact) => (),
            Some(other) => {
                input_buffer.push_front(other);
                return;
            }
            None => return,
        };

        let designated_player = world.get_resource::<DesignatedPlayer>();
        let Some(designated_player) = designated_player else {
            return;
        };
        let Some(player_entity) = designated_player.0 else {
            return;
        };

        let Some(player_pos) = world.get::<Position>(player_entity).copied() else {
            return;
        };
        let Some(facing) = world.get::<Facing>(player_entity).copied() else {
            return;
        };

        // The faced tile; out of a docked port, the port across the dock.
        let Some(target) = grids.docks.neighbour(player_pos, (facing.0, facing.1)) else {
            return; // out of bounds
        };
        let (tx, ty) = target.xy();
        let gid = target.grid;
        let Some(grid) = grids.get_mut(gid) else {
            return;
        };
        let tile_map = &mut grid.tile_map;

        let Some(tile_kind) = tile_map.tile(tx, ty) else {
            return;
        };

        // If there's a construction site on the faced tile, work on it
        // instead of toggling a door or machine.
        // (Work happens on the player's own grid only.)
        let site_on_tile = gid == player_pos.grid
            && world
                .query::<(&Position, &ConstructionSite)>()
                .iter(world)
                .any(|(pos, _)| pos.is_at(gid, tx, ty));
        if site_on_tile {
            world.entity_mut(player_entity).insert(WorkingOn(tx, ty));
            return;
        }

        // A helm on the player's own grid: take it.
        if tile_kind == TileKind::Helm && gid == player_pos.grid {
            world
                .entity_mut(player_entity)
                .insert(Piloting::new(gid, (tx, ty)));
            world.insert_resource(Notice("At the helm"));
            return;
        }

        let Some(mut state) = tile_map.state(tx, ty) else {
            // No state: a Machine with no state counts as on, so E switches
            // it off. Other tile kinds do nothing.
            if tile_kind == TileKind::Machine {
                let _ = tile_map.set_state(tx, ty, TileState::Machine { on: false });
            }
            return;
        };

        // Check if there's an entity on the target tile
        let mut entity_on_tile = false;
        let mut query = world.query::<(Entity, &Position)>();
        for (_entity, pos) in query.iter(world) {
            if pos.is_at(gid, tx, ty) {
                entity_on_tile = true;
                break;
            }
        }

        match tile_kind {
            TileKind::Door => {
                if let TileState::Door { open } = state {
                    if open {
                        // Try to close - fail if entity on tile
                        if !entity_on_tile {
                            state = TileState::Door { open: false };
                            let _ = tile_map.set_state(tx, ty, state);
                        }
                    } else {
                        // Open the door
                        state = TileState::Door { open: true };
                        let _ = tile_map.set_state(tx, ty, state);
                    }
                }
            }
            TileKind::Airlock => {
                if let TileState::Airlock { sealed } = state {
                    // Toggle sealed state
                    let new_sealed = !sealed;
                    // Cannot seal if entity on tile
                    if new_sealed && entity_on_tile {
                        return;
                    }
                    state = TileState::Airlock { sealed: new_sealed };
                    let _ = tile_map.set_state(tx, ty, state);
                }
            }
            TileKind::Machine => {
                let new_on = match state {
                    TileState::Machine { on } => !on,
                    _ => false,
                };
                let _ = tile_map.set_state(tx, ty, TileState::Machine { on: new_on });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::test_support::*;

    #[test]
    fn airlock_blocks_and_interact_unseals() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (115, 90) - just west of the Airlock at (116, 90)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 115;
                pos.y = 90;
            }
        }

        // Try to move right into the Airlock at (116, 90) - should be blocked
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position::primary(115, 90)));
        assert!(engine.tile_map().is_blocked(116, 90));

        // Face right and interact to unseal
        // (facing is already right from the move attempt)
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert!(!engine.tile_map().is_blocked(116, 90));
        assert_eq!(
            engine.tile_map().state(116, 90),
            Some(crate::game::world::TileState::Airlock { sealed: false })
        );

        // Now move right should work
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position::primary(116, 90)));
    }

    #[test]
    fn interact_closes_open_door() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (103, 92) - just north of the Door at (103, 93)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 103;
                pos.y = 92;
            }
        }

        // Open the door first
        engine.enqueue_move(MoveIntent::down());
        engine.tick();
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(crate::game::world::TileState::Door { open: true })
        );

        // Interact to close it
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(crate::game::world::TileState::Door { open: false })
        );
        assert!(engine.tile_map().is_blocked(103, 93));
    }

    #[test]
    fn interact_cannot_close_door_with_entity_on_it() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (103, 92)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 103;
                pos.y = 92;
            }
        }

        // Open the door
        engine.enqueue_move(MoveIntent::down());
        engine.tick();

        // Place a crew entity on the door tile
        engine.spawn_with_id((crate::game::test_room::Crew, Position::primary(103, 93)));

        // Try to close the door by interacting (facing down)
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();

        // Door should remain open because entity is on it
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(crate::game::world::TileState::Door { open: true })
        );
    }

    #[test]
    fn interact_toggles_machine_off_and_on() {
        let mut engine = GameEngine::new_demo_scene();

        // Place player west of the machine at (95, 76), facing right.
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 94;
                pos.y = 76;
            }
            engine.ecs.entity_mut(player).insert(Facing(1, 0));
        }

        // Machine at (95, 76) starts with no state -> counts as on.
        assert_eq!(engine.tile_map().state(95, 76), None);

        // E -> off
        engine.enqueue(PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(95, 76),
            Some(TileState::Machine { on: false })
        );

        // E again -> on
        engine.enqueue(PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(95, 76),
            Some(TileState::Machine { on: true })
        );
    }

    #[test]
    fn interact_no_effect_on_floor_or_wall() {
        let mut engine = engine_with_test_room();

        // Player at (5,5), facing down (default)
        // Interact on floor tile at (5,6) - should do nothing
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        let _h1 = engine.canonical_hash();
        engine.tick();
        let h2 = engine.canonical_hash();

        // Hash should only differ by tick_count
        let mut engine2 = engine_with_test_room();
        engine2.tick();
        assert_eq!(h2, engine2.canonical_hash());
    }

    #[test]
    fn e_on_faced_door_without_site_still_toggles() {
        let mut engine = GameEngine::new_demo_scene();
        // Place player just north of the door at (103, 93), facing down.
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 103;
                pos.y = 92;
            }
        }
        // No site on the door: E toggles it.
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: true }),
            "door toggled open by E"
        );
        // No WorkingOn component.
        let player = engine.player().unwrap();
        assert!(engine
            .ecs
            .get::<crate::game::world::WorkingOn>(player)
            .is_none());
    }
}
