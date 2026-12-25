//! What fire extinguishers spray, on screen: a white cloud flying from the
//! nozzle to where it is aimed, spreading and thinning out.
//!
//! Presentation only: the sprays are the simulation's
//! ([`GameEngine::sprays`]), told for a few ticks.

use crate::game::fire::extinguish::Spray;
use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::shots::place::{layer_of, middle, seen_from};
use crate::render::snapshot::{Dab, RenderSnapshot};
use crate::render::sprite_registry::{Effect, SpriteRegistry};

/// Puffs in a spray.
const PUFFS: i64 = 7;
/// Ticks one takes to be gone.
const TICKS: i64 = 6;

/// Put the sprays of `engine` on `snapshot`. Returns whether any is in view.
pub fn push_sprays(snapshot: &mut RenderSnapshot, engine: &GameEngine) -> bool {
    let sprays = engine.sprays();
    if sprays.is_empty() {
        return false;
    }
    let sprites = SpriteRegistry::new(engine.defs());
    let mut in_view = false;
    for (spray, age) in sprays {
        let Some((_, pose)) = layer_of(snapshot, engine, spray.from) else {
            continue;
        };
        in_view = true;
        let puffs = (0..PUFFS).filter_map(|i| puff(&spray, i, age as i64, &sprites));
        let puffs: Vec<Dab> = puffs.map(|dab| seen_from(pose, dab)).collect();
        snapshot.shots.extend(puffs);
    }
    in_view
}

/// Puff `i` of `spray`, `age` ticks after it; `None` once it is gone.
fn puff(spray: &Spray, i: i64, age: i64, sprites: &SpriteRegistry) -> Option<Dab> {
    let left = TICKS - age;
    if left <= 0 {
        return None;
    }
    let (from, to) = (spray.from, spray.to);
    let along = |a: u16, b: u16| middle(a) + (middle(b) - middle(a)) * (i + 1) / PUFFS;
    // Wider the farther out, and as it ages.
    let size = TILE * (2 + i) / 8 + TILE * age / 10;
    let sway = [0, 1, -1][(i % 3) as usize] * TILE * i / 40;
    let across = from.x.abs_diff(to.x) > from.y.abs_diff(to.y);
    let (sx, sy) = if across { (0, sway) } else { (sway, 0) };
    Some(Dab {
        at: (along(from.x, to.x) + sx, along(from.y, to.y) + sy),
        size: (size, size),
        angle: 0,
        picture: Some(sprites.effect(Effect::Dust)),
        color: (232, 240, 248, (220 * left / TICKS) as u8),
        glow: false,
    })
}
