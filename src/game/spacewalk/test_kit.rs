//! People outside and adrift, for the tests of whatever shows or meets them.

use bevy_ecs::entity::Entity;

use super::drift::Drifting;
use super::tests::put;
pub(crate) use super::tests::suit_up;
use crate::game::demo_scene::STATION_MIN_X;
use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::game::sector::SectorId;
use crate::game::world::{Heading, PlayerCommand, Position};
use crate::game::GameEngine;

/// Holding on to the station's west side.
pub(crate) const HOLD: (u16, u16) = (STATION_MIN_X - 1, 80);

pub(crate) fn give(engine: &mut GameEngine, command: PlayerCommand) {
    engine.enqueue(command);
    engine.tick();
}

/// The demo with the player just off the station's west side, going west.
pub(crate) fn pushed_off(suited: bool) -> (GameEngine, Entity) {
    let mut engine = GameEngine::new_demo_scene();
    let who = put(&mut engine, Position::primary(HOLD.0, HOLD.1), Heading::W);
    if suited {
        suit_up(&mut engine, who);
        give(&mut engine, PlayerCommand::ToggleInternals);
    }
    give(&mut engine, PlayerCommand::PushOff { dx: -1, dy: 0 });
    (engine, who)
}

/// Put `who` adrift at `(x, y)` tiles of the home sector, by `v`.
pub(crate) fn adrift_at(engine: &mut GameEngine, who: Entity, (x, y): (i64, i64), v: (i64, i64)) {
    let body = Drifting {
        sector: SectorId::HOME,
        x: x * TILE + TILE / 2,
        y: y * TILE + TILE / 2,
        vx: v.0,
        vy: v.1,
        z: 0,
        heading_angle: 0,
        ang_vel: 0,
        camera_angle: 0,
        rcs_armed: false,
        left_grid: None,
        left_cleared: false,
        ejected: false,
    };
    engine.ecs.entity_mut(who).remove::<Position>().insert(body);
}
