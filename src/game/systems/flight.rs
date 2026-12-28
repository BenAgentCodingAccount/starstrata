//! Flight: the helm controls and moving grids through space.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::collision::TileImpacts;
use crate::game::defs::Defs;
use crate::game::engine::PossessedActor;
use crate::game::grid::{GridId, GridVelocity, Grids};
use crate::game::orders::take_commands;
use crate::game::schedule::with_grids;
use crate::game::systems::{notify, Notice};
use crate::game::thrust::push;
use crate::game::trig::rotate;
use crate::game::world::{Piloting, PlayerCommand, Position, TileKind};

/// How far a grid at full speed moves each tick: 0.4 tiles, in 1/65536 tiles.
pub const FLIGHT_SPEED: i64 = 26_214;

/// How far a full turn of the helm turns a grid each tick at full speed: about
/// 3 degrees, in binary-angle steps.
pub const TURN_RATE: i16 = 546;

/// Flight system: runs the helm commands, then moves every flown grid.
///
/// - `PlayerCommand::Helm` sets the controls of its actor's `Piloting`;
///   `PlayerCommand::LeaveHelm` removes it.
/// - A pilot whose helm tile is no longer a helm, or who is no longer on
///   the grid they fly, stops piloting.
/// - Each grid's velocity is set from its pilot's controls: the local
///   thrust `(strafe, -forward)` turned by the grid's angle, and `turn` as
///   the turn rate, both slowed to what its engines can push
///   ([`crate::game::thrust`]; power as of the tick before). A grid with no
///   working engine, a grid with no pilot, a grid docked to a parent, and a
///   grid whose dock tree holds an anchored grid get a zero velocity.
///   There is no inertia yet: the velocity is the controls, each tick.
/// - Raiders' and traders' ships on their way get theirs
///   ([`crate::game::visitors`]).
/// - Each grid with a velocity moves by it, stopping at contact with any
///   other grid ([`crate::game::collision::fly`]); its velocity becomes the
///   move it really made. Each hit adds two [`TileImpacts`] (one per tile)
///   for the tile-damage system, and a stopped pilot gets a "Collision"
///   notice. Then every docked grid's transform is rebuilt from its tree's
///   root.
pub fn flight_system(world: &mut World) {
    let orders = take_commands(world, |c| {
        matches!(c, PlayerCommand::Helm { .. } | PlayerCommand::LeaveHelm)
    });
    for order in orders {
        helm_command(world, order.actor, order.command);
    }
    with_grids(world, |world, grids| {
        // Pilots whose helm is gone, or who are not beside it (within one
        // tile, where they took it, on its grid and level), let go.
        let mut pilots: Vec<(Entity, Piloting)> = Vec::new();
        let mut gone: Vec<Entity> = Vec::new();
        for (entity, pos, piloting) in world.query::<(Entity, &Position, &Piloting)>().iter(world) {
            let (hx, hy) = piloting.helm;
            let helm = grids
                .get(piloting.grid)
                .and_then(|g| g.level(piloting.z))
                .and_then(|l| l.tile_map.tile(hx, hy));
            let beside = pos.grid == piloting.grid
                && pos.z == piloting.z
                && pos.x.abs_diff(hx) <= 1
                && pos.y.abs_diff(hy) <= 1;
            if beside && helm == Some(TileKind::Helm) {
                pilots.push((entity, *piloting));
            } else {
                gone.push(entity);
            }
        }
        for entity in gone {
            world.entity_mut(entity).remove::<Piloting>();
        }
        pilots.sort_by_key(|(_, p)| (p.grid, p.z, p.helm));

        for grid in grids.iter_mut() {
            grid.velocity = GridVelocity::default();
        }
        for (_, piloting) in pilots {
            if !free_to_fly(grids, piloting.grid) {
                continue;
            }
            if !is_steered(&piloting) {
                continue;
            }
            let defs = world.resource::<Defs>();
            let share = i64::from(push(grids, defs, piloting.grid).permille());
            let Some(grid) = grids.get_mut(piloting.grid) else {
                continue;
            };
            let mut speed = FLIGHT_SPEED * share / 1000;
            if piloting.strafe != 0 && piloting.forward != 0 {
                // Both ways at once is no faster.
                speed = speed * 181 / 256;
            }
            let local_x = i64::from(piloting.strafe) * speed;
            let local_y = -i64::from(piloting.forward) * speed;
            let (vx, vy) = rotate(local_x, local_y, grid.transform.angle);
            let turn = i16::from(piloting.turn) * (i64::from(TURN_RATE) * share / 1000) as i16;
            // Two pilots on one grid add up; one is the usual case.
            grid.velocity.x += vx;
            grid.velocity.y += vy;
            grid.velocity.angle = grid.velocity.angle.wrapping_add(turn);
        }
        crate::game::raid::steer(world, grids);
        crate::game::trade::steer(world, grids);
        // Move, stopping at contact; the velocity becomes the move made.
        let collides = crate::game::collision::collides_by_kind(world.resource::<Defs>());
        let (impacts, stopped) = crate::game::collision::fly(grids, &collides);
        let flown = world
            .get_resource::<PossessedActor>()
            .and_then(|d| d.0)
            .and_then(|p| world.get::<Piloting>(p))
            .map(|p| grids.docks.root(p.grid));
        if stopped.iter().any(|s| Some(s.root) == flown) {
            world.insert_resource(Notice("Collision"));
        }
        world
            .get_resource_or_insert_with(TileImpacts::default)
            .0
            .extend(impacts);
        crate::game::dock::update_transforms(grids);
    });
}

