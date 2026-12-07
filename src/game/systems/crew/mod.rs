//! Crew systems: routine planning and path following.

use std::collections::VecDeque;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::grid::{GridId, Grids};
use crate::game::rng::SimRng;
use crate::game::schedule::TickSystem;
use crate::game::systems::{person_at, push_items_off};
use crate::game::world::{
    Heading, MoveSpeed, OpenedDoor, Path, PlayerCommand, Position, Routine, StepCooldown,
};

/// Crew movement system: crew follow their `Path` one step every
/// `MoveSpeed::ticks_per_step` ticks, opening closed doors in their way and
/// closing doors they opened once they're past. Runs after the player's
/// movement/interact/item systems.
pub struct CrewMoveSystem;

/// The tile map of the level `at` is on. The caller has checked it exists.
/// Looked up where it is used, so the grids stay free in between (for the
/// vertical-move check).
fn tile_map_at(grids: &mut Grids, at: Position) -> &mut crate::game::world::TileMap {
    &mut grids
        .get_mut(at.grid)
        .and_then(|g| g.level_mut(at.z))
        .expect("the crew member's level exists")
        .tile_map
}

/// Record `door` as the door this crew member opened and must close,
/// unless it already has one to close.
fn remember_door(world: &mut World, entity: Entity, door: Position) {
    if let Some(mut od) = world.get_mut::<OpenedDoor>(entity) {
        if od.0.is_none() {
            od.0 = Some(door);
        }
    }
}

