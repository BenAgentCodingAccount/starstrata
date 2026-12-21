use super::*;
use crate::game::dock::{dock, undock};
use crate::game::heading::Heading;
use crate::game::world::{PlayerCommand, Position};
use crate::game::{GameEngine, GridId};

const SHIP: GridId = GridId(1);
const OUTPOST: GridId = GridId(2);

#[test]
fn the_outpost_is_an_anchored_two_level_station_with_two_ports() {
    let engine = GameEngine::new_demo_scene();
    let outpost = engine.grids().get(OUTPOST).expect("the outpost");
    assert!(outpost.anchored);
    assert_eq!(outpost.transform, OUTPOST_TRANSFORM);
    assert_eq!(outpost.levels.zs(), -1..=0);
    let top = &outpost.level(0).unwrap().tile_map;
    let ports = crate::game::dock::ports(top);
    assert_eq!(ports, [((0, 5), (-1, 0)), ((13, 5), (1, 0))]);
    let lower = &outpost.level(-1).unwrap().tile_map;
    assert!(crate::game::dock::ports(lower).is_empty());
}

#[test]
fn one_reactor_lights_both_levels_through_the_riser() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let outpost = engine.grids().get(OUTPOST).unwrap();
    let lit = |z: i16, (x, y): (u16, u16)| outpost.level(z).unwrap().light.light(x, y).level;
    assert_eq!(lit(0, (2, 1)), 15, "the wall light beside the reactor");
    assert_eq!(
        lit(-1, (10, 1)),
        15,
        "the wall light below, through the riser"
    );
}

/// The demo with the shuttle undocked and posed at `transform`.
fn shuttle_at(transform: GridTransform) -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    undock(engine.grids_mut(), SHIP, |_| false).unwrap();
    engine.grids_mut().get_mut(SHIP).unwrap().transform = transform;
    engine
}

#[test]
fn the_shuttle_docks_at_the_east_port_unturned() {
    // The shuttle's port (2, 8) on the tile just east of the outpost's
    // east port (13, 5): world (156 + 14, 85 + 5).
    let mut engine = shuttle_at(GridTransform::at_tile(168, 82, 0));
    let link = dock(engine.grids_mut(), SHIP).expect("docks");
    assert_eq!(link.parent.grid, OUTPOST);
    assert_eq!(link.parent.tile, OUTPOST_PORTS[1]);
    assert_eq!(link.turn, 0);
}

#[test]
fn the_shuttle_docks_at_the_west_port_turned_half_round() {
    // Turned half round, the shuttle's tile (2, 8) has its centre at its
    // origin minus (2.5, 8.5): put it on world (155, 90), just west of the
    // west port.
    let mut engine = shuttle_at(GridTransform::at_tile(158, 99, 0x8000));
    let link = dock(engine.grids_mut(), SHIP).expect("docks");
    assert_eq!(link.parent.grid, OUTPOST);
    assert_eq!(link.parent.tile, OUTPOST_PORTS[0]);
    assert_eq!(link.turn, 2);
    // The station's port is far away, so it was never a candidate.
    assert!(engine.grids().docks.parent_link(SHIP).is_some());
}

#[test]
fn flying_east_the_shuttle_stops_against_the_outpost() {
    use crate::game::demo_scene::{SHUTTLE_MARGIN, SHUTTLE_WIDTH};
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    let (hx, hy) = crate::game::demo_scene::SHUTTLE_HELM;
    engine
        .ecs
        .entity_mut(player)
        .insert((Position::new(SHIP, hx, hy + 1, 0), Heading::N));
    engine.enqueue(PlayerCommand::Interact);
    engine.tick();
    engine.enqueue(PlayerCommand::Undock);
    engine.tick();
    assert_eq!(engine.take_notice(), Some("Undocked"));
    engine.enqueue(PlayerCommand::Helm {
        forward: 0,
        strafe: 1,
        turn: 0,
    });
    let mut hit = false;
    for _ in 0..250 {
        engine.tick();
        if engine.take_notice() == Some("Collision") {
            hit = true;
            break;
        }
    }
    assert!(hit, "it ran into the outpost");
    let east_edge = engine.grids().get(SHIP).unwrap().transform.x
        + i64::from(SHUTTLE_WIDTH - SHUTTLE_MARGIN) * 65536;
    let outpost_west = OUTPOST_TRANSFORM.x;
    assert!(east_edge <= outpost_west, "never inside the outpost");
    assert!(outpost_west - east_edge < 65536 / 50, "stopped at its hull");
}
