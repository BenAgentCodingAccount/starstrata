//! Facing and movement systems, for whoever a command names; the wait
//! between an encumbered person's steps (`step_wait.rs`).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::engine::PossessedActor;
use crate::game::grid::Grids;
use crate::game::level::Level;
use crate::game::orders::{take_commands, ActorCommand, TickCommands};
use crate::game::schedule::with_grids;
use crate::game::spacewalk;
use crate::game::systems::notify;
use crate::game::vertical;
use crate::game::world::{Heading, MoveIntent, PlayerCommand, Position, WorkingOn};

mod step_wait;
pub(super) use step_wait::cross_ticks;

/// Face system: processes `PlayerCommand::Face`, turning its actor in place.
///
/// Runs first each tick, so a turn followed by a move or an action in the
/// queue both happen in the same tick. A direction that isn't one of the four
/// unit directions is ignored. Turning away from the tile the player is
/// working on stops the work (`WorkingOn` is removed; the site keeps its
/// progress), the same as moving. Turning to the direction already faced
/// changes nothing.
pub fn face_system(world: &mut World) {
    for order in take_commands(world, |c| matches!(c, PlayerCommand::Face { .. })) {
        if let PlayerCommand::Face { dx, dy } = order.command {
            face(world, order.actor, (dx, dy));
        }
    }
}

/// Turn `actor` to face `(dx, dy)`.
fn face(world: &mut World, actor: Entity, (dx, dy): (i8, i8)) {
    let Some(heading) = Heading::from_offset(dx, dy) else {
        return;
    };
    if let Some(mut facing) = world.get_mut::<Heading>(actor) {
        *facing = heading;
    }
    // Stop work on a site the actor no longer faces (on its level).
    let pos = world.get::<Position>(actor).copied();
    let working_on = world.get::<WorkingOn>(actor).copied();
    if let (Some(pos), Some(WorkingOn(site))) = (pos, working_on) {
        let faced = pos.faced(heading).map(|(x, y)| pos.with_xy(x, y));
        if !faced.is_some_and(|f| crate::game::objects::build::faces(world, f, site)) {
            world.entity_mut(actor).remove::<WorkingOn>();
        }
    }
}

/// Movement system: processes `PlayerCommand::Move`, `Climb` and `Pull`
/// (taking hold of something, or letting go: [`crate::game::pull`]).
/// After a step, what the player pulls follows into the tile they left.
///
/// A move's target must be in bounds and not a blocking tile; otherwise the
/// intent is silently dropped. If the target is a closed Door, it opens
/// instead of moving. The possessed go into a sealed Airlock and out of its
/// other side ([`spacewalk::through_lock`]); it stays sealed. In all cases, the player's `Heading` is updated to the move direction.
/// Space blocks too, but for a tile beside the hull ([`spacewalk`]).
///
/// A move uphill off stairs goes up them to the level above
/// ([`vertical::stairs_up`]), or nowhere when they lead nowhere. A move
/// downhill from stairs' landing goes down onto them
/// ([`vertical::stairs_down`]) where there is gravity. A climb
/// goes up or down the ladder the player stands on ([`vertical::climb`]).
/// Each actor does at most one a tick ([`crate::game::orders`]).
///
/// A step that carries an encumbered player somewhere makes the next one
/// wait (`step_wait.rs`): while it waits a move or climb stays queued, not
/// dropped, and goes ahead on the first tick after the wait.
pub fn movement_system(world: &mut World) {
    let waiting = step_wait::pass_waits(world);
    let orders = take_commands(world, |c| {
        matches!(
            c,
            PlayerCommand::Move(_) | PlayerCommand::Climb { .. } | PlayerCommand::Pull { .. }
        )
    });
    if orders.is_empty() {
        return;
    }
    with_grids(world, |world, grids| {
        for order in orders {
            if waiting.contains(&order.actor) || step_wait::crew_waits(world, order.actor) {
                world.resource_mut::<TickCommands>().0.push(order);
                continue;
            }
            resolve(world, grids, order);
        }
    });
}

