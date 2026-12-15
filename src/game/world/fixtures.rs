//! Wall fixtures: things hung on one side of a wall (a wall light), kept
//! by the tile map of the level they are on.
//!
//! A fixture is keyed by the **tile in front of the wall**, the walkable
//! tile it hangs over and is drawn on, and the **side of that tile the
//! wall is on** ([`FixtureAt`]). It doesn't fill the tile: people walk
//! under it and items lie there. A light shines away from its wall, onto
//! that tile. Which kinds hang on which walls, and what they draw and
//! give off, come from `assets/defs/fixtures.ron` (`crate::game::fixtures`
//! has the rules).
//!
//! Pure simulation data: no rendering.

use serde::{Deserialize, Serialize};

use crate::game::heading::Heading;

/// A kind of wall fixture. Its stats are in `fixtures.ron`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FixtureKind {
    /// A light on a wall, powered like a lamp.
    WallLight,
}

impl FixtureKind {
    /// Every fixture kind, in declaration order.
    pub const ALL: [FixtureKind; 1] = [FixtureKind::WallLight];
}

/// One fixture: its kind and whether it is switched on. Power decides
/// whether a switched-on one works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fixture {
    /// What it is.
    pub kind: FixtureKind,
    /// Switched on (a click toggles it).
    pub on: bool,
}

impl Fixture {
    /// A new fixture of `kind`, switched on.
    pub const fn new(kind: FixtureKind) -> Self {
        Self { kind, on: true }
    }
}

/// Where a fixture hangs: `(x, y)`, the tile in front of the wall, and
/// `wall`, the side of that tile the wall is on. The wall itself is the
/// tile one step toward `wall`; the fixture faces (and a light shines)
/// toward `wall.opposite()`.
pub type FixtureAt = (u16, u16, Heading);

/// The wall tile a fixture at `at` hangs on, when it is on the map's
/// coordinates (not past its top or left edge).
pub fn wall_of(at: FixtureAt) -> Option<(u16, u16)> {
    let (x, y, wall) = at;
    let wx = i32::from(x) + i32::from(wall.dx());
    let wy = i32::from(y) + i32::from(wall.dy());
    Some((u16::try_from(wx).ok()?, u16::try_from(wy).ok()?))
}
