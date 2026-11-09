//! Tile map, grid geometry, and core spatial components.
//!
//! Pure simulation data: no rendering, no external input libraries, no delta
//! time (AGENTS.md Rule #1 and #2). Coordinates are row-major `u16` pairs.

use bevy_ecs::entity::Entity;

/// Kind of tile occupying a grid cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileKind {
    /// Blocks movement (`is_blocked` returns true).
    Wall,
    /// Walkable.
    Floor,
    /// Door: blocks movement when closed, walkable when open. State stored in
    /// `TileData` (open/closed).
    Door,
    /// Airlock: blocks movement when sealed, walkable when open. State stored
    /// in `TileData` (sealed/open).
    Airlock,
    /// Machine: generic machinery slot. Not inherently blocking; state stored
    /// in `TileData` (machine type ID, active/inactive).
    Machine,
    /// Storage: item container. Not inherently blocking; state stored in
    /// `TileData` (inventory reference).
    Storage,
    /// Cable: power grid connection. Not blocking; state stored in `TileData`
    /// (power grid ID).
    Cable,
}

/// Fixed-size, row-major tile grid. Width/height fixed at construction.
pub struct TileMap {
    width: u16,
    height: u16,
    tiles: Vec<TileKind>,
}

impl TileMap {
    /// Fixed dimensions for Phase 1 test rooms: 10x10.
    pub const TEST_ROOM_WIDTH: u16 = 10;
    pub const TEST_ROOM_HEIGHT: u16 = 10;

    /// Demo scene room dimensions: 180x180 for showcasing more entities and camera movement.
    pub const DEMO_ROOM_WIDTH: u16 = 180;
    pub const DEMO_ROOM_HEIGHT: u16 = 180;

    /// Build a map of the given size, every cell initialized to `fill`.
    ///
    /// Assumption: `width * height` fits in `usize` (guaranteed for `u16`
    /// dimensions on all supported targets).
    pub fn filled(width: u16, height: u16, fill: TileKind) -> Self {
        Self {
            width,
            height,
            tiles: vec![fill; usize::from(width) * usize::from(height)],
        }
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    /// Returns the width as `u32` for use at the render/viewport boundary,
    /// where dimensions are `u32`.
    pub fn width_u32(&self) -> u32 {
        u32::from(self.width)
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    /// Returns the height as `u32` for use at the render/viewport boundary,
    /// where dimensions are `u32`.
    pub fn height_u32(&self) -> u32 {
        u32::from(self.height)
    }

    /// True when `(x, y)` lies inside the grid.
    pub fn in_bounds(&self, x: u16, y: u16) -> bool {
        x < self.width && y < self.height
    }

    fn index(&self, x: u16, y: u16) -> usize {
        // Row-major layout: y * width + x.
        usize::from(y) * usize::from(self.width) + usize::from(x)
    }

    pub fn tile(&self, x: u16, y: u16) -> Option<TileKind> {
        if self.in_bounds(x, y) {
            Some(self.tiles[self.index(x, y)])
        } else {
            None
        }
    }

    /// Set the tile at (x, y) to `kind`. Returns `Err` if out of bounds.
    pub fn set_tile(&mut self, x: u16, y: u16, kind: TileKind) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_tile out of bounds");
        }
        let idx = self.index(x, y);
        self.tiles[idx] = kind;
        Ok(())
    }

    /// A tile blocks movement if it is out of bounds or a blocking tile kind.
    /// Blocking kinds: Wall, Door (when closed), Airlock (when sealed).
    pub fn is_blocked(&self, x: u16, y: u16, tile_data: Option<&TileData>) -> bool {
        if !self.in_bounds(x, y) {
            return true;
        }
        match self.tile(x, y) {
            Some(TileKind::Wall) => true,
            Some(TileKind::Door) => tile_data.map(|td| !td.door_open).unwrap_or(true),
            Some(TileKind::Airlock) => tile_data.map(|td| td.airlock_sealed).unwrap_or(true),
            _ => false,
        }
    }

    /// Convenience wrapper: a tile blocks movement if it is out of bounds or
    /// a blocking tile kind, assuming all doors are closed and all airlocks
    /// are sealed (conservative default).
    pub fn is_blocked_default(&self, x: u16, y: u16) -> bool {
        self.is_blocked(x, y, None)
    }
}

