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
                    .map(|l| crate::game::pathfinding::crew_can_enter(&l.tile_map, next.x, next.y))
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
            if !crate::game::pathfinding::crew_can_enter(tile_map, next.0, next.1) {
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

            let routine_def = &crate::game::routine::DEMO_ROUTINES[routine.def_index as usize];
            let spot = crate::game::routine::routine_spot(routine_def, routine.phase);
            let room = crate::game::routine::routine_room(routine_def, routine.phase);
            let Some(here) = world.get::<Position>(entity).copied() else {
                continue;
            };
            let grids: &Grids = grids;
            let Some(level) = grids.get(here.grid).and_then(|g| g.level(here.z)) else {
                continue;
            };
            let tile_map = &level.tile_map;
            let crew_pos = Some(here.xy());
            // Routine spots and rooms are on the station's base level.
            let on_station = here.grid == GridId::PRIMARY && here.z == 0;

            // Check if at or near the spot (within WANDER_RADIUS inside the room).
            let at_spot = crew_pos.map(|(x, y)| {
                on_station && {
                    let dx = x as i32 - spot.0 as i32;
                    let dy = y as i32 - spot.1 as i32;
                    dx.abs() + dy.abs() == 0
                        || (dx.abs() + dy.abs() <= crate::game::routine::WANDER_RADIUS as i32
                            && x >= room.min.0
                            && x <= room.max.0
                            && y >= room.min.1
                            && y <= room.max.1)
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
                    let target = {
                        let mut rng = world.get_resource_mut::<SimRng>().unwrap();
                        crate::game::routine::pick_wander_target(&mut rng, room, tile_map, spot)
                    };
                    if let Some(target) = target {
                        let target = Position::primary(target.0, target.1);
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
                        let goal = Position::primary(spot.0, spot.1);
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

/// Draw a range value from SimRng (brief mutable borrow).
fn rng_range(world: &mut World, lo: u32, hi_inclusive: u32) -> u32 {
    world
        .get_resource_mut::<SimRng>()
        .unwrap()
        .range(lo, hi_inclusive)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::test_support::*;

    #[test]
    fn crew_moves_along_path_at_speed_3() {
        let mut engine = GameEngine::new_with_test_room();
        let crew_x = 3;
        let crew_y = 5;
        spawn_crew_at(&mut engine, crew_x, crew_y);

        // Path: two steps to the right.
        set_crew_path(
            &mut engine,
            crew_x,
            crew_y,
            vec![(crew_x + 1, crew_y), (crew_x + 2, crew_y)],
        );

        // StepCooldown(0): move immediately on tick 1.
        engine.tick();
        assert!(
            crew_at(&mut engine, crew_x + 1, crew_y),
            "moved after tick 1"
        );
        // Ticks 2-3: cooldown 2->1->0, no move.
        for _ in 0..2 {
            engine.tick();
            assert!(crew_at(&mut engine, crew_x + 1, crew_y), "still at x+1");
            assert!(!crew_at(&mut engine, crew_x + 2, crew_y), "not at x+2 yet");
        }
        // Tick 4: cooldown 0 -> move to (x+2, y).
        engine.tick();
        assert!(
            crew_at(&mut engine, crew_x + 2, crew_y),
            "moved to x+2 after tick 4"
        );
        // Stays put after that (path empty).
        engine.tick();
        assert!(crew_at(&mut engine, crew_x + 2, crew_y), "stays at x+2");
    }

    #[test]
    fn crew_moves_every_tick_at_speed_1() {
        let mut engine = GameEngine::new_with_test_room();
        let crew_x = 3;
        let crew_y = 5;

        // Spawn crew with speed 1 (ticks_per_step = 1).
        crate::game::spawn_with_id(
            &mut engine.ecs,
            (
                Position::primary(crew_x, crew_y),
                Crew,
                Path(vec![]),
                MoveSpeed { ticks_per_step: 1 },
                StepCooldown(0),
                OpenedDoor(None),
                Heading::S,
            ),
        );

        // Path: three steps to the right.
        set_crew_path(
            &mut engine,
            crew_x,
            crew_y,
            vec![
                (crew_x + 1, crew_y),
                (crew_x + 2, crew_y),
                (crew_x + 3, crew_y),
            ],
        );

        // StepCooldown(0): move immediately on tick 1.
        engine.tick();
        assert!(
            crew_at(&mut engine, crew_x + 1, crew_y),
            "moved after tick 1"
        );
        // With speed 1 (ticks_per_step = 1), cooldown = 0, so move every tick.
        engine.tick();
        assert!(
            crew_at(&mut engine, crew_x + 2, crew_y),
            "moved to x+2 after tick 2"
        );
        engine.tick();
        assert!(
            crew_at(&mut engine, crew_x + 3, crew_y),
            "moved to x+3 after tick 3"
        );
        // Path empty, stays put.
        engine.tick();
        assert!(crew_at(&mut engine, crew_x + 3, crew_y), "stays at x+3");
    }

    #[test]
    fn crew_processing_ordered_by_persist_id() {
        let mut engine = GameEngine::new_with_test_room();

        // Spawn crew B first (lower PersistId), then crew A (higher PersistId).
        // Both get the same path. Final positions should be identical regardless
        // of spawn order because processing is by PersistId.
        let pos_a = (3, 5);
        let pos_b = (7, 5);

        // Spawn B first
        crate::game::spawn_with_id(
            &mut engine.ecs,
            (
                Position::primary(pos_b.0, pos_b.1),
                Crew,
                Path(vec![]),
                MoveSpeed { ticks_per_step: 1 },
                StepCooldown(0),
                OpenedDoor(None),
                Heading::S,
            ),
        );
        let persist_b = engine
            .ecs
            .query::<(&crate::game::world::PersistId, &Crew)>()
            .iter(&engine.ecs)
            .map(|(pid, _)| pid.0)
            .max()
            .unwrap();

        // Spawn A
        crate::game::spawn_with_id(
            &mut engine.ecs,
            (
                Position::primary(pos_a.0, pos_a.1),
                Crew,
                Path(vec![]),
                MoveSpeed { ticks_per_step: 1 },
                StepCooldown(0),
                OpenedDoor(None),
                Heading::S,
            ),
        );
        let persist_a = engine
            .ecs
            .query::<(&crate::game::world::PersistId, &Crew)>()
            .iter(&engine.ecs)
            .map(|(pid, _)| pid.0)
            .max()
            .unwrap();

        assert!(persist_a > persist_b);

        // Give each crew its own path: move right 1.
        if let Some(e) = crew_entity_at(&mut engine, pos_a.0, pos_a.1) {
            if let Some(mut p) = engine.ecs.get_mut::<Path>(e) {
                p.0.push(Position::primary(pos_a.0 + 1, pos_a.1));
            }
        }
        if let Some(e) = crew_entity_at(&mut engine, pos_b.0, pos_b.1) {
            if let Some(mut p) = engine.ecs.get_mut::<Path>(e) {
                p.0.push(Position::primary(pos_b.0 + 1, pos_b.1));
            }
        }

        engine.tick();

        // Both should have moved right by 1 (speed 1)
        assert!(crew_at(&mut engine, pos_a.0 + 1, pos_a.1), "crew A moved");
        assert!(crew_at(&mut engine, pos_b.0 + 1, pos_b.1), "crew B moved");
    }

    #[test]
    fn crew_door_flow_through_closed_door() {
        let mut engine = GameEngine::new_demo_scene();

        // Spawn a crew just west of the closed Door at (103, 93).
        spawn_crew_at(&mut engine, 102, 90);

        // Path from (102, 90) to (103, 100) goes through the closed Door at (103, 93).
        let path = find_path(engine.tile_map(), (102, 90), (103, 100)).expect("path should exist");
        assert!(
            path.contains(&(103, 93)),
            "path must go through the closed Door at (103, 93)"
        );

        // Set the crew's path.
        set_crew_path(&mut engine, 102, 90, path.clone());

        // Door is initially closed.
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: false }),
            "door starts closed"
        );

        // Tick until the crew arrives at (103, 100), recording door state.
        let crew_entity = crew_entity_at(&mut engine, 102, 90).expect("crew at spawn");
        let mut door_opened = false;
        let mut crew_stepped_on_door = false;
        let mut crew_stepped_past_door = false;
        for _ in 0..1000 {
            let crew_pos = engine.ecs.get::<Position>(crew_entity).map(|p| (p.x, p.y));
            if crew_pos == Some((103, 93)) {
                crew_stepped_on_door = true;
            }
            if crew_stepped_on_door && crew_pos == Some((103, 94)) {
                crew_stepped_past_door = true;
            }
            if crew_pos == Some((103, 100)) {
                break;
            }
            engine.tick();
            let state = engine.tile_map().state(103, 93);
            if state == Some(TileState::Door { open: true }) {
                door_opened = true;
            }
        }

        assert!(door_opened, "door should open while crew stands next to it");
        assert!(crew_stepped_on_door, "crew should step onto the door tile");
        assert!(crew_stepped_past_door, "crew should step past the door");
        assert!(
            crew_at(&mut engine, 103, 100),
            "crew should arrive at (103, 100)"
        );
        // Door should be closed again afterward.
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: false }),
            "door should close after crew passes"
        );
        // OpenedDoor should be None (no door left to close).
        let opened = engine.ecs.get::<OpenedDoor>(crew_entity).map(|od| od.0);
        assert!(
            matches!(opened, None | Some(None)),
            "OpenedDoor should be None after door closes"
        );
    }

    #[test]
    fn crew_door_player_blocks_close() {
        let mut engine = GameEngine::new_demo_scene();

        // Spawn a crew just west of the closed Door at (103, 93).
        spawn_crew_at(&mut engine, 102, 90);
        let path = find_path(engine.tile_map(), (102, 90), (103, 100)).expect("path should exist");
        set_crew_path(&mut engine, 102, 90, path);

        // Move the player onto the door tile (103, 93).
        let player = engine.player().expect("player exists");
        engine
            .ecs
            .entity_mut(player)
            .insert(Position::primary(103, 93));

        // Tick until the crew reaches the door tile (next to player).
        let crew_entity = crew_entity_at(&mut engine, 102, 90).expect("crew at spawn");
        for _ in 0..100 {
            engine.tick();
            let crew_pos = engine.ecs.get::<Position>(crew_entity).map(|p| (p.x, p.y));
            if crew_pos == Some((102, 93)) {
                // Crew is next to the door, door should be open
                break;
            }
        }

        // Door should be open (crew opened it).
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: true }),
            "door should be open when crew reaches it"
        );

        // Player stands on the door; crew tries to close but can't.
        // Door should stay open while player is on it.
        engine.tick();
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: true }),
            "door stays open while player stands on it"
        );

        // Move the player off the door.
        engine
            .ecs
            .entity_mut(player)
            .insert(Position::primary(103, 92));

        // Tick until door closes.
        for _ in 0..20 {
            engine.tick();
            if engine.tile_map().state(103, 93) == Some(TileState::Door { open: false }) {
                break;
            }
        }
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: false }),
            "door should close after player leaves"
        );
    }

    #[test]
    fn crew_player_opened_door_stays_open() {
        let mut engine = GameEngine::new_demo_scene();

        // Player opens the door at (103, 93) via Interact.
        let player = engine.player().expect("player exists");
        engine
            .ecs
            .entity_mut(player)
            .insert(Position::primary(102, 93));
        engine.ecs.entity_mut(player).insert(Heading::E);
        engine.enqueue(PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: true }),
            "player opened the door"
        );

        // Spawn a crew west of the door with a path through it.
        spawn_crew_at(&mut engine, 102, 90);
        let path = find_path(engine.tile_map(), (102, 90), (103, 100)).expect("path should exist");
        set_crew_path(&mut engine, 102, 90, path);

        // Crew walks through the player-opened door.
        for _ in 0..100 {
            engine.tick();
            if crew_at(&mut engine, 103, 100) {
                break;
            }
        }
        assert!(crew_at(&mut engine, 103, 100), "crew walked through door");
        // Door stays open (player opened it, crew doesn't close it).
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: true }),
            "player-opened door stays open after crew passes"
        );
    }

    #[test]
    fn crew_path_cleared_when_tile_becomes_wall() {
        let mut engine = GameEngine::new_with_test_room();
        spawn_crew_at(&mut engine, 3, 5);

        // Path: move right to (4, 5).
        set_crew_path(&mut engine, 3, 5, vec![(4, 5)]);

        // Tick once to start moving.
        engine.tick();
        assert!(crew_at(&mut engine, 4, 5), "crew moved to (4, 5)");

        // Now make (5, 5) a wall while crew is at (4, 5) with path to (5, 5).
        // Give crew a path to (5, 5).
        set_crew_path(&mut engine, 4, 5, vec![(5, 5)]);
        engine
            .tile_map_mut()
            .set_tile(5, 5, TileKind::Wall)
            .expect("set wall");

        // Cooldown is 3 after the move; tick until it expires and the path
        // check runs.
        for _ in 0..4 {
            engine.tick();
        }
        let path = crew_path(&mut engine);
        assert_eq!(path, Some(vec![]), "path cleared when tile becomes wall");
        // Crew should not have moved into the wall.
        assert!(crew_at(&mut engine, 4, 5), "crew did not move into wall");
    }

    #[test]
    fn crew_facing_updates_on_step() {
        let mut engine = GameEngine::new_with_test_room();
        spawn_crew_at(&mut engine, 5, 5);

        // Path: step left to (4, 5).
        set_crew_path(&mut engine, 5, 5, vec![(4, 5)]);

        // Tick until the crew moves left.
        for _ in 0..5 {
            engine.tick();
        }
        assert!(crew_at(&mut engine, 4, 5), "crew moved left");
        assert_eq!(
            crew_facing(&mut engine),
            Some((-1, 0)),
            "crew facing left after stepping left"
        );
    }

    #[test]
    fn crew_can_enter_door_open_and_closed() {
        let mut map = TileMap::filled(5, 5, TileKind::Floor);
        map.set_tile(2, 2, TileKind::Door).unwrap();
        // Closed door: crew can enter.
        assert!(
            crew_can_enter(&map, 2, 2),
            "closed door is passable for crew"
        );
        // Open door: crew can enter.
        map.set_state(2, 2, TileState::Door { open: true }).unwrap();
        assert!(crew_can_enter(&map, 2, 2), "open door is passable for crew");
        // Wall: cannot enter.
        map.set_tile(1, 2, TileKind::Wall).unwrap();
        assert!(!crew_can_enter(&map, 1, 2), "wall is not passable");
        // Out of bounds: cannot enter.
        assert!(!crew_can_enter(&map, 5, 2), "out of bounds is not passable");
    }

    // ---- Crew routine acceptance tests (issue #87) ----

    /// Test that the routine table is valid: every home/work in DEMO_ROUTINES
    /// passes crew_can_enter, and find_path from home to work is Some.
    #[test]
    fn crew_routine_validate_demo_routines() {
        let engine = GameEngine::new_demo_scene();
        assert!(
            crate::game::routine::validate_demo_routines(engine.tile_map()),
            "all demo routines must be valid"
        );
    }

    /// Test that at tick 0, the 4 crew are at their bunks (home positions).
    #[test]
    fn crew_at_bunks_at_tick_0() {
        let mut engine = GameEngine::new_demo_scene();
        // Crew 0: Engineer, home (67, 74)
        // Crew 1: Engineer, home (71, 74)
        // Crew 2: Quartermaster, home (75, 74)
        // Crew 3: Quartermaster, home (79, 74)
        let crew_positions: Vec<(u16, u16)> = engine
            .ecs
            .query::<(&Position, &Crew)>()
            .iter(&engine.ecs)
            .map(|(pos, _)| (pos.x, pos.y))
            .collect();
        assert_eq!(crew_positions.len(), 4);
        assert!(
            crew_positions.contains(&(67, 74)),
            "crew 0 at home (67, 74)"
        );
        assert!(
            crew_positions.contains(&(71, 74)),
            "crew 1 at home (71, 74)"
        );
        assert!(
            crew_positions.contains(&(75, 74)),
            "crew 2 at home (75, 74)"
        );
        assert!(
            crew_positions.contains(&(79, 74)),
            "crew 3 at home (79, 74)"
        );
    }

    /// Test that crew #2 (Quartermaster, work at (72, 102)) reaches storage
    /// within WANDER_RADIUS of work spot after path_len * 3 + 30 ticks.
    #[test]
    fn crew_2_reaches_storage() {
        let mut engine = GameEngine::new_demo_scene();
        // Crew 2 is at index 2 (0-based), home (75, 74), work (72, 102), phase Work, 150 ticks
        // Find crew 2 entity
        let crew_entity = engine
            .ecs
            .query::<(Entity, &Position, &Crew, &Routine)>()
            .iter(&engine.ecs)
            .find_map(|(e, pos, _, routine)| {
                if routine.def_index == 2 && pos.x == 75 && pos.y == 74 {
                    Some(e)
                } else {
                    None
                }
            })
            .expect("crew 2 at home");

        // Calculate path from home to work
        let path = find_path(engine.tile_map(), (75, 74), (72, 102)).expect("path exists");
        let path_len = path.len();
        // Time = path_len * 3 (ticks_per_step) + 30 (buffer)
        let ticks_to_arrive = path_len * 3 + 30;

        // Run ticks
        for _ in 0..ticks_to_arrive {
            engine.tick();
        }

        // Verify crew 2 is within WANDER_RADIUS of work spot (72, 102)
        let crew_pos = engine
            .ecs
            .get::<Position>(crew_entity)
            .expect("crew position");
        let dx = crew_pos.x as i32 - 72;
        let dy = crew_pos.y as i32 - 102;
        let dist = dx.abs() + dy.abs();
        assert!(
            dist <= crate::game::routine::WANDER_RADIUS as i32,
            "crew 2 should be within WANDER_RADIUS of (72, 102), was at ({}, {}) dist={}",
            crew_pos.x,
            crew_pos.y,
            dist
        );
        // Print path length for final comment
        println!(
            "crew_2_reaches_storage: path_len={}, ticks_to_arrive={}",
            path_len, ticks_to_arrive
        );
    }

    /// Test that crew #0 (Engineer, work at (95, 79)) reaches engineering
    /// within WANDER_RADIUS of work spot, then phase flips to Home at tick 300,
    /// and is back at bunk within radius after 580 ticks.
    #[test]
    fn crew_0_work_then_home_cycle() {
        let mut engine = GameEngine::new_demo_scene();
        // Crew 0: def_index=0, home (67, 74), work (95, 79), phase Work, 300 ticks
        let crew_entity = engine
            .ecs
            .query::<(Entity, &Position, &Crew, &Routine)>()
            .iter(&engine.ecs)
            .find_map(|(e, pos, _, routine)| {
                if routine.def_index == 0 && pos.x == 67 && pos.y == 74 {
                    Some(e)
                } else {
                    None
                }
            })
            .expect("crew 0 at home");

        // Path from home (67, 74) to work (95, 79)
        let path_to_work =
            find_path(engine.tile_map(), (67, 74), (95, 79)).expect("path to work exists");
        let path_len_to_work = path_to_work.len();
        let ticks_to_work = path_len_to_work * 3 + 30;

        // Run until crew reaches work
        for _ in 0..ticks_to_work {
            engine.tick();
        }

        // Verify at work (within WANDER_RADIUS of (95, 79))
        let crew_pos = engine
            .ecs
            .get::<Position>(crew_entity)
            .expect("crew position");
        let dx = crew_pos.x as i32 - 95;
        let dy = crew_pos.y as i32 - 79;
        let dist = dx.abs() + dy.abs();
        assert!(
            dist <= crate::game::routine::WANDER_RADIUS as i32,
            "crew 0 should be within WANDER_RADIUS of work (95, 79), was at ({}, {}) dist={}",
            crew_pos.x,
            crew_pos.y,
            dist
        );

        // Phase should still be Work (300 ticks, we used ~path_len*3+30 which should be < 300)
        let routine = engine.ecs.get::<Routine>(crew_entity).expect("routine");
        assert_eq!(
            routine.phase,
            crate::game::routine::Phase::Work,
            "phase should be Work"
        );

        // Now run until phase flip (300 total ticks from start)
        // We already ran ticks_to_work, need to run 300 - ticks_to_work more
        let remaining_to_flip = 300 - ticks_to_work;
        for _ in 0..remaining_to_flip {
            engine.tick();
        }

        // Phase should now be Home
        let routine = engine.ecs.get::<Routine>(crew_entity).expect("routine");
        assert_eq!(
            routine.phase,
            crate::game::routine::Phase::Home,
            "phase should flip to Home at tick 300"
        );

        // Path from work (95, 79) to home (67, 74)
        let path_to_home =
            find_path(engine.tile_map(), (95, 79), (67, 74)).expect("path to home exists");
        let path_len_to_home = path_to_home.len();
        let ticks_to_home = path_len_to_home * 3 + 30;

        // Run until crew reaches home (total ~580 ticks from start)
        for _ in 0..ticks_to_home {
            engine.tick();
        }

        // Verify crew 0 is within WANDER_RADIUS of home (67, 74)
        let crew_pos = engine
            .ecs
            .get::<Position>(crew_entity)
            .expect("crew position");
        let dx = crew_pos.x as i32 - 67;
        let dy = crew_pos.y as i32 - 74;
        let dist = dx.abs() + dy.abs();
        assert!(
            dist <= crate::game::routine::WANDER_RADIUS as i32,
            "crew 0 should be within WANDER_RADIUS of home (67, 74), was at ({}, {}) dist={}",
            crew_pos.x,
            crew_pos.y,
            dist
        );

        println!("crew_0_work_then_home_cycle: path_to_work_len={}, path_to_home_len={}, ticks_to_work={}, ticks_to_home={}",
                 path_len_to_work, path_len_to_home, ticks_to_work, ticks_to_home);
    }

    /// Test that crew #0 passes through the engineering doorway at (103, 87).
    #[test]
    fn crew_0_passes_engineering_doorway() {
        let mut engine = GameEngine::new_demo_scene();
        let crew_entity = engine
            .ecs
            .query::<(Entity, &Position, &Crew, &Routine)>()
            .iter(&engine.ecs)
            .find_map(|(e, pos, _, routine)| {
                if routine.def_index == 0 && pos.x == 67 && pos.y == 74 {
                    Some(e)
                } else {
                    None
                }
            })
            .expect("crew 0 at home");

        // Track if crew passes through (103, 87)
        let mut passed_doorway = false;
        let path_to_work = find_path(engine.tile_map(), (67, 74), (95, 79)).expect("path exists");

        // Run until crew reaches work
        for _ in 0..path_to_work.len() * 3 + 30 {
            let crew_pos = engine.ecs.get::<Position>(crew_entity).map(|p| (p.x, p.y));
            if crew_pos == Some((103, 87)) {
                passed_doorway = true;
            }
            engine.tick();
        }

        assert!(
            passed_doorway,
            "crew 0 should pass through engineering doorway at (103, 87)"
        );
    }

    /// Test that wandering stays inside the room over 3000 ticks.
    #[test]
    fn crew_wandering_stays_in_room() {
        let mut engine = GameEngine::new_demo_scene();
        // Run 3000 ticks and verify all crew stay in their phase's room WHEN IDLE (wandering).
        // When walking (Path non-empty), they transit through the corridor.
        for _ in 0..3000 {
            engine.tick();
            let crew: Vec<(u64, Position, Routine)> = engine
                .ecs
                .query::<(&PersistId, &Position, &Crew, &Routine)>()
                .iter(&engine.ecs)
                .map(|(pid, pos, _, routine)| (pid.0, *pos, routine.clone()))
                .collect();

            for (persist_id, pos, routine) in crew {
                // Get the path separately to check if idle.
                let path = engine
                    .ecs
                    .query::<(&PersistId, &Path)>()
                    .iter(&engine.ecs)
                    .find_map(|(pid, p)| {
                        if pid.0 == persist_id {
                            Some(p.0.clone())
                        } else {
                            None
                        }
                    });
                // Only check room containment when idle (Path is empty or None).
                // When Path is non-empty, crew are walking between rooms via the corridor.
                if path.is_none() || path.as_ref().unwrap().is_empty() {
                    let def = &crate::game::routine::DEMO_ROUTINES[routine.def_index as usize];
                    let room = crate::game::routine::routine_room(def, routine.phase);
                    // Check crew is inside their phase's room
                    assert!(
                        pos.x >= room.min.0
                            && pos.x <= room.max.0
                            && pos.y >= room.min.1
                            && pos.y <= room.max.1,
                        "crew {} left room while idle: pos=({}, {}), room=({:?})",
                        persist_id,
                        pos.x,
                        pos.y,
                        room
                    );
                }
            }
        }
    }

    /// Test that the closed door at (103, 93) stays closed over 3000 ticks
    /// (no crew route through sealed SE room).
    #[test]
    fn sealed_door_stays_closed_3000_ticks() {
        let mut engine = GameEngine::new_demo_scene();

        // Verify door at (103, 93) is initially closed
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: false }),
            "door at (103, 93) starts closed"
        );

        // Run 3000 ticks
        for _ in 0..3000 {
            engine.tick();
            // Door should remain closed
            let state = engine.tile_map().state(103, 93);
            assert_eq!(
                state,
                Some(TileState::Door { open: false }),
                "door at (103, 93) should stay closed, got {:?}",
                state
            );
        }
    }

    /// Test that 3000 ticks run in under 2 seconds.
    #[test]
    fn crew_3000_ticks_under_2_seconds() {
        let mut engine = GameEngine::new_demo_scene();
        let start = std::time::Instant::now();
        for _ in 0..3000 {
            engine.tick();
        }
        let elapsed = start.elapsed();
        assert!(
            elapsed < std::time::Duration::from_secs(2),
            "3000 ticks took {:?}, should be under 2 seconds",
            elapsed
        );
    }

    /// Test crew facing: a crew member stepping left ends with Heading::W.
    #[test]
    fn crew_facing_left_step() {
        let mut engine = GameEngine::new_with_test_room();
        spawn_crew_at(&mut engine, 5, 5);
        // Path: step left to (4, 5)
        set_crew_path(&mut engine, 5, 5, vec![(4, 5)]);

        // Tick until the crew moves left (speed 3: tick 1 moves, ticks 2-3 cooldown, tick 4 moves if path not empty)
        for _ in 0..5 {
            engine.tick();
        }
        assert!(crew_at(&mut engine, 4, 5), "crew moved left");
        let facing = crew_facing(&mut engine);
        assert_eq!(
            facing,
            Some((-1, 0)),
            "crew facing left after stepping left, got {:?}",
            facing
        );
    }

    /// Items in the doorway don't keep a crew member's door open: it closes
    /// behind them and pushes the items out.
    #[test]
    fn crew_close_their_door_on_items_and_push_them_out() {
        let mut engine = GameEngine::new_demo_scene();
        let door = Position::primary(103, 93);
        let _ = engine
            .tile_map_mut()
            .set_state(103, 93, TileState::Door { open: true });
        let crew = engine.spawn_with_id((
            crate::game::test_room::Crew,
            Position::primary(103, 95),
            Path(Vec::new()),
            MoveSpeed { ticks_per_step: 3 },
            StepCooldown(0),
            OpenedDoor(Some(door)),
        ));
        let item = engine.spawn_with_id((door, crate::game::items::item_of_kind(1, 3)));
        engine.tick();
        assert_eq!(
            engine.tile_map().state(103, 93),
            Some(TileState::Door { open: false })
        );
        assert_eq!(engine.ecs.get::<OpenedDoor>(crew), Some(&OpenedDoor(None)));
        let at = *engine.ecs.get::<Position>(item).unwrap();
        assert_ne!(at, door);
        assert!(!engine.tile_map().is_blocked(at.x, at.y));
    }
}
