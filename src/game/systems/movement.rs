//! Player facing and movement systems.

use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::engine::DesignatedPlayer;
use crate::game::grid::Grids;
use crate::game::level::Level;
use crate::game::schedule::with_grids_and_commands;
use crate::game::vertical;
use crate::game::world::{Heading, MoveIntent, PlayerCommand, Position, WorkingOn};

/// Face system: processes `PlayerCommand::Face`, turning the player in place.
///
/// Runs first each tick, so a turn followed by a move or an action in the
/// queue both happen in the same tick. A direction that isn't one of the four
/// unit directions is ignored. Turning away from the tile the player is
/// working on stops the work (`WorkingOn` is removed; the site keeps its
/// progress), the same as moving. Turning to the direction already faced
/// changes nothing.
pub fn face_system(world: &mut World) {
    with_grids_and_commands(world, |world, _grids, input_buffer| {
        let (dx, dy) = match input_buffer.front() {
            Some(PlayerCommand::Face { dx, dy }) => (*dx, *dy),
            _ => return,
        };
        input_buffer.pop_front();
        if !matches!((dx, dy), (0, 1) | (0, -1) | (1, 0) | (-1, 0)) {
            return;
        }
        let Some(player_entity) = world.get_resource::<DesignatedPlayer>().and_then(|d| d.0) else {
            return;
        };
        if let (Some(mut facing), Some(heading)) = (
            world.get_mut::<Heading>(player_entity),
            Heading::from_offset(dx, dy),
        ) {
            *facing = heading;
        }
        // Stop work on a site the player no longer faces (on its level).
        let pos = world.get::<Position>(player_entity).copied();
        let working_on = world.get::<WorkingOn>(player_entity).copied();
        if let (Some(pos), Some(WorkingOn(site))) = (pos, working_on) {
            let faced = (
                i32::from(pos.x) + i32::from(dx),
                i32::from(pos.y) + i32::from(dy),
            );
            let same_level = (site.grid, site.z) == (pos.grid, pos.z);
            if !same_level || faced != (i32::from(site.x), i32::from(site.y)) {
                world.entity_mut(player_entity).remove::<WorkingOn>();
            }
        }
    });
}

/// Movement system: processes `PlayerCommand::Move` and `Climb`.
///
/// A move's target must be in bounds and not a blocking tile; otherwise the
/// intent is silently dropped. If the target is a closed Door, it opens
/// instead of moving. If the target is a sealed Airlock, nothing happens. In
/// all cases, the player's `Heading` is updated to the move direction.
///
/// A move uphill off stairs goes up them to the level above
/// ([`vertical::stairs_up`]), or nowhere when they lead nowhere. A move
/// downhill from stairs' landing goes down onto them
/// ([`vertical::stairs_down`]) where there is gravity. A climb
/// goes up or down the ladder the player stands on ([`vertical::climb`]).
/// Pops exactly one command per tick from the input buffer.
pub fn movement_system(world: &mut World) {
    with_grids_and_commands(world, |world, grids, input_buffer| {
        let command = match input_buffer.pop_front() {
            Some(PlayerCommand::Move(intent)) => intent,
            Some(PlayerCommand::Climb { up }) => {
                climb(world, grids, up);
                return;
            }
            Some(other) => {
                // Push back non-move commands for other systems
                input_buffer.push_front(other);
                return;
            }
            None => return,
        };

        // Any move command interrupts work on a site (progress is kept) and
        // steps away from a helm.
        let designated_player = world.get_resource::<DesignatedPlayer>();
        if let Some(designated_player) = designated_player {
            if let Some(player_entity) = designated_player.0 {
                let mut player = world.entity_mut(player_entity);
                let _ = player.remove::<WorkingOn>();
                let _ = player.remove::<crate::game::world::Piloting>();
            }
        }

        let designated_player = world.get_resource::<DesignatedPlayer>();
        let Some(designated_player) = designated_player else {
            return;
        };
        let Some(player_entity) = designated_player.0 else {
            return;
        };

        // Update facing to move direction (even if blocked)
        let dir = command.heading();
        if let Some(mut facing) = world.get_mut::<Heading>(player_entity) {
            *facing = dir;
        }

        // Stepping out of a docked port crosses to the port on the other
        // grid, when that one is open.
        let Some(here) = world.get::<Position>(player_entity).copied() else {
            return;
        };
        if let Some((there, dir)) = grids.docks.step_across(here, dir.offset()) {
            let open = grids
                .get(there.grid)
                .and_then(|g| g.level(there.z))
                .map(|l| !l.is_blocked(there.x, there.y))
                .unwrap_or(false);
            if open {
                world.entity_mut(player_entity).insert(there);
                let heading = Heading::from_offset(dir.0, dir.1);
                if let (Some(mut facing), Some(heading)) =
                    (world.get_mut::<Heading>(player_entity), heading)
                {
                    *facing = heading;
                }
            }
            return;
        }

        // Uphill off stairs: up to the level above, or nowhere. A closed
        // door at the top opens instead, as a step into one does.
        let up_stairs = grids
            .get(here.grid)
            .filter(|grid| vertical::climbs_stairs(grid, here, dir))
            .map(|grid| vertical::stairs_up(grid, world.resource::<Defs>(), here));
        if let Some(landing) = up_stairs {
            if let Some(landing) = landing.filter(|&l| !grids.open_closed_door(l)) {
                world.entity_mut(player_entity).insert(landing);
            }
            return;
        }

        // Downhill off a stairs' landing, with gravity: straight down onto
        // the stairs ([`vertical::stairs_down`]), not by a fall through the
        // open tile above them. Without gravity there is no walking down:
        // the step goes on over the open tile, where the player floats.
        let down_stairs = grids
            .get(here.grid)
            .filter(|grid| vertical::has_gravity(grid, here.z))
            .and_then(|_| vertical::stairs_down(grids, world.resource::<Defs>(), here, dir));
        if let Some(stairs) = down_stairs {
            world.entity_mut(player_entity).insert(stairs);
            return;
        }

        // Get the player's Position and apply movement.
        let Some(mut pos) = world.get_mut::<Position>(player_entity) else {
            return;
        };
        let Some(level) = grids.get_mut(pos.grid).and_then(|g| g.level_mut(pos.z)) else {
            return;
        };
        apply_movement(level, &mut pos, command);
    });
}