/// Convert a discriminant byte back to a `TileKind`.
///
/// Used for save/load and hashing to convert tile discriminants to `TileKind`.
pub fn discriminant_to_tile(byte: u8) -> Result<TileKind, &'static str> {
    match byte {
        0 => Ok(TileKind::Wall),
        1 => Ok(TileKind::Floor),
        2 => Ok(TileKind::Door),
        3 => Ok(TileKind::Airlock),
        4 => Ok(TileKind::Machine),
        5 => Ok(TileKind::Storage),
        6 => Ok(TileKind::Cable),
        _ => Err("invalid tile discriminant"),
    }
}

/// Convert a `TileKind` to its on-disk discriminant.
///
/// Used for save/load and hashing to convert `TileKind` to a discriminant.
pub fn tile_to_discriminant(kind: TileKind) -> u8 {
    match kind {
        TileKind::Wall => 0,
        TileKind::Floor => 1,
        TileKind::Door => 2,
        TileKind::Airlock => 3,
        TileKind::Machine => 4,
        TileKind::Storage => 5,
        TileKind::Cable => 6,
    }
}

/// Entity position on the tile grid, in whole tiles (no sub-tile coords).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, bevy_ecs::component::Component)]
pub struct Position(pub u16, pub u16);

/// Stable entity identifier used by the save/load system to track entities
/// across save/load cycles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, bevy_ecs::component::Component)]
pub struct PersistId(pub u64);

/// Dynamic per-tile properties. Stored as a component on the tile entity or
/// as a parallel map keyed by tile coordinate. Used for dynamic tile state
/// such as door open/closed, airlock sealed/open, machine type, etc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileData {
    /// Door state: true = open (walkable), false = closed (blocking).
    pub door_open: bool,
    /// Airlock state: true = sealed (blocking), false = open (walkable).
    pub airlock_sealed: bool,
    /// Machine type ID: identifies the type of machine (0 = none).
    pub machine_type: u16,
    /// Storage inventory reference: entity ID of the storage container.
    pub storage_inventory: Option<Entity>,
    /// Cable power grid ID: identifies which power grid this cable belongs to.
    pub power_grid_id: u16,
}

impl Default for TileData {
    fn default() -> Self {
        Self {
            door_open: false,
            airlock_sealed: true,
            machine_type: 0,
            storage_inventory: None,
            power_grid_id: 0,
        }
    }
}

/// Queued request to move an entity by a tile delta, resolved on the next
/// tick. Buffered in `GameEngine`'s input buffer; one intent consumed per tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, bevy_ecs::component::Component)]
pub struct MoveIntent {
    pub dx: i16,
    pub dy: i16,
}

impl MoveIntent {
    pub const fn new(dx: i16, dy: i16) -> Self {
        Self { dx, dy }
    }

    pub const fn up() -> Self {
        Self::new(0, -1)
    }

    pub const fn down() -> Self {
        Self::new(0, 1)
    }

    pub const fn left() -> Self {
        Self::new(-1, 0)
    }

    pub const fn right() -> Self {
        Self::new(1, 0)
    }
}

/// An item that can exist in the world or in an inventory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::component::Component)]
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
#[derive(Debug, Clone, PartialEq, Eq, bevy_ecs::component::Component)]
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
}

