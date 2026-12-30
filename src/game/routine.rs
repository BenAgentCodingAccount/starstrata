//! Crew roles and shift routines.
//!
//! Part of the pure simulation layer: no rendering, no input libraries, no
//! delta time (AGENTS.md Rule #1 and #2).

use serde::{Deserialize, Serialize};

use crate::game::defs::Defs;
use crate::game::grid::{GridId, Grids};
use crate::game::level::Level;
use crate::game::pathfinding::{crew_can_stand, find_path_across};
use crate::game::rng::SimRng;
use crate::game::world::Position;

/// Role of a crew member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrewRole {
    /// Maintains machinery and systems in engineering.
    Engineer,
    /// Manages supplies and storage in quarters/storage.
    Quartermaster,
    /// Lends a hand anywhere: a bit of everything, nothing well.
    Assistant,
    /// Looks after the hurt ([`crate::game::jobs`], care).
    Medic,
}

impl CrewRole {
    /// Every role, in the order they were added.
    pub const ALL: [CrewRole; 4] = [
        Self::Engineer,
        Self::Quartermaster,
        Self::Assistant,
        Self::Medic,
    ];

    /// What people of it are called.
    pub fn name(self) -> &'static str {
        match self {
            Self::Engineer => "Engineer",
            Self::Quartermaster => "Quartermaster",
            Self::Assistant => "Assistant",
            Self::Medic => "Medic",
        }
    }
}

/// Axis-aligned, inclusive rectangle of tiles defining a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomRect {
    /// Minimum (x, y) corner, inclusive.
    pub min: (u16, u16),
    /// Maximum (x, y) corner, inclusive.
    pub max: (u16, u16),
}

impl RoomRect {
    /// Whether `(x, y)` is inside the room.
    pub fn contains(&self, x: u16, y: u16) -> bool {
        (self.min.0..=self.max.0).contains(&x) && (self.min.1..=self.max.1).contains(&y)
    }
}

/// One spot of a routine: a tile on a grid's level, and the room around it
/// (on the same level) that crew wander in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutineSpot {
    /// The grid (0 is the station).
    pub grid: u16,
    /// The level.
    pub z: i16,
    /// The tile.
    pub x: u16,
    /// The tile.
    pub y: u16,
    /// The room around it.
    pub room: RoomRect,
}

impl RoutineSpot {
    /// The spot as a position.
    pub fn position(&self) -> Position {
        Position::new(GridId(self.grid), self.x, self.y, self.z)
    }
}

/// The stations there are routines for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Station {
    /// Where a new game starts ([`crate::game::home`]).
    Home,
    /// The tests' ([`crate::game::demo_scene`]).
    Small,
}

/// One crew member's routine: home (bunk) and work spot. Defined in
/// `assets/defs/routines.ron` ([`crate::game::defs::Defs::routines`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutineDef {
    /// Which station it is for.
    pub station: Station,
    /// Crew role.
    pub role: CrewRole,
    /// Home (bunk).
    pub home: RoutineSpot,
    /// Work.
    pub work: RoutineSpot,
    /// Where they go and wait while they bleed (`docs/design/medical.md`,
    /// decision 20); without one they keep to their routine.
    #[serde(default)]
    pub medbay: Option<RoutineSpot>,
}

/// Maximum wander radius from the current phase's spot (in tiles).
pub const WANDER_RADIUS: u16 = 2;

/// Minimum idle ticks before picking a new wander target.
pub const WANDER_MIN_TICKS: u32 = 40;

/// Maximum idle ticks before picking a new wander target.
pub const WANDER_MAX_TICKS: u32 = 80;

/// Ticks to wait before replanning after a failed path search.
pub const REPLAN_DELAY_TICKS: u32 = 20;

/// Phase of a crew member's routine, by the hours they keep
/// ([`crate::game::clock::phase`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// At or heading to the home (bunk) spot.
    Home,
    /// At or heading to the work spot.
    Work,
}

/// The spot for the given phase of the routine.
pub fn routine_spot(def: &RoutineDef, phase: Phase) -> RoutineSpot {
    match phase {
        Phase::Home => def.home,
        Phase::Work => def.work,
    }
}

/// Where a crew member heads now: the medbay while `bleeding` (when the
/// routine has one), else the phase's spot. The second value says it is
/// the medbay, where they wait without wandering.
pub fn goal_spot(def: &RoutineDef, phase: Phase, bleeding: bool) -> (RoutineSpot, bool) {
    match def.medbay.filter(|_| bleeding) {
        Some(medbay) => (medbay, true),
        None => (routine_spot(def, phase), false),
    }
}

/// Verify that every home, work and medbay spot of every routine for
/// `station` in `defs` is enterable by crew, and that a path exists from each home to
/// its work spot and its medbay (across levels and docks).
pub fn validate_routines(grids: &Grids, defs: &Defs, station: Station) -> bool {
    let mut here = defs.routines.iter().filter(|r| r.station == station);
    here.all(|def| {
        let enterable = |spot: RoutineSpot| {
            grids
                .get(GridId(spot.grid))
                .and_then(|g| g.level(spot.z))
                .is_some_and(|l| crew_can_stand(defs, l, spot.x, spot.y))
        };
        let reach = |to: RoutineSpot| {
            find_path_across(grids, defs, def.home.position(), to.position()).is_some()
        };
        enterable(def.home)
            && enterable(def.work)
            && reach(def.work)
            && def.medbay.is_none_or(|m| enterable(m) && reach(m))
    })
}

/// Pick a wander target near the current spot using [`SimRng`].
///
/// Draws `dx` and `dy` in `-WANDER_RADIUS..=WANDER_RADIUS` (x first, then y).
/// The target must be inside the phase's room rect and pass `crew_can_stand`;
/// otherwise returns `None` (no retry loop, so RNG use is fixed).
pub fn pick_wander_target(
    rng: &mut SimRng,
    defs: &Defs,
    room: RoomRect,
    level: &Level,
    center: (u16, u16),
) -> Option<(u16, u16)> {
    let dx = rng.range(0, 2 * WANDER_RADIUS as u32) as i32 - WANDER_RADIUS as i32;
    let dy = rng.range(0, 2 * WANDER_RADIUS as u32) as i32 - WANDER_RADIUS as i32;

    let target_x = center.0 as i32 + dx;
    let target_y = center.1 as i32 + dy;
    if target_x < 0 || target_y < 0 || target_x > u16::MAX as i32 || target_y > u16::MAX as i32 {
        return None;
    }
    let target_x = target_x as u16;
    let target_y = target_y as u16;

    // Must be inside the phase's room and passable by crew.
    if !room.contains(target_x, target_y) || !crew_can_stand(defs, level, target_x, target_y) {
        return None;
    }

    Some((target_x, target_y))
}
