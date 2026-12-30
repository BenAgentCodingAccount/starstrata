//! Mining modules at work on screen: the beam from the drill to its rock,
//! the sparks and chips that fly off it, and an outline on the rock tile
//! that fills as it goes.
//!
//! Presentation only, like the flames: what is drilled is the simulation's
//! ([`crate::game::mining::status`]); the rest follows from the time and the
//! tile, so nothing is kept and nothing is saved.

use std::time::{Duration, Instant};

use crate::game::mining::{modules, status, Status};
use crate::game::world::Position;
use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::shots::burst::{mix, pieces, BurstKind};
use crate::render::shots::look::PX;
use crate::render::shots::place::{angle_of, layer_of, light_at, lit, middle, seen_from};
use crate::render::snapshot::{Color, Dab, RenderSnapshot};
use crate::render::square::square;

/// How often a new burst of each kind flies off the rock.
const BURSTS: [(BurstKind, Duration); 2] = [
    (BurstKind::Chips, Duration::from_millis(350)),
    (BurstKind::Sparks, Duration::from_millis(110)),
];
/// How long the beam takes to swell and thin again.
const PULSE: Duration = Duration::from_millis(240);
/// The beam's core and the glow round it.
const CORE: Color = (255, 240, 200, 235);
const GLOW: Color = (255, 170, 70, 90);
/// The outline of the rock tile.
const EDGE: Color = (255, 190, 90, 210);

/// The mining on screen, since the window opened.
#[derive(Debug)]
pub struct Drilling {
    since: Instant,
    working: bool,
}

impl Default for Drilling {
    fn default() -> Self {
        Self {
            since: Instant::now(),
            working: false,
        }
    }
}

impl Drilling {
    /// Whether anything is drilled in view, so frames must keep coming.
    pub fn animating(&self) -> bool {
        self.working
    }

    /// Put the mining of `engine` as it looks `now` on `snapshot`, over
    /// what is there.
    pub fn apply(&mut self, snapshot: &mut RenderSnapshot, engine: &GameEngine, now: Instant) {
        let age = now.saturating_duration_since(self.since);
        self.working = push_drilling(snapshot, engine, age);
    }
}

/// Put the mining of `engine`, `age` into its flicker, on `snapshot`.
/// Returns whether any is in view.
pub fn push_drilling(snapshot: &mut RenderSnapshot, engine: &GameEngine, age: Duration) -> bool {
    let grids = engine.grids();
    let sector = engine.view_grid().sector;
    let mut any = false;
    for ship in grids.in_sector(sector).filter(|g| g.mining_on) {
        for module in modules(ship) {
            let doing = status(grids, engine.defs(), module);
            if let Some(Status::Drilling { rock, pct, .. }) = doing {
                any |= push_one(snapshot, engine, (module, rock), pct, age);
            }
        }
    }
    any
}

/// Put the work of the module at `module` on the rock at `rock`, `pct`
/// percent done, on `snapshot`, if they are in view.
fn push_one(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    (module, rock): (Position, Position),
    pct: u32,
    age: Duration,
) -> bool {
    let level = engine
        .grids()
        .get(module.grid)
        .and_then(|g| g.level(module.z));
    let Some(facing) = level.map(|l| l.tile_map.heading(module.x, module.y)) else {
        return false;
    };
    let Some((_, ship)) = layer_of(snapshot, engine, module) else {
        return false;
    };
    let Some((layer, ground)) = layer_of(snapshot, engine, rock) else {
        return false;
    };
    // The beam lights the bits it throws off.
    let light = light_at(layer, rock).max(190);

    let fill = (EDGE.0, EDGE.1, EDGE.2, (pct.min(100) * 110 / 100) as u8);
    let outline = square(rock.x, rock.y, fill, EDGE);
    let mut shown: Vec<Dab> = outline.map(|dab| seen_from(ground, dab)).collect();

    // From the drill's tip to the near side of the rock.
    let tip = |c: u16, d: i8| middle(c) + i64::from(d) * TILE * 7 / 16;
    let from = ship.to_parent(tip(module.x, facing.dx()), tip(module.y, facing.dy()));
    let heart = ground.to_parent(middle(rock.x), middle(rock.y));
    let way = angle_of(heart.0 - from.0, heart.1 - from.1);
    let (dx, dy) = crate::game::trig::rotate(TILE * 3 / 8, 0, way);
    let hit = (heart.0 - dx, heart.1 - dy);
    shown.extend(beam(from, hit, way, age));

    let seed = mix(
        u32::from(rock.x) << 16 | u32::from(rock.y),
        u32::from(rock.grid.0),
    );
    for (kind, every) in BURSTS {
        shown.extend(spray(kind, every, hit, way, seed, age).map(|dab| lit(dab, light)));
    }
    snapshot.shots.extend(shown);
    true
}