/// Carry out one movement command, and what follows from a step.
fn resolve(world: &mut World, grids: &mut Grids, order: ActorCommand) {
    let actor = order.actor;
    let before = world.get::<Position>(actor).copied();
    match order.command {
        PlayerCommand::Move(intent) => step(world, grids, actor, intent),
        PlayerCommand::Climb { up } => climb(world, grids, actor, up),
        PlayerCommand::Pull { target } => {
            crate::game::pull::set(world, actor, target);
        }
        _ => {}
    }
    let Some(before) = before else {
        return;
    };
    if world.get::<Position>(actor) != Some(&before) {
        step_wait::after_step(world, grids, actor);
        crate::game::medical::cuts::stepped(world, grids, actor);
        crate::game::pull::follow(world, grids, actor, before);
    }
}

/// Carry out `actor`'s move.
fn step(world: &mut World, grids: &mut Grids, actor: Entity, command: MoveIntent) {
    // Any move command interrupts work on a site (progress is kept) and
    // steps away from a helm.
    world
        .entity_mut(actor)
        .remove::<(WorkingOn, crate::game::world::Piloting)>();

    // Update facing to move direction (even if blocked)
    let dir = command.heading();
    if let Some(mut facing) = world.get_mut::<Heading>(actor) {
        *facing = dir;
    }

    // Stepping out of a docked port crosses to the port on the other
    // grid, when that one is open.
    let Some(here) = world.get::<Position>(actor).copied() else {
        return;
    };
    if let Some((there, dir)) = grids.docks.step_across(here, dir.offset()) {
        let open = grids
            .get(there.grid)
            .and_then(|g| g.level(there.z))
            .map(|l| !l.is_blocked(there.x, there.y))
            .unwrap_or(false);
        if open {
            world.entity_mut(actor).insert(there);
            let heading = Heading::from_offset(dir.0, dir.1);
            if let (Some(mut facing), Some(heading)) = (world.get_mut::<Heading>(actor), heading) {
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
            world.entity_mut(actor).insert(landing);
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
        world.entity_mut(actor).insert(stairs);
        return;
    }

    // Out of the hull, or along it, holding on; or through a sealed airlock,
    // which the possessed cycle dressed for space or not.
    let defs = world.resource::<Defs>();
    let cycles = is_possessed(world, actor)
        || spacewalk::is_outside(grids, here)
        || spacewalk::is_suited(world, actor);
    let out = grids.docks.neighbour(here, dir.offset()).filter(|&to| {
        spacewalk::can_step(grids, defs, here, to)
            || (cycles && spacewalk::through_lock(grids, defs, to))
    });
    if let Some(out) = out {
        // Out of the hull, a visor left open shuts. Opened out there it
        // stays open.
        if spacewalk::is_outside(grids, out)
            && !spacewalk::is_outside(grids, here)
            && crate::game::medical::gear::shut_visor(world, grids, actor)
        {
            notify(world, actor, "Visor sealed");
        }
        world.entity_mut(actor).insert(out);
        return;
    }

    // Get the player's Position and apply movement.
    let Some(mut pos) = world.get_mut::<Position>(actor) else {
        return;
    };
    let Some(level) = grids.get_mut(pos.grid).and_then(|g| g.level_mut(pos.z)) else {
        return;
    };
    apply_movement(level, &mut pos, command);
}

/// Whether the player is in control of `who`.
fn is_possessed(world: &World, who: Entity) -> bool {
    let possessed = world.get_resource::<PossessedActor>();
    possessed.is_some_and(|p| p.0 == Some(who))
}

/// Climb the ladder the player stands on, up or down; nothing when it
/// joins no ladder that way. Like a move, it stops work and leaves a
/// helm.
fn climb(world: &mut World, grids: &Grids, actor: Entity, up: bool) {
    let Some(here) = world.get::<Position>(actor).copied() else {
        return;
    };
    let Some(to) = vertical::climb(grids, world.resource::<Defs>(), here, up) else {
        return;
    };
    world
        .entity_mut(actor)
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
