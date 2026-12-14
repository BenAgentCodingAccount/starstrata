//! The ECS components of entities: where they are (`Position`), who they
//! are (`PersistId`), what they carry (`Item`, `Inventory`) and what they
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

/// An item that can exist in the world or in an inventory.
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
}

impl Item {
    pub fn new(item_type_id: u16, stack_count: u16, max_stack: u16) -> Self {
        Self {
            item_type_id,
            stack_count: stack_count.min(max_stack),
            max_stack,
        }
    }

    pub fn can_stack_with(&self, other: &Item) -> bool {
        self.item_type_id == other.item_type_id
            && self.stack_count < self.max_stack
            && other.stack_count > 0
    }

    pub fn space_remaining(&self) -> u16 {
        self.max_stack.saturating_sub(self.stack_count)
    }
}

/// An inventory component that an entity can carry, with a fixed number of slots.
#[derive(Debug, Clone, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize)]
pub struct Inventory {
    /// Number of inventory slots.
    pub capacity: usize,
    /// Items currently in the inventory, one per occupied slot.
    pub slots: Vec<Option<Item>>,
}

impl Inventory {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            slots: vec![None; capacity],
        }
    }

    /// Returns the number of empty slots.
    pub fn empty_slot_count(&self) -> usize {
        self.slots.iter().filter(|s| s.is_none()).count()
    }

    /// Returns the first empty slot index, if any.
    pub fn first_empty_slot(&self) -> Option<usize> {
        self.slots.iter().position(|s| s.is_none())
    }

    /// Returns the first slot containing the given item type, if any.
    pub fn find_item(&self, item_type_id: u16) -> Option<usize> {
        self.slots.iter().position(|s| {
            s.as_ref()
                .is_some_and(|item| item.item_type_id == item_type_id)
        })
    }

    /// Adds an item to the inventory, stacking with existing items of the same
    /// type first, then placing any remainder in an empty slot.
    ///
    /// Returns `None` if the entire item was stored, or `Some(leftover)`
    /// containing the items that couldn't fit.
    pub fn add_item(&mut self, item: Item) -> Option<Item> {
        let mut remaining = item.stack_count;
        let item_type = item.item_type_id;
        let max_stack = item.max_stack;

        // 1. Top up existing stacks of the same item_type_id, in slot order
        for slot in self.slots.iter_mut() {
            if remaining == 0 {
                break;
            }
            if let Some(existing) = slot {
                if existing.item_type_id == item_type && existing.stack_count < existing.max_stack {
                    let space = existing.space_remaining();
                    let add_amount = space.min(remaining);
                    existing.stack_count += add_amount;
                    remaining -= add_amount;
                }
            }
        }

        // 2. Put any remainder into the first empty slot
        if remaining > 0 {
            if let Some(slot_idx) = self.first_empty_slot() {
                let add_amount = remaining.min(max_stack);
                self.slots[slot_idx] = Some(Item::new(item_type, add_amount, max_stack));
                remaining -= add_amount;
            }
        }

        // 3. Return whatever is still left
        if remaining > 0 {
            Some(Item::new(item_type, remaining, max_stack))
        } else {
            None
        }
    }

    /// Removes all items of the given type from the inventory, returning them.
    pub fn remove_items(&mut self, item_type_id: u16) -> Vec<Item> {
        let mut removed = Vec::new();
        for slot in self.slots.iter_mut() {
            if let Some(item) = slot.take() {
                if item.item_type_id == item_type_id {
                    removed.push(item);
                } else {
                    *slot = Some(item);
                }
            }
        }
        removed
    }

    /// Returns the total free room for `item_type_id` (`max_stack` cap):
    /// free space in existing stacks of that type, plus `max_stack` for each
    /// empty slot. Saturates at `u16::MAX`.
    pub fn space_for(&self, item_type_id: u16, max_stack: u16) -> u16 {
        let mut space: u32 = 0;
        for slot in &self.slots {
            match slot {
                Some(item) if item.item_type_id == item_type_id => {
                    space += item.space_remaining() as u32;
                }
                None => {
                    space += max_stack as u32;
                }
                _ => {}
            }
            if space >= u16::MAX as u32 {
                return u16::MAX;
            }
        }
        space as u16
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

/// An inventory container component for world-placed containers like crates.
#[derive(Debug, Clone, PartialEq, Eq, bevy_ecs::component::Component, Serialize, Deserialize)]
pub struct ItemContainer {
    /// The inventory component for this container.
    pub inventory: Inventory,
}

impl ItemContainer {
    pub fn new(capacity: usize) -> Self {
        Self {
            inventory: Inventory::new(capacity),
        }
    }
}