/// The beam from `from` to `to`, which lies `way`: a bright core in a glow.
fn beam(from: (i64, i64), to: (i64, i64), way: u16, age: Duration) -> [Dab; 2] {
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    let long = (x as f64).hypot(y as f64) as i64;
    let turn = age.as_secs_f32() / PULSE.as_secs_f32() * std::f32::consts::TAU;
    let swell = |wide: i64| (wide as f32 * (1.0 + 0.3 * turn.sin())) as i64;
    [(5 * PX, GLOW), (2 * PX, CORE)].map(|(wide, color)| Dab {
        at: ((from.0 + to.0) / 2, (from.1 + to.1) / 2),
        size: (long, swell(wide)),
        angle: way,
        picture: None,
        color,
        glow: true,
    })
}

/// The bursts of `kind` in the air: one thrown back from `at` each `every`,
/// each until it is over.
fn spray(
    kind: BurstKind,
    every: Duration,
    at: (i64, i64),
    way: u16,
    seed: u32,
    age: Duration,
) -> impl Iterator<Item = Dab> {
    let newest = (age.as_millis() / every.as_millis()) as u32;
    let alive = (kind.life().as_millis() / every.as_millis()) as u32;
    (newest.saturating_sub(alive)..=newest).flat_map(move |n| {
        let old = age.saturating_sub(every * n);
        pieces(kind, at, way.wrapping_add(0x8000), mix(seed, n), old)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::demo_scene::SHUTTLE_HELM;
    use crate::game::world::{Heading, TileKind};
    use crate::game::{GridId, GridTransform};

    const SHIP: GridId = GridId(1);
    const MODULE: (u16, u16) = (13, 4);

    /// The shuttle, seen from aboard, its module's drill two tiles off a
    /// lone rock.
    fn at_work(on: bool) -> GameEngine {
        let mut engine = GameEngine::new_demo_scene();
        let player = engine.player().unwrap();
        let by_helm = Position::new(SHIP, SHUTTLE_HELM.0, SHUTTLE_HELM.1 + 1, 0);
        engine.ecs.entity_mut(player).insert(by_helm);
        let ship = engine.grids_mut().get_mut(SHIP).unwrap();
        ship.mining_on = on;
        ship.auto_mine = true;
        let map = &mut ship.level_mut(0).unwrap().tile_map;
        map.set_tile(MODULE.0, MODULE.1, TileKind::MiningModule)
            .unwrap();
        map.set_heading(MODULE.0, MODULE.1, Heading::E).unwrap();
        let (x, y) = (i64::from(MODULE.0) + 3, i64::from(MODULE.1));
        let at = ship.transform;
        let rock = crate::game::world::TileMap::filled(1, 1, TileKind::AsteroidRock);
        let pose = GridTransform {
            x: at.x + x * TILE,
            y: at.y + y * TILE,
            ..at
        };
        engine.grids_mut().spawn_grid(rock, pose, true);
        engine.tick();
        engine
    }

    #[test]
    fn a_module_at_work_has_a_beam_to_its_rock_and_bits_flying_off() {
        let engine = at_work(true);
        let mut snapshot = crate::render::build_snapshot(&engine);
        let age = Duration::from_millis(1000);
        assert!(push_drilling(&mut snapshot, &engine, age));
        let beam = snapshot.shots.iter().find(|d| d.color == CORE).unwrap();
        assert_eq!(beam.angle, 0, "east");
        let ends = (beam.at.0 - beam.size.0 / 2, beam.at.0 + beam.size.0 / 2);
        assert!(ends.0 > middle(MODULE.0) && ends.0 < middle(MODULE.0) + TILE / 2);
        assert!(ends.1 > middle(MODULE.0) + 2 * TILE && ends.1 < middle(MODULE.0) + 3 * TILE);
        let edges = snapshot.shots.iter().filter(|d| d.color == EDGE);
        assert_eq!(edges.count(), 4, "the rock is outlined");
        assert!(snapshot.shots.len() > 5 + 2 + 7, "sparks and chips");
    }

    #[test]
    fn a_module_switched_off_shows_nothing() {
        let engine = at_work(false);
        let mut snapshot = crate::render::build_snapshot(&engine);
        assert!(!push_drilling(&mut snapshot, &engine, Duration::ZERO));
        assert!(snapshot.shots.is_empty());
    }
}
