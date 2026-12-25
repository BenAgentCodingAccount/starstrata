//! Things on fire on screen: flames over them, smoke above, and the light
//! they throw round the room, flickering. What has burnt some and gone out
//! is charred.
//!
//! Presentation only: what burns is the simulation's
//! ([`GameEngine::burnt_items`], [`GameEngine::fires`]); the rest follows from the time and the tile, so
//! nothing is kept and nothing is saved.

use std::time::{Duration, Instant};

use crate::game::view::ThingKind;
use crate::game::world::Position;
use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::shots::light::tint_up;
use crate::render::shots::place::{layer_of, light_at, lit, middle, seen_from};
use crate::render::snapshot::{Dab, RenderSnapshot, SpriteId};
use crate::render::sprays::push_sprays;
use crate::render::sprite_registry::{Effect, SpriteRegistry};

/// How long each picture of the flames shows.
const FRAME: Duration = Duration::from_millis(95);
/// How long the light keeps one brightness.
const FLICKER: Duration = Duration::from_millis(130);
/// How brightly flames light their tile: a level less each tile away, plus
/// up to [`FLARE`] as they flicker.
const LIGHT: u8 = 9;
const FLARE: u32 = 2;
/// The colour of their light.
const HUE: [u8; 3] = [255, 146, 58];
/// How big the flames are, in 1/65536 tiles.
const SIZE: i64 = TILE * 5 / 4;
/// How long a puff of smoke rises, and how many there are at once.
const PUFF: Duration = Duration::from_millis(1500);
const PUFFS: u32 = 3;

/// The fires on screen, since the window opened.
#[derive(Debug)]
pub struct Flames {
    since: Instant,
    burning: bool,
}

impl Default for Flames {
    fn default() -> Self {
        Self {
            since: Instant::now(),
            burning: false,
        }
    }
}

impl Flames {
    /// Whether anything burns in view, so frames must keep coming.
    pub fn animating(&self) -> bool {
        self.burning
    }

    /// Put the fires of `engine` as they look `now` on `snapshot`, over
    /// what is there.
    pub fn apply(&mut self, snapshot: &mut RenderSnapshot, engine: &GameEngine, now: Instant) {
        let age = now.saturating_duration_since(self.since);
        let flames = push_flames(snapshot, engine, age);
        self.burning = push_sprays(snapshot, engine) || flames;
    }
}

/// Put the fires of `engine`, `age` into their dance, on `snapshot`.
/// Returns whether any is in view.
pub fn push_flames(snapshot: &mut RenderSnapshot, engine: &GameEngine, age: Duration) -> bool {
    let burnt = engine.burnt_items();
    let fires = engine.fires();
    if burnt.is_empty() && fires.is_empty() {
        return false;
    }
    let sprites = SpriteRegistry::new(engine.defs());
    for item in burnt {
        let Some((layer, pose)) = layer_of(snapshot, engine, item.at) else {
            continue;
        };
        let Some(picture) = sprites.id(ThingKind::Item(item.kind)) else {
            continue;
        };
        let light = light_at(layer, item.at);
        let char = lit(charred(item.at, picture, item.alight), light);
        snapshot.shots.push(seen_from(pose, char));
    }
    let mut in_view = false;
    for &tile in &fires {
        let Some((layer, pose)) = layer_of(snapshot, engine, tile) else {
            continue;
        };
        in_view = true;
        let from = (i64::from(tile.x), i64::from(tile.y));
        tint_up(layer, engine.defs(), from, (brightness(tile, age), HUE));
        let puffs = (0..PUFFS).map(|i| puff(tile, i, age, &sprites));
        let dabs: Vec<Dab> = puffs.chain([flame(tile, age, &sprites)]).collect();
        let dabs = dabs.into_iter().map(|dab| seen_from(pose, dab));
        snapshot.shots.extend(dabs);
    }
    in_view
}

/// The black over a burnt item, in its own shape: `picture` is the item's.
fn charred(tile: Position, picture: SpriteId, alight: bool) -> Dab {
    Dab {
        at: (middle(tile.x), middle(tile.y)),
        size: (TILE, TILE),
        angle: 0,
        picture: Some(picture),
        color: (52, 40, 36, if alight { 130 } else { 215 }),
        glow: false,
    }
}

/// A number of its own for each tile, so fires don't dance in step.
fn seed(tile: Position) -> u32 {
    (u32::from(tile.x).wrapping_mul(0x9E37_79B1) ^ u32::from(tile.y).wrapping_mul(0x85EB_CA77))
        .rotate_left(13)
        .wrapping_mul(0xC2B2_AE3D)
}

