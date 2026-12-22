//! Bursts: the sparks, dust, arcs and drops a hit throws off. Each piece is
//! worked out from the burst's age and seed, so nothing is kept per piece.

use std::time::Duration;

use super::look::PX;
use crate::game::trig::rotate;
use crate::game::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::render::snapshot::{Color, Dab};
use crate::render::sprite_registry::{Effect, SpriteRegistry};

/// A kind of burst.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BurstKind {
    /// Off what a bullet hits.
    Sparks,
    /// Off what a bullet hits, slower and dull.
    Dust,
    /// Arcs of electricity.
    Zap,
    /// Drops of blood.
    Blood,
    /// Bits of rock off a drill.
    Chips,
}

/// How a kind's pieces fly.
struct Spray {
    pieces: u32,
    life: Duration,
    /// How far the fastest piece gets.
    reach: i64,
    /// How far to either side they scatter, as a binary angle.
    cone: i64,
    size: i64,
    color: Color,
    glow: bool,
}

impl BurstKind {
    fn spray(self) -> Spray {
        let ms = Duration::from_millis;
        match self {
            Self::Sparks => Spray {
                pieces: 8,
                life: ms(220),
                reach: TILE * 3 / 4,
                cone: 0x3000,
                size: PX + PX / 4,
                color: (255, 196, 90, 255),
                glow: true,
            },
            Self::Dust => Spray {
                pieces: 7,
                life: ms(450),
                reach: TILE / 2,
                cone: 0x3800,
                size: 3 * PX,
                color: (168, 164, 156, 130),
                glow: false,
            },
            Self::Zap => Spray {
                pieces: 10,
                life: ms(260),
                reach: TILE / 2,
                cone: 0x8000,
                size: PX + PX / 2,
                color: (150, 230, 255, 255),
                glow: true,
            },
            Self::Chips => Spray {
                pieces: 7,
                life: ms(700),
                reach: TILE * 5 / 4,
                cone: 0x2C00,
                size: 2 * PX,
                color: (176, 168, 184, 255),
                glow: false,
            },
            Self::Blood => Spray {
                pieces: 8,
                life: ms(320),
                reach: TILE * 3 / 4,
                cone: 0x1C00,
                size: 2 * PX,
                color: (150, 12, 16, 235),
                glow: false,
            },
        }
    }

    /// How long a burst lasts.
    pub fn life(self) -> Duration {
        self.spray().life
    }
}

/// How long the picture of sparks shows, at the start of their burst.
const SPARKS_TIME: Duration = Duration::from_millis(110);

/// The picture at the heart of a burst of `kind` at `at`, when it is `age`
/// old: sparks for a moment, dust spreading as it thins. `None` for a kind
/// that is only its pieces.
pub fn heart(
    kind: BurstKind,
    at: (i64, i64),
    age: Duration,
    sprites: &SpriteRegistry,
) -> Option<Dab> {
    let (effect, life, glow) = match kind {
        BurstKind::Sparks => (Effect::Sparks, SPARKS_TIME, true),
        BurstKind::Dust => (Effect::Dust, kind.life(), false),
        BurstKind::Zap | BurstKind::Blood | BurstKind::Chips => return None,
    };
    let t = age.as_secs_f32() / life.as_secs_f32();
    if t >= 1.0 {
        return None;
    }
    let size = match kind {
        BurstKind::Dust => (TILE as f32 * (0.6 + 0.6 * t)) as i64,
        _ => TILE,
    };
    Some(Dab {
        at,
        size: (size, size),
        angle: 0,
        picture: Some(sprites.effect(effect)),
        color: (255, 255, 255, (255.0 * (1.0 - t)) as u8),
        glow,
    })
}

/// A well-mixed number from `seed` and `n`.
pub fn mix(seed: u32, n: u32) -> u32 {
    let mut h = seed ^ n.wrapping_mul(0x9E37_79B9);
    h = (h ^ (h >> 16)).wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
    h ^ (h >> 16)
}

/// The pieces of a burst of `kind` at `at`, thrown towards `angle`, when it
/// is `age` old.
pub fn pieces(
    kind: BurstKind,
    at: (i64, i64),
    angle: u16,
    seed: u32,
    age: Duration,
) -> impl Iterator<Item = Dab> {
    let spray = kind.spray();
    let t = (age.as_secs_f32() / spray.life.as_secs_f32()).clamp(0.0, 1.0);
    // Fast at first, then slowing to a stop.
    let gone = 1.0 - (1.0 - t) * (1.0 - t);
    let count = if t < 1.0 { spray.pieces } else { 0 };
    (0..count).map(move |n| {
        let roll = mix(seed, n);
        let off = i64::from(roll & 0xFFFF) * 2 - 0xFFFF;
        let way = angle.wrapping_add((off * spray.cone / 0x10000) as u16);
        let far = 0.3 + 0.7 * ((roll >> 16) as f32 / 65535.0);
        let (dx, dy) = rotate((spray.reach as f32 * far * gone) as i64, 0, way);
        let (r, g, b, a) = spray.color;
        Dab {
            at: (at.0 + dx, at.1 + dy),
            size: (spray.size, spray.size),
            angle: way,
            picture: None,
            color: (r, g, b, (f32::from(a) * (1.0 - t)) as u8),
            glow: spray.glow,
        }
    })
}
