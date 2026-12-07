//! Item kinds: thin helpers over the built-in definitions
//! ([`crate::game::defs::Defs::builtin`]).
//!
//! The item table lives in `assets/defs/items.ron`. A running game reads the
//! definitions stored in its own save (the `Defs` resource), so simulation
//! code uses that; these helpers read the built-in copy, for tests and for
//! code with no world at hand.

use crate::game::defs::{Defs, ItemDef};

/// The built-in definition of item kind `id`, if any.
pub fn item_kind(id: u16) -> Option<&'static ItemDef> {
    Defs::builtin().item(id)
}

/// `count` items of kind `id`, with the built-in `max_stack` (1 for an
/// unknown kind).
pub fn item_of_kind(id: u16, count: u16) -> crate::game::world::Item {
    Defs::builtin().new_item(id, count)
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
