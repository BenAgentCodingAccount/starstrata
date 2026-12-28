//! Engines at work on screen: a flame behind each one with power while its
//! ship moves.
//!
//! Presentation only, like the drills ([`crate::render::drilling`]): which
//! engines work is the simulation's ([`crate::game::thrust`]); the flicker
//! follows from the time and the tile, so nothing is kept and nothing is
//! saved.

use std::time::{Duration, Instant};

use crate::game::thrust::engines;
use crate::game::world::{Heading, Position};
use crate::game::{GameEngine, GridTransform, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::shots::look::PX;
use crate::render::shots::place::{angle_of, layer_of, middle, seen_from};
use crate::render::snapshot::{Color, Dab, RenderSnapshot};

/// How long the flame takes to swell and thin again.
const PULSE: Duration = Duration::from_millis(170);
/// How long it is on average, and how many pieces it is made of, each
/// thinner and fainter than the one before.
const LONG: i64 = TILE * 7 / 4;
const PIECES: i64 = 7;
/// The hot core and the glow round it, at the nozzle, with how wide each is.
const CORE: (Color, i64) = ((225, 245, 255, 235), 7 * PX);
const GLOW: (Color, i64) = ((70, 150, 255, 110), 17 * PX);

/// The engines on screen, since the window opened.
#[derive(Debug)]
pub struct Exhaust {
    since: Instant,
    burning: bool,
}

impl Default for Exhaust {
    fn default() -> Self {
        Self {
            since: Instant::now(),
            burning: false,
        }
    }
}

impl Exhaust {
    /// Whether any burns in view, so frames must keep coming.
    pub fn animating(&self) -> bool {
        self.burning
    }

    /// Put the flames of `engine` as they look `now` on `snapshot`, over
    /// what is there.
    pub fn apply(&mut self, snapshot: &mut RenderSnapshot, engine: &GameEngine, now: Instant) {
        let age = now.saturating_duration_since(self.since);
        self.burning = push_exhaust(snapshot, engine, age);
    }
}

/// Put the flames of `engine`, `age` into their flicker, on `snapshot`.
/// Returns whether any is in view.
pub fn push_exhaust(snapshot: &mut RenderSnapshot, engine: &GameEngine, age: Duration) -> bool {
    let grids = engine.grids();
    let sector = engine.view_grid().sector;
    let mut any = false;
    let moving = |id| {
        let root = grids.get(grids.docks.root(id));
        root.is_some_and(|g| g.velocity != Default::default() || g.sector.is_under_way())
    };
    for ship in grids.in_sector(sector).filter(|g| moving(g.id)) {
        for (at, _) in engines(ship).filter(|&(_, powered)| powered) {
            let level = ship.level(at.z);
            let Some(facing) = level.map(|l| l.tile_map.heading(at.x, at.y)) else {
                continue;
            };
            let Some((_, pose)) = layer_of(snapshot, engine, at) else {
                continue;
            };
            any = true;
            snapshot.shots.extend(flame(at, facing, pose, age));
        }
    }
    any
}

/// The flame of the engine at `at`, which blows `facing`, on a grid at
/// `pose`.
fn flame(
    at: Position,
    facing: Heading,
    pose: GridTransform,
    age: Duration,
) -> impl Iterator<Item = Dab> {
    let (dx, dy) = (i64::from(facing.dx()), i64::from(facing.dy()));
    let way = angle_of(dx, dy);
    // Neighbours don't flicker as one.
    let own = f32::from(at.x) * 1.7 + f32::from(at.y) * 0.9;
    let turn = age.as_secs_f32() / PULSE.as_secs_f32() * std::f32::consts::TAU + own;
    let swell = 1.0 + 0.16 * turn.sin() + 0.07 * (turn * 2.3).sin();
    let piece = (LONG as f32 * swell) as i64 / PIECES;
    let nozzle = TILE * 13 / 32;
    [GLOW, CORE].into_iter().flat_map(move |(color, wide)| {
        (0..PIECES).map(move |i| {
            let out = nozzle + i * piece + piece / 2;
            let left = PIECES - i;
            let (r, g, b, a) = color;
            let dab = Dab {
                at: (middle(at.x) + dx * out, middle(at.y) + dy * out),
                size: (piece, wide * (left + 1) / (PIECES + 1)),
                angle: way,
                picture: None,
                color: (r, g, b, (i64::from(a) * left / PIECES) as u8),
                glow: true,
            };
            seen_from(pose, dab)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::demo_scene::SHUTTLE_HELM;
    use crate::game::world::{Piloting, PlayerCommand};
    use crate::game::GridId;

    const SHIP: GridId = GridId(1);

    fn shown(engine: &GameEngine) -> Vec<Dab> {
        let mut snapshot = crate::render::build_snapshot(engine);
        push_exhaust(&mut snapshot, engine, Duration::ZERO);
        snapshot.shots
    }

    #[test]
    fn engines_burn_behind_a_ship_while_it_moves() {
        let mut engine = GameEngine::new_demo_scene();
        let player = engine.player().unwrap();
        let (x, y) = SHUTTLE_HELM;
        engine.ecs.entity_mut(player).insert((
            Position::new(SHIP, x, y + 1, 0),
            Piloting::new(SHIP, 0, SHUTTLE_HELM),
        ));
        engine.enqueue(PlayerCommand::Undock);
        engine.tick();
        assert_eq!(shown(&engine), []);
        engine.enqueue(PlayerCommand::Helm {
            forward: 1,
            strafe: 0,
            turn: 0,
        });
        engine.tick();
        let fitted = engines(engine.grids().get(SHIP).unwrap()).count();
        let dabs = shown(&engine);
        assert_eq!(dabs.len(), fitted * 2 * PIECES as usize);
        assert!(dabs.iter().all(|d| d.glow));
        // Behind the stern: below every engine.
        let stern = engines(engine.grids().get(SHIP).unwrap());
        let stern = stern.map(|(at, _)| middle(at.y)).max().unwrap();
        assert!(dabs.iter().all(|d| d.at.1 > stern), "aft of the hull");
    }
}
