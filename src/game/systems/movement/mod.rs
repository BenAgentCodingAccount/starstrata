//! Player facing and movement systems; the wait between an encumbered
//! player's steps (`step_wait.rs`).

use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::engine::DesignatedPlayer;
use crate::game::grid::Grids;
use crate::game::level::Level;
use crate::game::schedule::with_grids_and_commands;
use crate::game::vertical;
use crate::game::world::{Heading, MoveIntent, PlayerCommand, Position, WorkingOn};

mod step_wait;
pub(super) use step_wait::cross_ticks;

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

/// Movement system: processes `PlayerCommand::Move`, `Climb` and `Pull`
/// (taking hold of something, or letting go: [`crate::game::pull`]).
/// After a step, what the player pulls follows into the tile they left.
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
/// Pops at most one command per tick from the input buffer.
///
/// A step that carries an encumbered player somewhere makes the next one
/// wait (`step_wait.rs`): while it waits a move or climb stays queued, not
/// dropped, and goes ahead on the first tick after the wait.
pub fn movement_system(world: &mut World) {
    with_grids_and_commands(world, |world, grids, input_buffer| {
        let player = world.get_resource::<DesignatedPlayer>().and_then(|d| d.0);
        if player.is_some_and(|p| step_wait::waiting(world, p)) {
            return;
        }
        let before = player.and_then(|p| world.get::<Position>(p).copied());
        take_move(world, grids, input_buffer);
        if let (Some(player), Some(before)) = (player, before) {
            step_wait::after_move(world, grids, player, before);
            if world.get::<Position>(player) != Some(&before) {
                crate::game::medical::cuts::stepped(world, grids, player);
            }
            crate::game::pull::follow(world, player, before);
        }
    });
}

/// Resolve the move or climb at the front of this tick's commands, if
/// there is one (anything else stays for the other systems).
fn take_move(
    world: &mut World,
    grids: &mut Grids,
    input_buffer: &mut std::collections::VecDeque<PlayerCommand>,
) {
    let command = match input_buffer.pop_front() {
        Some(PlayerCommand::Move(intent)) => intent,
        Some(PlayerCommand::Climb { up }) => {
            climb(world, grids, up);
            return;
        }
        Some(PlayerCommand::Pull { target }) => {
            if let Some(player) = world.get_resource::<DesignatedPlayer>().and_then(|d| d.0) {
                crate::game::pull::set(world, player, target);
            }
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
mod tests;
#[cfg(test)]
mod wait_tests;