impl TickSystem for CrewMoveSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        _input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        // Collect crew in ascending PersistId order; never rely on query order.
        let mut crew: Vec<(u64, Entity)> = Vec::new();
        let mut query = world.query::<(Entity, &crate::game::world::PersistId)>();
        for (entity, persist_id) in query.iter(world) {
            if world.get::<crate::game::test_room::Crew>(entity).is_some() {
                crew.push((persist_id.0, entity));
            }
        }
        crew.sort_by_key(|(id, _)| *id);

        for (_persist_id, entity) in crew {
            // Gather all reads into locals first (no &mut world held across
            // other world accesses).
            let mut cooldown = world.get::<StepCooldown>(entity).map(|c| c.0).unwrap_or(0);

            // 1. Cooldown: decrement and do nothing else this tick.
            if cooldown > 0 {
                cooldown -= 1;
                if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                    c.0 = cooldown;
                }
                continue;
            }

            let opened_door = world.get::<OpenedDoor>(entity).and_then(|o| o.0);
            // A crew member walks the tiles of its own grid.
            let Some(here) = world.get::<Position>(entity).copied() else {
                continue;
            };
            let grid_id = here.grid;
            if grids.get(grid_id).and_then(|g| g.level(here.z)).is_none() {
                continue;
            }
            let path = world.get::<Path>(entity).map(|p| p.0.clone());
            let move_speed = world
                .get::<MoveSpeed>(entity)
                .map(|m| m.ticks_per_step)
                .unwrap_or(0);

            // 2. Close behind: if OpenedDoor is Some(d), crew not on d, and no
            // entity stands on d: close it, clear OpenedDoor, set cooldown,
            // stop for this tick. The door is closed on its own level, which
            // may not be the crew's any more (down the stairs it lands on).
            // Don't close if the crew's next step is onto the door (it opened
            // it and needs to move through).
            if let Some(door) = opened_door {
                let crew_on_door = here == door;
                let next_step_is_door = path
                    .as_ref()
                    .map(|p| p.first() == Some(&door))
                    .unwrap_or(false);
                if !crew_on_door && !next_step_is_door {
                    // Only a person in the doorway stops it closing; items
                    // there are pushed out.
                    if !person_at(world, door) {
                        if let Some(level) =
                            grids.get_mut(door.grid).and_then(|g| g.level_mut(door.z))
                        {
                            level.tile_map.close_door(door.x, door.y);
                            push_items_off(world, door, &level.tile_map);
                        }
                        if let Some(mut od) = world.get_mut::<OpenedDoor>(entity) {
                            od.0 = None;
                        }
                        cooldown = move_speed.saturating_sub(1);
                        if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                            c.0 = cooldown;
                        }
                        continue;
                    }
                }
            }

            // 3. Empty path: nothing to do.
            let Some(path) = path else { continue };
            if path.is_empty() {
                continue;
            }

            let next = path[0];

            // A step onto another grid crosses a dock: allowed only from a
            // docked port to the port across from it, when that one is open.
            if next.grid != grid_id {
                let link_side = grids
                    .docks
                    .link_at(here)
                    .and_then(|l| l.sides(grid_id))
                    .filter(|(_, there)| there.position() == next);
                let enterable = grids
                    .get(next.grid)
                    .and_then(|g| g.level(next.z))
                    .map(|l| {
                        crate::game::pathfinding::crew_can_enter(
                            defs(world),
                            &l.tile_map,
                            next.x,
                            next.y,
                        )
                    })
                    .unwrap_or(false);
                match link_side {
                    Some((port, _)) if enterable => {
                        let normal = Heading::from_offset(port.normal.0, port.normal.1);
                        if let (Some(mut f), Some(normal)) =
                            (world.get_mut::<Heading>(entity), normal)
                        {
                            *f = normal;
                        }
                        if let Some(mut pos) = world.get_mut::<Position>(entity) {
                            *pos = next;
                        }
                        let mut new_path = path;
                        new_path.remove(0);
                        if let Some(mut p) = world.get_mut::<Path>(entity) {
                            p.0 = new_path;
                        }
                        // A door it opened stays open: it is on the grid
                        // left behind.
                        if let Some(mut od) = world.get_mut::<OpenedDoor>(entity) {
                            od.0 = None;
                        }
                    }
                    _ => {
                        if let Some(mut p) = world.get_mut::<Path>(entity) {
                            p.0.clear();
                        }
                    }
                }
                cooldown = move_speed.saturating_sub(1);
                if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                    c.0 = cooldown;
                }
                continue;
            }

            // A step to another level: only up or down stairs or a ladder
            // from here (`vertical_moves`); anything else is a stale path.
            if next.z != here.z {
                let defs = world.resource::<crate::game::defs::Defs>();
                let way = crate::game::vertical::vertical_moves(grids, defs, here)
                    .into_iter()
                    .any(|(to, _)| to == next);
                // Up the stairs into a closed door: open it and wait, as a
                // step into one on the level does.
                if way && grids.open_closed_door(next) {
                    remember_door(world, entity, next);
                    if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                        c.0 = move_speed.saturating_sub(1);
                    }
                    continue;
                }
                let mut crew = world.entity_mut(entity);
                if way {
                    crew.insert(next);
                    if let Some(mut p) = crew.get_mut::<Path>() {
                        p.0.remove(0);
                    }
                } else if let Some(mut p) = crew.get_mut::<Path>() {
                    p.0.clear();
                }
                if let Some(mut c) = crew.get_mut::<StepCooldown>() {
                    c.0 = move_speed.saturating_sub(1);
                }
                continue;
            }
            let next = next.xy();
            let tile_map = tile_map_at(grids, here);

            // Set facing toward next.
            let crew_pos = here.xy();
            if let Some(mut f) = world.get_mut::<Heading>(entity) {
                let dx = i32::from(next.0) - i32::from(crew_pos.0);
                let dy = i32::from(next.1) - i32::from(crew_pos.1);
                *f = if dx.abs() > dy.abs() {
                    if dx > 0 {
                        Heading::E
                    } else {
                        Heading::W
                    }
                } else {
                    if dy > 0 {
                        Heading::S
                    } else {
                        Heading::N
                    }
                };
            }

            // Closed Door: open it, set OpenedDoor (only if None), set cooldown,
            // stop. Don't move.
            if tile_map.open_closed_door(next.0, next.1) {
                remember_door(world, entity, here.with_xy(next.0, next.1));
                cooldown = move_speed.saturating_sub(1);
                if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                    c.0 = cooldown;
                }
                continue;
            }

            // Not passable: clear path.
            if !crate::game::pathfinding::crew_can_enter(defs(world), tile_map, next.0, next.1) {
                cooldown = move_speed.saturating_sub(1);
                if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                    c.0 = cooldown;
                }
                if let Some(mut p) = world.get_mut::<Path>(entity) {
                    p.0.clear();
                }
                continue;
            }

            // Must be adjacent (4-neighbor); corrupt path -> clear.
            if next.0.abs_diff(crew_pos.0) + next.1.abs_diff(crew_pos.1) != 1 {
                cooldown = move_speed.saturating_sub(1);
                if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                    c.0 = cooldown;
                }
                if let Some(mut p) = world.get_mut::<Path>(entity) {
                    p.0.clear();
                }
                continue;
            }

            // Move to next, remove from path, set cooldown.
            if let Some(mut pos) = world.get_mut::<Position>(entity) {
                pos.x = next.0;
                pos.y = next.1;
            }
            let mut new_path = path;
            new_path.remove(0);
            if let Some(mut p) = world.get_mut::<Path>(entity) {
                p.0 = new_path;
            }
            cooldown = move_speed.saturating_sub(1);
            if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                c.0 = cooldown;
            }
        }
    }
}

