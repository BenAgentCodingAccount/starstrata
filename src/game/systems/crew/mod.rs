//! Crew systems: routine planning and path following.

use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Or, QueryFilter, QueryState, With};
use bevy_ecs::world::World;

use crate::game::controls::Lost;
use crate::game::equipment::load::extra_step_ticks;
use crate::game::grid::{GridId, Grids};
use crate::game::rng::SimRng;
use crate::game::schedule::with_grids;
use crate::game::spacewalk;
use crate::game::systems::{person_at, push_items_off};
use crate::game::test_room::Crew;
use crate::game::world::{Heading, MoveSpeed, OpenedDoor, Path, Position, Routine, StepCooldown};

/// Crew movement system: crew, and anyone else given orders
/// ([`crate::game::pawn_orders`]), follow their `Path` one step every
/// `MoveSpeed::ticks_per_step` ticks (plus the extra ticks for what they
/// carry, [`extra_step_ticks`]), opening closed doors in their way and
/// closing doors they opened once they're past. Runs after the player's
/// movement/interact/item systems.
pub fn crew_move_system(world: &mut World, crew: &mut QueryState<CrewIds, With<Path>>) {
    with_grids(world, |world, grids| {
        for entity in crew_in_order(world, crew) {
            let before = world.get::<Position>(entity).copied();
            move_crew_member(world, grids, entity);
            if world.get::<Position>(entity).copied() != before {
                crate::game::medical::cuts::stepped(world, grids, entity);
                // Whom they drag to a bed comes along.
                if let Some(before) = before {
                    crate::game::pull::follow(world, grids, entity, before);
                }
            }
        }
    });
}