/// How many whole `each`es fit in `age`.
fn count(age: Duration, each: Duration) -> u32 {
    (age.as_millis() / each.as_millis()) as u32
}

/// How brightly the fire on `tile` shines now.
fn brightness(tile: Position, age: Duration) -> u8 {
    let step = count(age, FLICKER).wrapping_mul(0x9E37_79B1) ^ seed(tile);
    let roll = step.rotate_left(11).wrapping_mul(0x2545_F491) >> 16;
    LIGHT + (roll % (FLARE + 1)) as u8
}

/// The flames on `tile`: their picture now, standing on its bottom edge.
fn flame(tile: Position, age: Duration, sprites: &SpriteRegistry) -> Dab {
    let n = count(age, FRAME).wrapping_add(seed(tile) >> 8) as usize;
    let picture = Effect::FLAMES[n % Effect::FLAMES.len()];
    let foot = (i64::from(tile.y) + 1) * TILE;
    Dab {
        at: (middle(tile.x), foot - SIZE / 2),
        size: (SIZE, SIZE),
        angle: 0,
        picture: Some(sprites.effect(picture)),
        color: (255, 255, 255, 255),
        glow: true,
    }
}

/// Puff `i` of the smoke over `tile`: rising, spreading and thinning out.
fn puff(tile: Position, i: u32, age: Duration, sprites: &SpriteRegistry) -> Dab {
    let whole = PUFF.as_millis() as i64;
    let start = whole * i64::from(i) / i64::from(PUFFS) + i64::from(seed(tile) % 700);
    let t = (age.as_millis() as i64 + start) % whole;
    let sway = [-1, 1, 0][i as usize % 3] * TILE / 6;
    let size = TILE / 2 + TILE / 2 * t / whole;
    Dab {
        at: (
            middle(tile.x) + sway * t / whole,
            i64::from(tile.y) * TILE - TILE * t / whole,
        ),
        size: (size, size),
        angle: 0,
        picture: Some(sprites.effect(Effect::Dust)),
        color: (70, 66, 64, (150 * (whole - t) / whole) as u8),
        glow: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::fire::Burning;
    use crate::render::snapshot::build_snapshot;

    /// The demo with the debug fire lit.
    fn on_fire() -> (GameEngine, Position) {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let at = engine.debug_start_fire().unwrap();
        (engine, at)
    }

    #[test]
    fn a_fire_shows_flames_that_move_and_light_the_room_in_their_colour() {
        let (engine, at) = on_fire();
        assert!(engine.burnt_items().iter().any(|b| b.at == at && b.alight));
        let shown = |ms| {
            let mut snapshot = build_snapshot(&engine);
            assert!(push_flames(
                &mut snapshot,
                &engine,
                Duration::from_millis(ms)
            ));
            snapshot
        };
        let first = shown(0);
        let flames = |s: &RenderSnapshot| {
            let glowing = s.shots.iter().find(|d| d.glow);
            glowing.expect("flames that shine").picture
        };
        assert_ne!(flames(&first), flames(&shown(95)), "they move");
        assert_eq!(flames(&first), flames(&shown(95 * 6)), "round and round");
        let i = usize::from(at.y) * first.width as usize + usize::from(at.x);
        assert!(first.light[i] >= LIGHT);
        let bright: std::collections::HashSet<u8> =
            (0..20).map(|n| brightness(at, FLICKER * n)).collect();
        assert!(bright.len() > 1, "it flickers: {bright:?}");
    }

    #[test]
    fn nothing_burns_without_a_fire_and_what_burnt_is_charred() {
        let engine = GameEngine::new_demo_scene();
        let mut snapshot = build_snapshot(&engine);
        assert!(!push_flames(&mut snapshot, &engine, Duration::ZERO));
        assert!(snapshot.shots.is_empty());

        let (mut engine, at) = on_fire();
        let item = engine
            .ecs
            .query_filtered::<bevy_ecs::entity::Entity, bevy_ecs::query::With<Burning>>()
            .single(&engine.ecs);
        engine.ecs.entity_mut(item).remove::<Burning>();
        let mut snapshot = build_snapshot(&engine);
        assert!(!push_flames(&mut snapshot, &engine, Duration::ZERO));
        assert_eq!(snapshot.shots.len(), 1, "a charred box, no flames");
        assert_eq!(snapshot.shots[0].at, (middle(at.x), middle(at.y)));
    }
}