/// Carry out `actor`'s helm command.
fn helm_command(world: &mut World, actor: Entity, command: PlayerCommand) {
    match command {
        PlayerCommand::Helm {
            forward,
            strafe,
            turn,
        } => {
            if let Some(mut piloting) = world.get_mut::<Piloting>(actor) {
                piloting.forward = forward.signum();
                piloting.strafe = strafe.signum();
                piloting.turn = turn.signum();
            }
        }
        PlayerCommand::LeaveHelm => {
            let left = world.entity_mut(actor).take::<Piloting>();
            if left.is_some() {
                notify(world, actor, "Left the helm");
            }
        }
        _ => {}
    }
}

/// Whether the pilot wants to go anywhere.
fn is_steered(piloting: &Piloting) -> bool {
    (piloting.forward, piloting.strafe, piloting.turn) != (0, 0, 0)
}

/// Whether `grid` can move under its own helm: it is launched, not under way
/// between two sites, not docked to a parent, and nothing in its dock tree is anchored.
fn free_to_fly(grids: &Grids, grid: GridId) -> bool {
    let held = |g: &crate::game::grid::Grid| g.unfinished || g.sector.is_under_way();
    if grids.get(grid).is_none_or(held) || grids.docks.parent_link(grid).is_some() {
        return false;
    }
    grids
        .docks
        .tree(grid)
        .into_iter()
        .chain(std::iter::once(grid))
        .all(|id| grids.get(id).is_some_and(|g| !g.anchored))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::demo_scene::{SHUTTLE_HELM, SHUTTLE_TRANSFORM};
    use crate::game::heading::Heading;
    use crate::game::{GameEngine, GridTransform};

    const SHIP: GridId = GridId(1);

    /// The demo scene with the player at the shuttle's helm, undocked.
    fn at_the_helm() -> GameEngine {
        let mut engine = GameEngine::new_demo_scene();
        take_the_helm(&mut engine);
        engine.enqueue(PlayerCommand::Undock);
        engine.tick();
        assert_eq!(engine.take_notice(), Some("Undocked"));
        engine
    }

    fn take_the_helm(engine: &mut GameEngine) {
        let player = engine.player().expect("player");
        let (hx, hy) = SHUTTLE_HELM;
        engine
            .ecs
            .entity_mut(player)
            .insert((Position::new(SHIP, hx, hy + 1, 0), Heading::N));
        engine.enqueue(PlayerCommand::Interact);
        engine.tick();
        assert_eq!(engine.take_notice(), Some("At the helm"));
        assert_eq!(
            engine.piloting(),
            Some(Piloting::new(SHIP, 0, SHUTTLE_HELM)),
            "E on the helm takes it"
        );
    }

    fn helm(engine: &mut GameEngine, forward: i8, strafe: i8, turn: i8) {
        engine.enqueue(PlayerCommand::Helm {
            forward,
            strafe,
            turn,
        });
        engine.tick();
    }

    fn ship_transform(engine: &GameEngine) -> GridTransform {
        engine.grids().get(SHIP).unwrap().transform
    }

    #[test]
    fn forward_thrust_moves_the_ship_towards_its_nose() {
        let mut engine = at_the_helm();
        let start = ship_transform(&engine);
        helm(&mut engine, 1, 0, 0);
        let t = ship_transform(&engine);
        assert_eq!((t.x, t.y - start.y), (start.x, -FLIGHT_SPEED), "nose is up");
        // The controls hold from tick to tick.
        engine.tick();
        assert_eq!(ship_transform(&engine).y - start.y, -2 * FLIGHT_SPEED);
        assert_eq!(
            engine.grids().get(SHIP).unwrap().velocity,
            GridVelocity {
                x: 0,
                y: -FLIGHT_SPEED,
                angle: 0
            }
        );
        // Letting go stops it at once: no inertia yet.
        helm(&mut engine, 0, 0, 0);
        let stopped = ship_transform(&engine);
        engine.tick();
        assert_eq!(ship_transform(&engine), stopped);
    }

    #[test]
    fn strafe_and_turn_follow_the_ships_angle() {
        let mut engine = at_the_helm();
        let start = ship_transform(&engine);
        helm(&mut engine, 0, 1, 0);
        let t = ship_transform(&engine);
        assert_eq!((t.x - start.x, t.y), (FLIGHT_SPEED, start.y));
        // Clear of the station (a grid turns about its map's corner, so its
        // length swings west), then turn a quarter turn clockwise: the
        // nose points right.
        for _ in 0..100 {
            engine.tick();
        }
        helm(&mut engine, 0, 0, 1);
        for _ in 0..100 {
            if ship_transform(&engine).angle >= crate::game::trig::QUARTER_TURN {
                break;
            }
            engine.tick();
        }
        assert!(ship_transform(&engine).angle >= crate::game::trig::QUARTER_TURN);
        helm(&mut engine, 0, 0, 0);
        let turned = ship_transform(&engine);
        helm(&mut engine, 1, 0, 0);
        let t = ship_transform(&engine);
        assert!(t.x > turned.x, "thrust follows the nose round");
        assert!((t.y - turned.y).abs() < FLIGHT_SPEED / 4);
    }

    #[test]
    fn flying_slantwise_is_no_faster() {
        let mut engine = at_the_helm();
        helm(&mut engine, 1, 1, 0);
        let v = engine.grids().get(SHIP).unwrap().velocity;
        let fast = (v.x * v.x + v.y * v.y).isqrt();
        assert!((FLIGHT_SPEED * 98 / 100..=FLIGHT_SPEED).contains(&fast));
    }

    #[test]
    fn flying_into_the_station_stops_at_its_hull() {
        // Just undocked, the shuttle's port faces the station's: strafing
        // left (west) runs straight into it.
        let mut engine = at_the_helm();
        let start = ship_transform(&engine);
        helm(&mut engine, 0, -1, 0);
        assert_eq!(engine.take_notice(), Some("Collision"));
        assert_eq!(ship_transform(&engine), start, "touching already");
        assert_eq!(
            engine.grids().get(SHIP).unwrap().velocity,
            GridVelocity::default()
        );
        let impacts = engine.ecs.resource::<crate::game::collision::TileImpacts>();
        assert!(impacts.0.is_empty(), "the damage system drained them");
        // Backing off is fine.
        helm(&mut engine, 0, 1, 0);
        assert_eq!(ship_transform(&engine).x, start.x + FLIGHT_SPEED);
        assert_eq!(engine.take_notice(), None);
    }

    #[test]
    fn a_docked_ship_does_not_move_under_thrust() {
        let mut engine = GameEngine::new_demo_scene();
        take_the_helm(&mut engine);
        helm(&mut engine, 1, 1, 1);
        assert_eq!(ship_transform(&engine), SHUTTLE_TRANSFORM);
    }

    #[test]
    fn leaving_the_helm_stops_the_ship() {
        let mut engine = at_the_helm();
        helm(&mut engine, 1, 0, 0);
        engine.enqueue(PlayerCommand::LeaveHelm);
        engine.tick();
        assert_eq!(engine.take_notice(), Some("Left the helm"));
        assert_eq!(engine.piloting(), None);
        let here = ship_transform(&engine);
        engine.tick();
        assert_eq!(ship_transform(&engine), here);
    }

    #[test]
    fn moving_away_from_the_helm_lets_go_of_it() {
        let mut engine = at_the_helm();
        helm(&mut engine, 1, 0, 0);
        engine.enqueue(PlayerCommand::Move(crate::game::MoveIntent::right()));
        engine.tick();
        assert_eq!(engine.piloting(), None);
    }

    #[test]
    fn a_pilot_carried_away_from_the_helm_lets_go() {
        let mut engine = at_the_helm();
        let player = engine.player().unwrap();
        let (hx, hy) = SHUTTLE_HELM;
        *engine.ecs.get_mut::<Position>(player).unwrap() = Position::new(SHIP, hx, hy + 3, 0);
        helm(&mut engine, 1, 0, 0);
        assert_eq!(engine.piloting(), None);
    }

    #[test]
    fn a_pilot_whose_helm_is_gone_lets_go() {
        let mut engine = at_the_helm();
        helm(&mut engine, 1, 0, 0);
        let (hx, hy) = SHUTTLE_HELM;
        let _ = engine
            .grids_mut()
            .get_mut(SHIP)
            .unwrap()
            .level_mut(0)
            .unwrap()
            .tile_map
            .set_tile(hx, hy, TileKind::Floor);
        engine.tick();
        assert_eq!(engine.piloting(), None);
        let here = ship_transform(&engine);
        engine.tick();
        assert_eq!(ship_transform(&engine), here);
    }

    #[test]
    fn flight_and_controls_survive_a_save() {
        let mut engine = at_the_helm();
        helm(&mut engine, 1, -1, 1);
        engine.enqueue(PlayerCommand::Helm {
            forward: -1,
            strafe: 1,
            turn: 0,
        });
        engine.enqueue(PlayerCommand::LeaveHelm);
        let mut loaded = GameEngine::from_sim_state(&engine.sim_state()).unwrap();
        assert_eq!(loaded.piloting(), engine.piloting());
        for _ in 0..3 {
            engine.tick();
            loaded.tick();
            assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
        }
        assert_eq!(ship_transform(&loaded), ship_transform(&engine));
    }
}