/// One crew member's tick of [`crew_move_system`]: wait, close a door
/// behind, open one ahead, or take the next step of the path.
fn move_crew_member(world: &mut World, grids: &mut Grids, entity: Entity) {
    // A downed crew member (critical, dead, knocked down) can't move.
    if crate::game::medical::is_downed(world, entity) {
        return;
    }
    // Gather all reads into locals first (no &mut world held across
    // other world accesses).
    let mut cooldown = world.get::<StepCooldown>(entity).map(|c| c.0).unwrap_or(0);

    // 1. Cooldown: decrement and do nothing else this tick.
    if cooldown > 0 {
        cooldown -= 1;
        if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
            c.0 = cooldown;
        }
        return;
    }

    let opened_doors = world
        .get::<OpenedDoor>(entity)
        .map(|o| o.0.clone())
        .unwrap_or_default();
    // A crew member walks the tiles of its own grid.
    let Some(here) = world.get::<Position>(entity).copied() else {
        return;
    };
    let grid_id = here.grid;
    if grids.get(grid_id).and_then(|g| g.level(here.z)).is_none() {
        return;
    }
    let path = world.get::<Path>(entity).map(|p| p.0.clone());
    // Going nowhere, with no door to close: the step's cost (all they carry
    // weighed) is not worth working out.
    if opened_doors.is_empty() && path.as_ref().is_none_or(Vec::is_empty) {
        return;
    }
    // Carried mass above the soft limit (`encumbrance.ron`) and
    // injuries (`medical.ron`) slow every step; both are read fresh
    // each step.
    let move_speed = world
        .get::<MoveSpeed>(entity)
        .map_or(MoveSpeed::CREW.ticks_per_step, |m| m.ticks_per_step)
        .saturating_add(extra_step_ticks(world, entity))
        .saturating_add(crate::game::medical::injury_step_ticks(world, entity));
    let move_speed = crate::game::medical::paced(world, entity, move_speed);

    // 2. Close behind: each door in OpenedDoor, in the order it was
    // opened, closes when the crew member is not on it, its next
    // step is not onto it (it opened it to move through) and no
    // person stands in it. Closed doors leave the list; the rest stay.
    // Closing any costs the step: set cooldown and stop for this
    // tick. A door is closed on its own level, which may not be the
    // crew's any more (down the stairs it lands on).
    if !opened_doors.is_empty() {
        let next = path.as_ref().and_then(|p| p.first().copied());
        let mut still_open = Vec::new();
        for door in opened_doors.iter().copied() {
            // Only a person in the doorway stops it closing; items
            // there are pushed out.
            // A docked port stays unsealed while they go through the
            // port across from it too.
            let across = grids.docks.across(door).map(|p| p.position());
            let passing = across.is_some_and(|a| here == a || next == Some(a));
            if here == door || next == Some(door) || passing || person_at(world, door) {
                still_open.push(door);
                continue;
            }
            if let Some(level) = grids.get_mut(door.grid).and_then(|g| g.level_mut(door.z)) {
                // A door closes; an airlock seals again.
                if !level.tile_map.close_door(door.x, door.y) {
                    level.tile_map.seal_airlock(door.x, door.y);
                }
                push_items_off(world, door, &level.tile_map);
            }
        }
        if still_open.len() < opened_doors.len() {
            if let Some(mut od) = world.get_mut::<OpenedDoor>(entity) {
                od.0 = still_open;
            }
            cooldown = move_speed.saturating_sub(1);
            if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
                c.0 = cooldown;
            }
            return;
        }
    }

    // 3. Empty path: nothing to do.
    let Some(path) = path else { return };
    if path.is_empty() {
        return;
    }

    let next = path[0];

    // Into a sealed airlock crew go through (a docked port's, with either
    // side sealed, or one with safe air on both sides): unseal it, as a
    // door is opened, and wait; it is sealed again behind
    // (`crate::game::airlock`).
    let side = crate::game::allegiance::allegiance_of(world, entity);
    if crate::game::airlock::bars(grids, next, side) {
        crate::game::breach::order::force(world, grids, entity, next);
        return;
    }
    let unsealed = crate::game::airlock::open_for_crew(grids, defs(world), next, side);
    if !unsealed.is_empty() {
        for port in unsealed {
            remember_door(world, entity, port);
        }
        if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
            c.0 = move_speed.saturating_sub(1);
        }
        return;
    }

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
            .map(|l| crate::game::pathfinding::crew_can_stand(defs(world), l, next.x, next.y))
            .unwrap_or(false);
        let cycles = !enterable && may_cycle(world, grids, entity, here, next);
        match link_side {
            Some((_, there)) if enterable || cycles => {
                // Facing in the new grid's frame: in from its port, against
                // that port's normal (the grids may be turned to each other).
                let inward = Heading::from_offset(-there.normal.0, -there.normal.1);
                if let (Some(mut f), Some(inward)) = (world.get_mut::<Heading>(entity), inward) {
                    *f = inward;
                }
                if let Some(mut pos) = world.get_mut::<Position>(entity) {
                    *pos = next;
                }
                let mut new_path = path;
                new_path.remove(0);
                if let Some(mut p) = world.get_mut::<Path>(entity) {
                    p.0 = new_path;
                }
                // A door it opened is still remembered: step 2
                // closes it on its own grid once nobody is in it
                // (a person in the doorway may have kept it open
                // until now).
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
        return;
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
            return;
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
        return;
    }
    let next = next.xy();
    let level = level_at(grids, here);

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

    // Closed Door: open it, add it to OpenedDoor, set cooldown,
    // stop. Don't move.
    if level.tile_map.open_closed_door(next.0, next.1) {
        remember_door(world, entity, here.with_xy(next.0, next.1));
        cooldown = move_speed.saturating_sub(1);
        if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
            c.0 = cooldown;
        }
        return;
    }

    // Not passable, nor an airlock to cycle or a way along the hull outside:
    // clear path.
    let standable = crate::game::pathfinding::crew_can_stand(defs(world), level, next.0, next.1);
    let to = here.with_xy(next.0, next.1);
    let cycles = !standable && may_cycle(world, grids, entity, here, to);
    if !standable && !cycles && !spacewalk::can_step(grids, defs(world), here, to) {
        cooldown = move_speed.saturating_sub(1);
        if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
            c.0 = cooldown;
        }
        if let Some(mut p) = world.get_mut::<Path>(entity) {
            p.0.clear();
        }
        return;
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
        return;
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
    // What it stepped onto may be slow to cross (a broken window).
    let cross = super::movement::cross_ticks(world, grids, here.with_xy(next.0, next.1));
    // In a sealed airlock they wait while it lets them through.
    let cross = match cycles {
        true => cross.saturating_add(defs(world).spacewalk.cycle_ticks),
        false => cross,
    };
    cooldown = move_speed.saturating_sub(1).saturating_add(cross);
    if let Some(mut c) = world.get_mut::<StepCooldown>(entity) {
        c.0 = cooldown;
    }
}

/// The tile map of the level `at` is on. The caller has checked it exists.
/// Looked up where it is used, so the grids stay free in between (for the
/// vertical-move check).
fn level_at(grids: &mut Grids, at: Position) -> &mut crate::game::level::Level {
    grids
        .get_mut(at.grid)
        .and_then(|g| g.level_mut(at.z))
        .expect("the crew member's level exists")
}

/// Add `door` to the doors this crew member opened and must close, unless
/// it is already there.
fn remember_door(world: &mut World, entity: Entity, door: Position) {
    if let Some(mut od) = world.get_mut::<OpenedDoor>(entity) {
        if !od.0.contains(&door) {
            od.0.push(door);
        }
    }
}