/// Climb the ladder the player stands on, up or down; nothing when it
/// joins no ladder that way. Like a move, it stops work and leaves a
/// helm.
fn climb(world: &mut World, grids: &Grids, up: bool) {
    let Some(player) = world.get_resource::<DesignatedPlayer>().and_then(|d| d.0) else {
        return;
    };
    let Some(here) = world.get::<Position>(player).copied() else {
        return;
    };
    let Some(to) = vertical::climb(grids, world.resource::<Defs>(), here, up) else {
        return;
    };
    world
        .entity_mut(player)
        .insert(to)
        .remove::<(WorkingOn, crate::game::world::Piloting)>();
}

fn apply_movement(level: &mut Level, pos: &mut Position, intent: MoveIntent) {
    let (x, y) = (pos.x, pos.y);
    let target = (
        i32::from(x) + i32::from(intent.dx()),
        i32::from(y) + i32::from(intent.dy()),
    );
    let (tx, ty) = (u16::try_from(target.0).ok(), u16::try_from(target.1).ok());
    let (tx, ty) = match (tx, ty) {
        (Some(tx), Some(ty)) => (tx, ty),
        _ => return, // out of bounds
    };

    // An object (a reactor) on the target blocks it.
    if level.blocked_by_object(tx, ty) {
        return;
    }
    // Check if target is blocked
    let blocked = level.tile_map.is_blocked(tx, ty);
    if blocked {
        // A closed door opens instead of being walked into; an airlock
        // stays sealed, a wall stays wall.
        level.tile_map.open_closed_door(tx, ty);
        return;
    }

    // Valid move - update position (on the same grid)
    pos.x = tx;
    pos.y = ty;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::test_support::*;

    #[test]
    fn player_moves_right_when_floor_ahead() {
        let mut engine = engine_with_test_room();
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position::primary(6, 5)));
        assert_eq!(engine.tick_count(), 1);
    }

    #[test]
    fn move_into_wall_is_dropped() {
        let mut engine = engine_with_test_room();
        for _ in 0..4 {
            engine.enqueue_move(MoveIntent::left());
            engine.tick();
        }
        assert_eq!(engine.player_position(), Some(Position::primary(1, 5)));
        engine.enqueue_move(MoveIntent::left());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position::primary(1, 5)));
        assert_eq!(engine.tick_count(), 5);
    }

    #[test]
    fn out_of_bounds_intent_is_dropped() {
        let mut engine = engine_with_test_room();
        for _ in 0..6 {
            engine.enqueue_move(MoveIntent::left());
            engine.tick();
        }
        assert_eq!(engine.player_position(), Some(Position::primary(1, 5)));
        assert_eq!(engine.tick_count(), 6);
    }

    #[test]
    fn door_opens_when_moved_into() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (103, 92) - just north of the Door at (103, 93)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 103;
                pos.y = 92;
            }
        }

        // First move down into the closed Door at (103, 93) - should open it
        engine.enqueue_move(MoveIntent::down());
        engine.tick();

        // Player should still be at (103, 92) because door was closed
        assert_eq!(engine.player_position(), Some(Position::primary(103, 92)));
        // Door should now be open
        assert!(!engine.tile_map().is_blocked(103, 93));
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(crate::game::world::TileState::Door { open: true })
        );

        // Second move down should enter the doorway
        engine.enqueue_move(MoveIntent::down());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position::primary(103, 93)));
    }

    #[test]
    fn blocked_move_updates_facing() {
        let mut engine = engine_with_test_room();

        // Player starts at (5,5), facing down by default
        // Try to move left into wall at x=0 - blocked but facing should update
        for _ in 0..5 {
            engine.enqueue_move(MoveIntent::left());
            engine.tick();
        }

        // Player at x=1, facing should be left (-1, 0)
        if let Some(player) = engine.player() {
            let facing = engine.ecs.get::<Heading>(player).copied();
            assert_eq!(facing, Some(Heading::W));
        }
    }

    #[test]
    fn demo_scene_door_at_103_93_blocks_player() {
        let mut engine = GameEngine::new_demo_scene();

        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 103;
                pos.y = 92;
            }
        }

        engine.enqueue_move(MoveIntent::down());
        engine.tick();

        assert_eq!(engine.player_position(), Some(Position::primary(103, 92)));
    }

    #[test]
    fn demo_scene_airlock_at_116_90_blocks_player() {
        let mut engine = GameEngine::new_demo_scene();

        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 115;
                pos.y = 90;
            }
        }

        engine.enqueue_move(MoveIntent::right());
        engine.tick();

        assert_eq!(engine.player_position(), Some(Position::primary(115, 90)));
    }

    #[test]
    fn face_turns_in_place_without_moving() {
        let mut engine = GameEngine::new_with_test_room();
        let start = engine.player_position().unwrap();
        engine.enqueue(PlayerCommand::Face { dx: -1, dy: 0 });
        engine.tick();
        assert_eq!(
            engine.player_position(),
            Some(start),
            "turning doesn't move"
        );
        assert_eq!(engine.player_facing(), Some(Heading::W));
    }

    #[test]
    fn face_ignores_a_non_unit_direction() {
        let mut engine = GameEngine::new_with_test_room();
        let before = engine.player_facing();
        engine.enqueue(PlayerCommand::Face { dx: 1, dy: 1 });
        engine.enqueue(PlayerCommand::Face { dx: 0, dy: 0 });
        engine.tick();
        engine.tick();
        assert_eq!(engine.player_facing(), before);
        assert_eq!(engine.queued_intents(), 0, "bad turns are still consumed");
    }

    #[test]
    fn face_does_not_use_up_the_tick() {
        // A turn followed by a move both happen in one tick.
        let mut engine = GameEngine::new_with_test_room();
        let start = engine.player_position().unwrap();
        engine.enqueue(PlayerCommand::Face { dx: -1, dy: 0 });
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert_eq!(
            engine.player_position(),
            Some(Position::primary(start.x + 1, start.y))
        );
        assert_eq!(engine.player_facing(), Some(Heading::E));
        assert_eq!(engine.queued_intents(), 0);
    }

    /// Walking down the demo's stairs is a move of its own: run alone (no
    /// fall system after it), the step from the landing lands on the
    /// stairs, never on the open stairwell above them.
    #[test]
    fn walking_down_from_the_landing_steps_onto_the_stairs() {
        let (sx, sy) = crate::game::demo_levels::STAIRWELL;
        let mut engine = GameEngine::new_demo_scene();
        let player = engine.player().unwrap();
        let landing = Position::new(crate::game::GridId::PRIMARY, sx, sy - 1, 1);
        *engine.ecs.get_mut::<Position>(player).unwrap() = landing;
        let stairs = Position::new(crate::game::GridId::PRIMARY, sx, sy, 0);
        assert_eq!(
            vertical::stairs_down(engine.grids(), engine.defs(), landing, Heading::S),
            Some(stairs)
        );
        assert_eq!(
            vertical::stairs_down(engine.grids(), engine.defs(), landing, Heading::E),
            None,
            "only downhill"
        );
        engine
            .ecs
            .resource_mut::<crate::game::schedule::TickCommands>()
            .0
            .push_back(PlayerCommand::Move(MoveIntent::down()));
        movement_system(&mut engine.ecs);
        assert_eq!(engine.player_position(), Some(stairs));
    }
}
