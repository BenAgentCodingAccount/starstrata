//! Crew roles and shift routines.
//!
//! Part of the pure simulation layer: no rendering, no input libraries, no
//! delta time (AGENTS.md Rule #1 and #2).

use serde::{Deserialize, Serialize};

use crate::game::pathfinding::{crew_can_enter, find_path};
use crate::game::rng::SimRng;
use crate::game::world::TileMap;

/// Role of a crew member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrewRole {
    /// Maintains machinery and systems in engineering.
    Engineer,
    /// Manages supplies and storage in quarters/storage.
    Quartermaster,
}

/// Axis-aligned, inclusive rectangle of tiles defining a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomRect {
    /// Minimum (x, y) corner, inclusive.
    pub min: (u16, u16),
    /// Maximum (x, y) corner, inclusive.
    pub max: (u16, u16),
}

/// One crew member's routine definition: home (bunk) and work spot, plus the
/// rooms those spots belong to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoutineDef {
    /// Crew role.
    pub role: CrewRole,
    /// Home (bunk) tile.
    pub home: (u16, u16),
    /// Home room bounds (inclusive).
    pub home_room: RoomRect,
    /// Work tile.
    pub work: (u16, u16),
    /// Work room bounds (inclusive).
    pub work_room: RoomRect,
}

/// Number of ticks per shift (home or work phase).
pub const SHIFT_TICKS: u32 = 300;

/// Maximum wander radius from the current phase's spot (in tiles).
pub const WANDER_RADIUS: u16 = 2;

/// Minimum idle ticks before picking a new wander target.
pub const WANDER_MIN_TICKS: u32 = 40;

/// Maximum idle ticks before picking a new wander target.
pub const WANDER_MAX_TICKS: u32 = 80;

/// Ticks to wait before replanning after a failed path search.
pub const REPLAN_DELAY_TICKS: u32 = 20;

/// Routine definitions for the 4 demo crew members.
///
/// Index corresponds to crew spawn order (PersistId order among demo crew).
pub const DEMO_ROUTINES: [RoutineDef; 4] = [
    RoutineDef {
        role: CrewRole::Engineer,
        home: (67, 74),
        home_room: RoomRect {
            min: (65, 73),
            max: (89, 86),
        },
        work: (95, 79),
        work_room: RoomRect {
            min: (91, 73),
            max: (115, 86),
        },
    },
    RoutineDef {
        role: CrewRole::Engineer,
        home: (71, 74),
        home_room: RoomRect {
            min: (65, 73),
            max: (89, 86),
        },
        work: (111, 79),
        work_room: RoomRect {
            min: (91, 73),
            max: (115, 86),
        },
    },
    RoutineDef {
        role: CrewRole::Quartermaster,
        home: (75, 74),
        home_room: RoomRect {
            min: (65, 73),
            max: (89, 86),
        },
        work: (72, 102),
        work_room: RoomRect {
            min: (65, 94),
            max: (89, 107),
        },
    },
    RoutineDef {
        role: CrewRole::Quartermaster,
        home: (79, 74),
        home_room: RoomRect {
            min: (65, 73),
            max: (89, 86),
        },
        work: (82, 102),
        work_room: RoomRect {
            min: (65, 94),
            max: (89, 107),
        },
    },
];

/// Phase of a crew member's shift routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// At or heading to the home (bunk) spot.
    Home,
    /// At or heading to the work spot.
    Work,
}

/// Returns the spot (x, y) for the given phase of the routine.
pub fn routine_spot(def: &RoutineDef, phase: Phase) -> (u16, u16) {
    match phase {
        Phase::Home => def.home,
        Phase::Work => def.work,
    }
}

/// Returns the room rect for the given phase of the routine.
pub fn routine_room(def: &RoutineDef, phase: Phase) -> RoomRect {
    match phase {
        Phase::Home => def.home_room,
        Phase::Work => def.work_room,
    }
}

/// Verify that every home and work spot in `DEMO_ROUTINES` is enterable by
/// crew, and that a path exists from each home to its work spot.
pub fn validate_demo_routines(map: &TileMap) -> bool {
    for def in DEMO_ROUTINES.iter() {
        for phase in [Phase::Home, Phase::Work] {
            let spot = routine_spot(def, phase);
            if !crew_can_enter(map, spot.0, spot.1) {
                return false;
            }
        }
        if find_path(map, def.home, def.work).is_none() {
            return false;
        }
    }
    true
}

/// Pick a wander target near the current spot using [`SimRng`].
///
/// Draws `dx` and `dy` in `-WANDER_RADIUS..=WANDER_RADIUS` (x first, then y).
/// The target must be inside the phase's room rect and pass `crew_can_enter`;
/// otherwise returns `None` (no retry loop, so RNG use is fixed).
pub fn pick_wander_target(
    rng: &mut SimRng,
    room: RoomRect,
    map: &TileMap,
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

    // Must be inside the phase's room rect.
    if target_x < room.min.0
        || target_x > room.max.0
        || target_y < room.min.1
        || target_y > room.max.1
    {
        return None;
    }

    // Must be passable by crew.
    if !crew_can_enter(map, target_x, target_y) {
        return None;
    }

    Some((target_x, target_y))
}
