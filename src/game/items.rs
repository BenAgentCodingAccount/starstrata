//! Item kind definitions for the simulation.
//!
//! This module contains the static table of item kinds with their properties.
//! No rendering or sprite data lives here — only pure simulation data.

/// An item kind definition with its static properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemKind {
    /// Numeric identifier matching `Item.item_type_id`.
    pub id: u16,
    /// Human-readable name for UI display.
    pub name: &'static str,
    /// Maximum stack size for this kind.
    pub max_stack: u16,
}

/// Static table of all item kinds in the game.
///
/// Sorted by `id` for binary search.
pub const ITEM_KINDS: &[ItemKind] = &[
    ItemKind {
        id: 1,
        name: "Wrench",
        max_stack: 1,
    },
    ItemKind {
        id: 2,
        name: "Ration",
        max_stack: 10,
    },
    ItemKind {
        id: 3,
        name: "Battery",
        max_stack: 5,
    },
    ItemKind {
        id: 4,
        name: "Steel Sheet",
        max_stack: 20,
    },
    ItemKind {
        id: 5,
        name: "Cable Coil",
        max_stack: 20,
    },
    ItemKind {
        id: 6,
        name: "Machine Parts",
        max_stack: 5,
    },
];

/// Look up an item kind by its numeric ID.
pub fn item_kind(id: u16) -> Option<&'static ItemKind> {
    // Linear search is fine for small tables; binary search if it grows.
    ITEM_KINDS.iter().find(|k| k.id == id)
}

/// Create an `Item` of a given kind with the specified count.
///
/// The `max_stack` is taken from the item kind table. If the kind is unknown,
/// `max_stack` defaults to 1.
pub fn item_of_kind(id: u16, count: u16) -> crate::game::world::Item {
    let max_stack = item_kind(id).map(|k| k.max_stack).unwrap_or(1);
    crate::game::world::Item::new(id, count, max_stack)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_kind_known() {
        let k = item_kind(2).expect("ration exists");
        assert_eq!(k.name, "Ration");
        assert_eq!(k.max_stack, 10);
    }

    #[test]
    fn item_kind_unknown() {
        assert!(item_kind(99).is_none());
    }

    #[test]
    fn item_of_kind_uses_table() {
        let item = item_of_kind(2, 5);
        assert_eq!(item.item_type_id, 2);
        assert_eq!(item.stack_count, 5);
        assert_eq!(item.max_stack, 10);
    }

    #[test]
    fn item_of_kind_unknown_defaults_to_one() {
        let item = item_of_kind(99, 3);
        assert_eq!(item.item_type_id, 99);
        // For unknown items, max_stack defaults to 1, so stack_count is capped at 1
        assert_eq!(item.stack_count, 1);
        assert_eq!(item.max_stack, 1);
    }

    #[test]
    fn item_kind_steel_sheet() {
        let k = item_kind(4).expect("steel sheet exists");
        assert_eq!(k.name, "Steel Sheet");
        assert_eq!(k.max_stack, 20);
    }

    #[test]
    fn item_kind_cable_coil() {
        let k = item_kind(5).expect("cable coil exists");
        assert_eq!(k.name, "Cable Coil");
        assert_eq!(k.max_stack, 20);
    }

    #[test]
    fn item_kind_machine_parts() {
        let k = item_kind(6).expect("machine parts exists");
        assert_eq!(k.name, "Machine Parts");
        assert_eq!(k.max_stack, 5);
    }
}