/// Crew planning system: gives people paths to follow, for their orders
/// ([`crate::game::pawn_orders`]) and else for their shift routine. Runs before crew_move_system so crew always have a current
/// path to execute.
///
/// Someone stepping off a shared tile ([`crate::game::spacing`]) is left to
/// it. Free crew are first given jobs off the board ([`crate::game::jobs`]);
/// a job comes after orders and before the routine. Before both, crew
/// keep out of air that would hurt them ([`flee`]), and then the combat AI
/// has those it engaged ([`crate::game::ai::Engaged`]); orders come
/// before that, and the possessed are never moved.
///
/// Each tick, for each crew member with a Routine and no orders, unless they
/// are possessed:
/// 1. Take the phase their hours have them in ([`crate::game::clock`]). When
///    it changes, clear Path.
/// 2. If replan_ticks_left > 0, decrement and skip.
/// 3. If Path is empty:
///    - Not at current phase's spot (and not within WANDER_RADIUS inside the
///      phase's room): run find_path. If Some(p) and non-empty, set Path.
///      If None, set replan_ticks_left = REPLAN_DELAY_TICKS.
///    - At or near spot: decrement idle_ticks_left. When 0, pick a wander
///      target with SimRng, path to it if it can, and reset
///      idle_ticks_left either way.
pub fn crew_plan_system(world: &mut World, crew: &mut QueryState<CrewIds, Planned>) {
    crate::game::spacing::while_nobody_moves(world, |world| plan(world, crew));
}

fn plan(world: &mut World, crew: &mut QueryState<CrewIds, Planned>) {
    let possessed = world
        .get_resource::<crate::game::engine::PossessedActor>()
        .and_then(|p| p.0);
    with_grids(world, |world, grids| {
        crate::game::controls::mind(world, grids);
        let people = crew_in_order(world, crew);
        // Free crew take jobs off the board (`crate::game::jobs`).
        crate::game::jobs::dispatch::assign(world, grids, &people);
        for entity in people {
            // A downed crew member's routine stops (`docs/design/medical.md`, 20),
            // and so does a possessed one's: the player moves them. Both
            // let go of their job.
            if possessed == Some(entity) || crate::game::medical::is_downed(world, entity) {
                crate::game::jobs::abort(world, entity);
                continue;
            }
            // Anyone else keeps their visor shut, so it is before any airlock,
            // and breathes from their tank where the air is bad.
            crate::game::medical::gear::shut_visor(world, grids, entity);
            flee::mind_internals(world, grids, entity);
            // Asleep they stay so until something gets them up.
            if crate::game::sleep::sleeps_on(world, grids, entity) {
                continue;
            }
            // Being treated they hold still, but for orders.
            let ordered = world.get::<crate::game::pawn_orders::OrderQueue>(entity);
            if ordered.is_none() && crate::game::medical::treatment::is_treated(world, entity) {
                if let Some(mut path) = world.get_mut::<Path>(entity) {
                    path.0.clear();
                }
                continue;
            }
            // Making room on a shared tile comes before all of these.
            if world
                .get::<crate::game::spacing::MakingRoom>(entity)
                .is_some()
            {
                continue;
            }
            // Broken down they do as they like, but for bad air and a fight;
            // what is left of their routine keeps them at home.
            let broken = crate::game::mood::breakdown::is_broken(world, entity);
            if broken
                && (flee::flee(world, grids, entity)
                    || world.get::<crate::game::ai::Engaged>(entity).is_some()
                    || crate::game::mood::breakdown::act(world, grids, entity))
            {
                continue;
            }
            // Orders come first and drop the job; then keeping out of air
            // that hurts (`flee`); then the job.
            if broken {
            } else if world
                .get::<crate::game::pawn_orders::OrderQueue>(entity)
                .is_some()
            {
                crate::game::jobs::abort(world, entity);
                // At a helm for the player they stay out of bad air too.
                if crate::game::controls::holder(world) == Some(entity)
                    && flee::flee(world, grids, entity)
                {
                    crate::game::controls::lose(world, entity, Lost::BadAir);
                    continue;
                }
            } else if flee::flee(world, grids, entity)
                || crate::game::ai::encounter::danger::stop_short(world, grids, entity)
                || world.get::<crate::game::ai::Engaged>(entity).is_some()
                || crate::game::jobs::work(world, grids, entity)
            {
                continue;
            }
            // Orders, or the wait after them, come before the routine.
            if !broken && crate::game::pawn_orders::carry_out(world, grids, entity) {
                continue;
            }
            // The alarm keeps them from it too.
            if !broken && crate::game::defence::stand_to(world, grids, entity) {
                continue;
            }
            // Then to bed, when it is time.
            if !broken && crate::game::sleep::turn_in(world, grids, entity) {
                continue;
            }
            // Off work, something fun.
            if !broken && crate::game::fun::play(world, grids, entity) {
                continue;
            }
            // Read routine into locals to avoid holding &mut world across accesses.
            let mut routine = match world.get::<Routine>(entity).cloned() {
                Some(r) => r,
                None => continue,
            };

            // 1. The hour says where they should be; the broken stay home.
            let phase = match broken {
                true => crate::game::routine::Phase::Home,
                false => crate::game::clock::phase(world, entity),
            };
            if routine.phase != phase {
                routine.phase = phase;
                // Clear Path at once so they plan the new route this tick.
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

            // Bleeding crew head for the medbay and wait there; a path the
            // other way is dropped, so they plan afresh (`retarget`).
            let Some(routine_def) = defs(world).routine(routine.def_index).copied() else {
                continue;
            };
            let bleeding = world
                .get::<crate::game::medical::Body>(entity)
                .is_some_and(|b| b.is_bleeding());
            let (spot, to_medbay) =
                crate::game::routine::goal_spot(&routine_def, routine.phase, bleeding);
            retarget(world, entity, &routine_def, to_medbay);

            // 3. If Path is empty, plan.
            let path_empty = world
                .get::<Path>(entity)
                .map(|p| p.0.is_empty())
                .unwrap_or(true);
            if !path_empty {
                // Write back routine and continue.
                if let Some(mut r) = world.get_mut::<Routine>(entity) {
                    *r = routine.clone();
                }
                continue;
            }

            let room = spot.room;
            let Some(here) = world.get::<Position>(entity).copied() else {
                continue;
            };
            let grids: &Grids = grids;
            // The spot's level: the room and wandering are there.
            let Some(level) = grids.get(GridId(spot.grid)).and_then(|g| g.level(spot.z)) else {
                continue;
            };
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
                // At the medbay they wait: no wandering.
                Some(true) if to_medbay => {
                    if let Some(mut r) = world.get_mut::<Routine>(entity) {
                        *r = routine.clone();
                    }
                }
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
                                level,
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
                        }
                    }
                    // Wait before the next wander whatever came of this one:
                    // walked, rejected (outside the room or not enterable)
                    // or unreachable. Otherwise a failed try is retried
                    // every tick, drawing from the RNG and searching again.
                    routine.idle_ticks_left = rng_range(
                        world,
                        crate::game::routine::WANDER_MIN_TICKS,
                        crate::game::routine::WANDER_MAX_TICKS,
                    );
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
    });
}