/// Crew planning system: gives crew members paths to follow based on their
/// shift routine. Runs before CrewMoveSystem so crew always have a current
/// path to execute.
///
/// Each tick, for each crew member with a Routine:
/// 1. Decrement phase_ticks_left. When it reaches 0, flip phase, reset to
///    SHIFT_TICKS, clear Path.
/// 2. If replan_ticks_left > 0, decrement and skip.
/// 3. If Path is empty:
///    - Not at current phase's spot (and not within WANDER_RADIUS inside the
///      phase's room): run find_path. If Some(p) and non-empty, set Path.
///      If None, set replan_ticks_left = REPLAN_DELAY_TICKS.
///    - At or near spot: decrement idle_ticks_left. When 0, pick a wander
///      target with SimRng, path to it, reset idle_ticks_left.
pub struct CrewPlanSystem;

impl TickSystem for CrewPlanSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        _input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        // Collect crew in ascending PersistId order.
        let mut crew: Vec<(u64, Entity)> = Vec::new();
        let mut query = world.query::<(Entity, &crate::game::world::PersistId)>();
        for (entity, persist_id) in query.iter(world) {
            if world.get::<crate::game::test_room::Crew>(entity).is_some() {
                crew.push((persist_id.0, entity));
            }
        }
        crew.sort_by_key(|(id, _)| *id);

        for (_persist_id, entity) in crew {
            // Read routine into locals to avoid holding &mut world across accesses.
            let mut routine = match world.get::<Routine>(entity).cloned() {
                Some(r) => r,
                None => continue,
            };

            // 1. Decrement phase_ticks_left. When it reaches 0, flip phase.
            // On phase flip, clear Path immediately so they plan route to new spot this tick.
            if routine.phase_ticks_left > 0 {
                routine.phase_ticks_left -= 1;
            }
            if routine.phase_ticks_left == 0 {
                routine.phase = match routine.phase {
                    crate::game::routine::Phase::Home => crate::game::routine::Phase::Work,
                    crate::game::routine::Phase::Work => crate::game::routine::Phase::Home,
                };
                routine.phase_ticks_left = crate::game::routine::SHIFT_TICKS;
                // Clear Path immediately on phase flip so they plan new route this tick.
                if let Some(mut p) = world.get_mut::<Path>(entity) {
                    p.0.clear();
                }
            }

            // 2. Replan delay.
            if routine.replan_ticks_left > 0 {
                routine.replan_ticks_left -= 1;
                // Write back and continue.
                if let Some(mut r) = world.get_mut::<Routine>(entity) {
                    *r = routine.clone();
                }
                continue;
            }

            // 3. If Path is empty, plan.
            let path_empty = world
                .get::<Path>(entity)
                .map(|p| p.0.is_empty())
                .unwrap_or(true);
            if !path_empty {
                // Write back routine (phase_ticks_left was decremented) and continue.
                if let Some(mut r) = world.get_mut::<Routine>(entity) {
                    *r = routine.clone();
                }
                continue;
            }

            let Some(routine_def) = defs(world).routine(routine.def_index).copied() else {
                continue;
            };
            let spot = crate::game::routine::routine_spot(&routine_def, routine.phase);
            let room = spot.room;
            let Some(here) = world.get::<Position>(entity).copied() else {
                continue;
            };
            let grids: &Grids = grids;
            // The spot's level: the room and wandering are there.
            let Some(level) = grids.get(GridId(spot.grid)).and_then(|g| g.level(spot.z)) else {
                continue;
            };
            let tile_map = &level.tile_map;
            let crew_pos = Some(here.xy());
            let on_spot_level = here.grid == GridId(spot.grid) && here.z == spot.z;

            // Check if at or near the spot (within WANDER_RADIUS inside the room).
            let at_spot = crew_pos.map(|(x, y)| {
                on_spot_level && {
                    let dx = x as i32 - spot.x as i32;
                    let dy = y as i32 - spot.y as i32;
                    dx.abs() + dy.abs() == 0
                        || (dx.abs() + dy.abs() <= crate::game::routine::WANDER_RADIUS as i32
                            && room.contains(x, y))
                }
            });

            match at_spot {
                Some(true) => {
                    // At or near spot: idle, then wander.
                    if routine.idle_ticks_left > 0 {
                        routine.idle_ticks_left -= 1;
                        // Write back and continue.
                        if let Some(mut r) = world.get_mut::<Routine>(entity) {
                            *r = routine.clone();
                        }
                        continue;
                    }
                    // Pick a wander target using SimRng (borrowed briefly).
                    let target =
                        world.resource_scope(|world, mut rng: bevy_ecs::world::Mut<SimRng>| {
                            crate::game::routine::pick_wander_target(
                                &mut rng,
                                defs(world),
                                room,
                                tile_map,
                                (spot.x, spot.y),
                            )
                        });
                    if let Some(target) = target {
                        let target = Position::new(GridId(spot.grid), target.0, target.1, spot.z);
                        if let Some(path) = crate::game::pathfinding::find_path_across(
                            grids,
                            world.resource::<crate::game::defs::Defs>(),
                            here,
                            target,
                        ) {
                            if !path.is_empty() {
                                if let Some(mut p) = world.get_mut::<Path>(entity) {
                                    p.0 = path;
                                }
                            }
                            routine.idle_ticks_left = rng_range(
                                world,
                                crate::game::routine::WANDER_MIN_TICKS,
                                crate::game::routine::WANDER_MAX_TICKS,
                            );
                        }
                    } else {
                        // Wander target rejected (outside room or not enterable): still reset idle_ticks_left
                        // so we don't retry every tick and burn RNG.
                        routine.idle_ticks_left = rng_range(
                            world,
                            crate::game::routine::WANDER_MIN_TICKS,
                            crate::game::routine::WANDER_MAX_TICKS,
                        );
                    }
                    // Write back routine.
                    if let Some(mut r) = world.get_mut::<Routine>(entity) {
                        *r = routine.clone();
                    }
                }
                Some(false) | None => {
                    // Not at spot: path to it.
                    if crew_pos.is_some() {
                        let goal = spot.position();
                        if let Some(path) = crate::game::pathfinding::find_path_across(
                            grids,
                            world.resource::<crate::game::defs::Defs>(),
                            here,
                            goal,
                        ) {
                            if !path.is_empty() {
                                if let Some(mut p) = world.get_mut::<Path>(entity) {
                                    p.0 = path;
                                }
                            } else {
                                routine.replan_ticks_left =
                                    crate::game::routine::REPLAN_DELAY_TICKS;
                            }
                        } else {
                            routine.replan_ticks_left = crate::game::routine::REPLAN_DELAY_TICKS;
                        }
                    }
                    // Write back routine.
                    if let Some(mut r) = world.get_mut::<Routine>(entity) {
                        *r = routine.clone();
                    }
                }
            }
        }
    }
}

/// The game's definitions.
fn defs(world: &World) -> &crate::game::defs::Defs {
    world.resource::<crate::game::defs::Defs>()
}

/// Draw a range value from SimRng (brief mutable borrow).
fn rng_range(world: &mut World, lo: u32, hi_inclusive: u32) -> u32 {
    world
        .get_resource_mut::<SimRng>()
        .unwrap()
        .range(lo, hi_inclusive)
}

#[cfg(test)]
mod tests;
