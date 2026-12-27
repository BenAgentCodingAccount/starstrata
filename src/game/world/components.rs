//! The ECS components of entities: where they are (`Position`), who they
//! are (`PersistId`), what they are (`Item`) and what they
//! are doing (`Path`, `Routine`, `Piloting`, ...).

use serde::{Deserialize, Serialize};

use crate::game::heading::Heading;

/// Where an entity stands: a whole tile on one grid.
///
/// `x` and `y` are local to `grid`: a crew member aboard a moving ship keeps
/// the same position while the ship's transform changes. Two positions are
/// on the same tile only when the grid matches too.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Default,
    PartialOrd,
    Ord,
    bevy_ecs::component::Component,
    Serialize,
    Deserialize,
)]
pub struct Position {
    /// The grid (station or ship) the entity is on.
    pub grid: crate::game::grid::GridId,
    /// Tile column on that grid.
    pub x: u16,
    /// Tile row on that grid.
    pub y: u16,
    /// The grid's level (see [`crate::game::level`]): 0 is its base level,
    /// and levels below it are negative.
    pub z: i16,
}

impl Position {
    /// Tile `(x, y)` of level `z` of `grid`.
    pub const fn new(grid: crate::game::grid::GridId, x: u16, y: u16, z: i16) -> Self {
        Position { grid, x, y, z }
    }

    /// Tile `(x, y)` of the primary grid's level 0.
    pub const fn primary(x: u16, y: u16) -> Self {
        Position::new(crate::game::grid::GridId::PRIMARY, x, y, 0)
    }

    /// Tile `(x, y)` on the same grid and level as this position.
    pub const fn with_xy(&self, x: u16, y: u16) -> Self {
        Position::new(self.grid, x, y, self.z)
    }

    /// The tile coordinates, without the grid.
    pub const fn xy(&self) -> (u16, u16) {
        (self.x, self.y)
    }

    /// The tile one step along `facing` on the same grid, or `None` when
    /// that would leave the `u16` coordinate range.
    pub fn faced(&self, facing: Heading) -> Option<(u16, u16)> {
        let x = u16::try_from(i32::from(self.x) + i32::from(facing.dx())).ok()?;
        let y = u16::try_from(i32::from(self.y) + i32::from(facing.dy())).ok()?;
        Some((x, y))
    }
}

/// Stable entity identifier used by the save/load system to track entities
/// across save/load cycles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, bevy_ecs::component::Component)]
pub struct PersistId(pub u64);

/// The player is working on the construction site at this position (its
/// grid and level included: work goes on only while the player faces it
/// from that level).
///
/// Present on the player entity while `Interact` is being used on a faced
/// site. Progress lives on the `ConstructionSite` component; this component
/// only records *where* the player is working so a `Move` can interrupt it.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct WorkingOn(pub Position);

/// Crew movement: remaining path steps; the next step is at index 0.
/// An empty `Path` means the crew member is idle.
#[derive(Debug, Clone, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize)]
pub struct Path(pub Vec<Position>);

/// Crew movement speed: number of ticks between steps. Crew default is 3.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct MoveSpeed {
    pub ticks_per_step: u16,
}

impl MoveSpeed {
    /// Everyone's pace walking on their own (crew, and anyone given
    /// orders), and what someone without a `MoveSpeed` walks at.
    pub const CREW: MoveSpeed = MoveSpeed { ticks_per_step: 3 };
}

/// Ticks remaining until the crew member's next step is allowed.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct StepCooldown(pub u16);

/// The doors this crew member opened and must close once past, in the
/// order it opened them, each with its grid and level: the crew member may
/// be on another level by then (down the stairs whose landing is the door).
/// Empty means it has no open door to close.
#[derive(Debug, Clone, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize)]
pub struct OpenedDoor(pub Vec<Position>);

/// Crew role: determines home/work spots and shift behavior.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct CrewRole(pub crate::game::routine::CrewRole);

/// Crew shift routine state.
#[derive(Debug, Clone, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize)]
pub struct Routine {
    /// Index into the routine table.
    pub def_index: u8,
    /// Current phase: Home or Work.
    pub phase: crate::game::routine::Phase,
    /// Ticks left in the current phase before flipping.
    pub phase_ticks_left: u32,
    /// Ticks left idling at the current spot before wandering.
    pub idle_ticks_left: u32,
    /// Ticks left before replanning after a failed path search.
    pub replan_ticks_left: u32,
}

/// The player is at a helm, flying its grid.
///
/// Added by `Interact` on a faced helm on the player's own grid; removed
/// by `LeaveHelm`, by any `Move`, by boarding another grid, and by
/// `flight_system` when the helm tile is no longer a helm. The controls
/// hold from one `PlayerCommand::Helm` to the next.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct Piloting {
    /// The grid being flown: the player's own.
    pub grid: crate::game::grid::GridId,
    /// The level of that grid the helm is on.
    pub z: i16,
    /// The helm tile, in that grid's coordinates.
    pub helm: (u16, u16),
    /// -1, 0 or 1: reverse, coast or forward thrust.
    pub forward: i8,
    /// -1, 0 or 1: slide left, hold or slide right.
    pub strafe: i8,
    /// -1, 0 or 1: turn anticlockwise, hold or turn clockwise.
    pub turn: i8,
}

impl Piloting {
    /// At the helm `helm` on level `z` of `grid`, every control at rest.
    pub fn new(grid: crate::game::grid::GridId, z: i16, helm: (u16, u16)) -> Self {
        Piloting {
            grid,
            z,
            helm,
            forward: 0,
            strafe: 0,
            turn: 0,
        }
    }
}

/// An item stack: on the ground (with a `Position`) or carried (without
/// one, named by an `Equipment` slot or a `Contents` list; see
/// [`crate::game::equipment`]).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct Item {
    /// Item type identifier for data-driven lookups.
    pub item_type_id: u16,
    /// Stack count for stackable items.
    pub stack_count: u16,
    /// Maximum stack size for this item type.
    pub max_stack: u16,
    /// How it differs from the plain item of its kind, if it does
    /// ([`crate::game::crafting`]).
    pub variant: Option<crate::game::crafting::VariantId>,
}

impl Item {
    pub fn new(item_type_id: u16, stack_count: u16, max_stack: u16) -> Self {
        Self {
            item_type_id,
            stack_count: stack_count.min(max_stack),
            max_stack,
            variant: None,
        }
    }

    /// Whether it and `other` are the same thing: only that goes on one
    /// stack.
    pub fn is_same(&self, other: &Item) -> bool {
        (self.item_type_id, self.variant) == (other.item_type_id, other.variant)
    }

    pub fn can_stack_with(&self, other: &Item) -> bool {
        self.is_same(other) && self.stack_count < self.max_stack && other.stack_count > 0
    }

    pub fn space_remaining(&self) -> u16 {
        self.max_stack.saturating_sub(self.stack_count)
    }
}

/// A decoration entity (e.g., reactor) that has a visual representation
/// but no gameplay mechanics beyond rendering.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize,
)]
pub struct Decoration {
    /// Decoration kind identifier (1 = reactor).
    pub kind: u16,
}