/// An inventory container component for world-placed containers like crates.
#[derive(Debug, Clone, PartialEq, Eq, bevy_ecs::component::Component)]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_bounds_respects_edges() {
        let map = TileMap::filled(4, 3, TileKind::Floor);
        assert!(map.in_bounds(0, 0));
        assert!(map.in_bounds(3, 2));
        assert!(!map.in_bounds(4, 2));
        assert!(!map.in_bounds(3, 3));
        assert!(!map.in_bounds(0, 5));
    }

    #[test]
    fn out_of_bounds_is_blocked() {
        let map = TileMap::filled(4, 3, TileKind::Floor);
        assert!(map.is_blocked(4, 0, None));
        assert!(map.is_blocked(0, 3, None));
        assert!(!map.is_blocked(1, 1, None));
    }

    #[test]
    fn wall_is_blocked_floor_is_not() {
        let mut map = TileMap::filled(4, 3, TileKind::Floor);
        let _ = map.set_tile(2, 1, TileKind::Wall);
        assert!(map.is_blocked(2, 1, None));
        assert!(!map.is_blocked(1, 1, None));
    }

    #[test]
    fn row_major_layout() {
        let mut map = TileMap::filled(3, 2, TileKind::Floor);
        let _ = map.set_tile(2, 1, TileKind::Wall);
        assert_eq!(map.tile(2, 1), Some(TileKind::Wall));
        assert_eq!(map.tile(1, 0), Some(TileKind::Floor));
    }

    #[test]
    fn inventory_new_has_capacity() {
        let inv = Inventory::new(5);
        assert_eq!(inv.capacity, 5);
        assert_eq!(inv.empty_slot_count(), 5);
        assert_eq!(inv.first_empty_slot(), Some(0));
    }

    #[test]
    fn inventory_add_item_fills_empty_slot() {
        let mut inv = Inventory::new(3);
        let item = Item::new(1, 1, 10);
        // New behavior: returns None when everything stored
        assert!(inv.add_item(item).is_none());
        assert_eq!(inv.empty_slot_count(), 2);
        assert_eq!(inv.first_empty_slot(), Some(1));
        // Item should be in slot 0
        assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 1);
    }

    #[test]
    fn inventory_add_item_stacks_with_existing() {
        let mut inv = Inventory::new(3);
        let item1 = Item::new(1, 5, 10);
        assert!(inv.add_item(item1).is_none());

        // Add more of the same item type - should stack
        let item2 = Item::new(1, 3, 10);
        assert!(inv.add_item(item2).is_none());

        // Should have one slot with stack of 8
        assert_eq!(inv.empty_slot_count(), 2);
        assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 8);
    }

    #[test]
    fn inventory_add_item_overflows_to_new_slot() {
        let mut inv = Inventory::new(2);
        // Fill first slot with max stack
        let item1 = Item::new(1, 10, 10);
        assert!(inv.add_item(item1).is_none());

        // Add more of same type - goes to new slot
        let item2 = Item::new(1, 5, 10);
        assert!(inv.add_item(item2).is_none());

        // Inventory should now be full
        assert_eq!(inv.empty_slot_count(), 0);
        assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 10);
        assert_eq!(inv.slots[1].as_ref().unwrap().stack_count, 5);
    }

    #[test]
    fn inventory_add_item_tops_up_and_overflows_to_empty_slot() {
        // Adding 4 to a stack of 8 with max stack 10:
        // tops it up to 10 and puts the 2 left over in the next empty slot.
        // Returns None.
        let mut inv = Inventory::new(3);
        inv.add_item(Item::new(1, 8, 10)); // stack of 8 in slot 0

        let item = Item::new(1, 4, 10);
        assert!(inv.add_item(item).is_none());

        // Slot 0 should now have 10, slot 1 should have 2
        assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 10);
        assert_eq!(inv.slots[1].as_ref().unwrap().stack_count, 2);
        assert_eq!(inv.empty_slot_count(), 1);
    }

    #[test]
    fn inventory_add_item_full_inventory_no_matching_stack_returns_leftover() {
        // Adding to a full inventory with no matching stack returns Some(item) unchanged.
        let mut inv = Inventory::new(2);
        inv.add_item(Item::new(1, 5, 10)); // slot 0
        inv.add_item(Item::new(2, 3, 10)); // slot 1 - full

        let item = Item::new(3, 7, 10);
        let leftover = inv.add_item(item);
        assert!(leftover.is_some());
        assert_eq!(leftover.unwrap().stack_count, 7);
        assert_eq!(leftover.unwrap().item_type_id, 3);
    }

    #[test]
    fn inventory_add_item_partial_stack_returns_leftover() {
        // Adding 5 to a full inventory whose matching stack has room for 3
        // returns Some with a count of 2.
        let mut inv = Inventory::new(2);
        inv.add_item(Item::new(1, 7, 10)); // slot 0: 7/10
        inv.add_item(Item::new(2, 5, 10)); // slot 1: 5/10 - full

        let item = Item::new(1, 5, 10);
        let leftover = inv.add_item(item);
        assert!(leftover.is_some());
        assert_eq!(leftover.unwrap().stack_count, 2); // 5 - 3 = 2 left over
        assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 10); // topped up to 10
    }

    #[test]
    fn inventory_remove_items_removes_all_matching() {
        let mut inv = Inventory::new(3);
        inv.add_item(Item::new(1, 5, 10));
        inv.add_item(Item::new(2, 3, 10));
        inv.add_item(Item::new(1, 2, 10));

        // Items of type 1 stack together (5 + 2 = 7)
        let removed = inv.remove_items(1);
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].stack_count, 7);

        // Item type 2 should remain
        assert_eq!(inv.slots.iter().filter(|s| s.is_some()).count(), 1);
        assert_eq!(inv.slots[1].as_ref().unwrap().item_type_id, 2);
    }

    #[test]
    fn item_container_new_has_inventory() {
        let container = ItemContainer::new(5);
        assert_eq!(container.inventory.capacity, 5);
        assert_eq!(container.inventory.empty_slot_count(), 5);
    }
}
