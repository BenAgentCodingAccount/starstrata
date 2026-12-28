//! What each gun's shots look like, worked out from what they do.

use crate::game::guns::Weapon;
use crate::game::medical::DamageKind;
use crate::game::Defs;
use crate::render::snapshot::Color;

/// 1/32 of a tile: a pixel of the art.
pub const PX: i64 = crate::game::TRANSFORM_UNITS_PER_TILE / 32;

/// Light given off: its level (0 to 15) and colour.
pub type Shine = (u8, [u8; 3]);

/// How a kind of shot is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShotLook {
    /// The colour of the bolt.
    pub bolt: Color,
    /// Whether the bolt shines.
    pub glow: bool,
    /// What it and its tracer are edged with, to show on a bright floor.
    pub edge: Option<Color>,
    /// The bolt's length and width.
    pub size: (i64, i64),
    /// The longest its tracer trails behind it.
    pub tracer: i64,
    /// The light of the flash at the muzzle.
    pub flash: Option<Shine>,
    /// The light the bolt itself gives off.
    pub light: Option<Shine>,
    /// What a hit throws off.
    pub hit: Hit,
}

/// What a shot throws off where it hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// Sparks, dust and a hole in a wall; blood from a person.
    Bullet,
    /// Arcs of electricity, and a scorch on a wall.
    Zap,
    /// Nothing.
    Soft,
}

const BULLET: ShotLook = ShotLook {
    bolt: (255, 236, 170, 255),
    glow: true,
    edge: Some((130, 62, 10, 170)),
    size: (6 * PX, PX + PX / 2),
    tracer: 40 * PX,
    flash: Some((10, [255, 214, 140])),
    light: None,
    hit: Hit::Bullet,
};

const ELECTRIC: ShotLook = ShotLook {
    bolt: (130, 225, 255, 255),
    glow: true,
    edge: Some((16, 70, 130, 170)),
    size: (9 * PX, 3 * PX),
    tracer: 14 * PX,
    flash: Some((7, [130, 210, 255])),
    light: Some((6, [130, 210, 255])),
    hit: Hit::Zap,
};

/// A laser: a long red beam that burns what it hits.
const LASER: ShotLook = ShotLook {
    bolt: (255, 120, 100, 255),
    glow: true,
    edge: Some((150, 16, 16, 180)),
    size: (22 * PX, 2 * PX),
    tracer: 48 * PX,
    flash: Some((8, [255, 120, 100])),
    light: Some((6, [255, 110, 90])),
    hit: Hit::Zap,
};

/// A cutter's jet of plasma: short, thick and blue-green.
const PLASMA: ShotLook = ShotLook {
    bolt: (150, 255, 225, 255),
    glow: true,
    edge: Some((16, 130, 120, 180)),
    size: (12 * PX, 4 * PX),
    tracer: 20 * PX,
    flash: Some((8, [120, 255, 215])),
    light: Some((7, [120, 255, 215])),
    hit: Hit::Zap,
};

/// A stone from space, glowing hot, with a long trail.
const STONE: ShotLook = ShotLook {
    bolt: (255, 214, 160, 255),
    glow: true,
    edge: Some((190, 84, 20, 190)),
    size: (7 * PX, 5 * PX),
    tracer: 160 * PX,
    flash: None,
    light: Some((8, [255, 190, 120])),
    hit: Hit::Bullet,
};

const DART: ShotLook = ShotLook {
    bolt: (74, 112, 196, 255),
    glow: false,
    edge: None,
    size: (7 * PX, 2 * PX),
    tracer: 0,
    flash: None,
    light: None,
    hit: Hit::Soft,
};

impl ShotLook {
    /// The look of the shots of `weapon`: electric when they tire people
    /// out, plasma when they burn and are made to cut through things, else
    /// a laser when they burn, a plain dart when they do no damage, else a
    /// bullet.
    pub fn of(defs: &Defs, weapon: Weapon) -> Option<Self> {
        if weapon == Weapon::Meteoroid {
            return Some(STONE);
        }
        let shot = weapon.shot(defs)?;
        Some(match shot.kind {
            DamageKind::Stamina => ELECTRIC,
            _ if shot.damage == 0 => DART,
            DamageKind::Burn if shot.demolition_pct > 100 => PLASMA,
            DamageKind::Burn => LASER,
            _ => BULLET,
        })
    }
}