/// Drop `entity`'s path when it leads the wrong way: anywhere but the
/// medbay spot while they head there (`to_medbay`), or to the medbay once
/// they no longer need it. A routine without a medbay keeps its path.
fn retarget(
    world: &mut World,
    entity: Entity,
    def: &crate::game::routine::RoutineDef,
    to_medbay: bool,
) {
    let Some(medbay) = def.medbay.map(|m| m.position()) else {
        return;
    };
    let Some(mut path) = world.get_mut::<Path>(entity) else {
        return;
    };
    let ends_there = path.0.last() == Some(&medbay);
    if !path.0.is_empty() && ends_there != to_medbay {
        path.0.clear();
    }
}

/// What the crew systems' queries read: each crew member and its id.
type CrewIds = (Entity, &'static crate::game::world::PersistId);

/// Who `crew_plan_system` plans for: crew, and anyone else with orders.
type Planned = Or<(
    With<Crew>,
    With<crate::game::pawn_orders::OrderQueue>,
    With<crate::game::pawn_orders::GraceWait>,
)>;

/// The people a crew system is for, in ascending `PersistId` order (never query order, AGENTS.md
/// Rule #5). The query is the system's own, so it is built once and
/// visits only crew, not every entity with an id (items included).
fn crew_in_order<F: QueryFilter>(world: &World, crew: &mut QueryState<CrewIds, F>) -> Vec<Entity> {
    let mut found: Vec<(u64, Entity)> = crew.iter(world).map(|(e, id)| (id.0, e)).collect();
    found.sort_unstable_by_key(|(id, _)| *id);
    found.into_iter().map(|(_, e)| e).collect()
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

pub mod flee;

#[cfg(test)]
mod flee_tests;
#[cfg(test)]
mod load_tests;
#[cfg(test)]
mod medbay_tests;
/// Whether `who` at `here` may cycle the sealed airlock at `to`
/// ([`spacewalk::through_lock`]): the suited, and those out in space.
fn may_cycle(world: &World, grids: &Grids, who: Entity, here: Position, to: Position) -> bool {
    spacewalk::through_lock(grids, defs(world), to)
        && (spacewalk::is_outside(grids, here) || spacewalk::is_suited(world, who))
}

#[cfg(test)]
mod tests;
