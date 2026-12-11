//! Unit tests for tiles, positions, inventories and moves.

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
    assert!(map.is_blocked(4, 0));
    assert!(map.is_blocked(0, 3));
    assert!(!map.is_blocked(1, 1));
}

#[test]
fn wall_is_blocked_floor_is_not() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    let _ = map.set_tile(2, 1, TileKind::Wall);
    assert!(map.is_blocked(2, 1));
    assert!(!map.is_blocked(1, 1));
}

#[test]
fn row_major_layout() {
    let mut map = TileMap::filled(3, 2, TileKind::Floor);
    let _ = map.set_tile(2, 1, TileKind::Wall);
    assert_eq!(map.tile(2, 1), Some(TileKind::Wall));
    assert_eq!(map.tile(1, 0), Some(TileKind::Floor));
}

#[test]
fn door_blocks_when_closed() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Door).unwrap();
    assert!(map.is_blocked(2, 1));
}

#[test]
fn door_allows_when_open() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Door).unwrap();
    map.set_state(2, 1, TileState::Door { open: true }).unwrap();
    assert!(!map.is_blocked(2, 1));
}

#[test]
fn airlock_blocks_when_sealed() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Airlock).unwrap();
    assert!(map.is_blocked(2, 1));
}

#[test]
fn airlock_allows_when_unsealed() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Airlock).unwrap();
    map.set_state(2, 1, TileState::Airlock { sealed: false })
        .unwrap();
    assert!(!map.is_blocked(2, 1));
}

#[test]
fn set_tile_to_the_same_kind_keeps_its_state() {
    // A switched-off machine, an open door and an unsealed airlock: none is
    // reset by setting the tile to its own kind again.
    for (kind, changed) in [
        (TileKind::Machine, TileState::Machine { on: false }),
        (TileKind::Door, TileState::Door { open: true }),
        (TileKind::Airlock, TileState::Airlock { sealed: false }),
    ] {
        let mut map = TileMap::filled(4, 3, TileKind::Floor);
        map.set_tile(2, 1, kind).unwrap();
        map.set_state(2, 1, changed).unwrap();
        map.set_tile(2, 1, kind).unwrap();
        assert_eq!(map.state(2, 1), Some(changed), "{kind:?}");
    }
}

#[test]
fn set_tile_to_another_kind_starts_its_state_afresh() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Door).unwrap();
    map.set_state(2, 1, TileState::Door { open: true }).unwrap();
    map.set_tile(2, 1, TileKind::Airlock).unwrap();
    assert_eq!(map.state(2, 1), Some(TileState::Airlock { sealed: true }));
    // A new machine has no state: it counts as on.
    map.set_tile(2, 1, TileKind::Machine).unwrap();
    assert_eq!(map.state(2, 1), None);
}

#[test]
fn set_tile_door_initializes_state() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Door).unwrap();
    assert_eq!(map.state(2, 1), Some(TileState::Door { open: false }));
}

#[test]
fn set_tile_airlock_initializes_state() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Airlock).unwrap();
    assert_eq!(map.state(2, 1), Some(TileState::Airlock { sealed: true }));
}

#[test]
fn tile_headings_are_sparse_and_default_to_south() {
    let mut map = TileMap::filled(4, 3, TileKind::Machine);
    assert_eq!(map.heading(1, 1), Heading::S);
    map.set_heading(1, 1, Heading::W).unwrap();
    assert_eq!(map.heading(1, 1), Heading::W);
    assert_eq!(map.headings().len(), 1);
    map.set_heading(1, 1, Heading::S).unwrap();
    assert!(map.headings().is_empty(), "south is stored as nothing");
    assert!(map.set_heading(9, 9, Heading::N).is_err());
}

#[test]
fn changing_a_tile_resets_its_heading() {
    let mut map = TileMap::filled(4, 3, TileKind::Machine);
    map.set_heading(2, 1, Heading::E).unwrap();
    map.set_tile(2, 1, TileKind::Machine).unwrap();
    assert_eq!(map.heading(2, 1), Heading::E, "same kind keeps it");
    map.set_tile(2, 1, TileKind::Floor).unwrap();
    assert_eq!(map.heading(2, 1), Heading::S);
    assert!(map.headings().is_empty());
}

#[test]
fn set_tile_other_clears_state() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    map.set_tile(2, 1, TileKind::Door).unwrap();
    map.set_state(2, 1, TileState::Door { open: true }).unwrap();
    map.set_tile(2, 1, TileKind::Floor).unwrap();
    assert_eq!(map.state(2, 1), None);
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
    assert!(inv.add_item(item).is_none());
    assert_eq!(inv.empty_slot_count(), 2);
    assert_eq!(inv.first_empty_slot(), Some(1));
    assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 1);
}

#[test]
fn inventory_add_item_stacks_with_existing() {
    let mut inv = Inventory::new(3);
    let item1 = Item::new(1, 5, 10);
    assert!(inv.add_item(item1).is_none());

    let item2 = Item::new(1, 3, 10);
    assert!(inv.add_item(item2).is_none());

    assert_eq!(inv.empty_slot_count(), 2);
    assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 8);
}

#[test]
fn inventory_add_item_overflows_to_new_slot() {
    let mut inv = Inventory::new(2);
    let item1 = Item::new(1, 10, 10);
    assert!(inv.add_item(item1).is_none());

    let item2 = Item::new(1, 5, 10);
    assert!(inv.add_item(item2).is_none());

    assert_eq!(inv.empty_slot_count(), 0);
    assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 10);
    assert_eq!(inv.slots[1].as_ref().unwrap().stack_count, 5);
}

#[test]
fn inventory_add_item_tops_up_and_overflows_to_empty_slot() {
    let mut inv = Inventory::new(3);
    inv.add_item(Item::new(1, 8, 10));

    let item = Item::new(1, 4, 10);
    assert!(inv.add_item(item).is_none());

    assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 10);
    assert_eq!(inv.slots[1].as_ref().unwrap().stack_count, 2);
    assert_eq!(inv.empty_slot_count(), 1);
}

#[test]
fn inventory_add_item_full_inventory_no_matching_stack_returns_leftover() {
    let mut inv = Inventory::new(2);
    inv.add_item(Item::new(1, 5, 10));
    inv.add_item(Item::new(2, 3, 10));

    let item = Item::new(3, 7, 10);
    let leftover = inv.add_item(item);
    assert!(leftover.is_some());
    assert_eq!(leftover.unwrap().stack_count, 7);
    assert_eq!(leftover.unwrap().item_type_id, 3);
}

#[test]
fn inventory_add_item_partial_stack_returns_leftover() {
    let mut inv = Inventory::new(2);
    inv.add_item(Item::new(1, 7, 10));
    inv.add_item(Item::new(2, 5, 10));

    let item = Item::new(1, 5, 10);
    let leftover = inv.add_item(item);
    assert!(leftover.is_some());
    assert_eq!(leftover.unwrap().stack_count, 2);
    assert_eq!(inv.slots[0].as_ref().unwrap().stack_count, 10);
}

#[test]
fn inventory_remove_items_removes_all_matching() {
    let mut inv = Inventory::new(3);
    inv.add_item(Item::new(1, 5, 10));
    inv.add_item(Item::new(2, 3, 10));
    inv.add_item(Item::new(1, 2, 10));

    let removed = inv.remove_items(1);
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].stack_count, 7);

    assert_eq!(inv.slots.iter().filter(|s| s.is_some()).count(), 1);
    assert_eq!(inv.slots[1].as_ref().unwrap().item_type_id, 2);
}

#[test]
fn item_container_new_has_inventory() {
    let container = ItemContainer::new(5);
    assert_eq!(container.inventory.capacity, 5);
    assert_eq!(container.inventory.empty_slot_count(), 5);
}

#[test]
fn facing_default_is_down() {
    let f = Heading::default();
    assert_eq!(f, Heading::S);
}

#[test]
fn facing_from_move_intent() {
    let intent = MoveIntent::right();
    let f = intent.heading();
    assert_eq!(f, Heading::E);
}

#[test]
fn inventory_space_for_empty_inventory() {
    let inv = Inventory::new(4);
    // 4 empty slots × max_stack 10 = 40
    assert_eq!(inv.space_for(2, 10), 40);
}

#[test]
fn inventory_space_for_partial_stack_and_full_slots() {
    let mut inv = Inventory::new(4);
    // Ration x7 in slot 0: 10 - 7 = 3 space left in that stack.
    inv.slots[0] = Some(Item::new(2, 7, 10));
    // Slots 1-3 full of wrenches (max_stack 1, different type): no ration space.
    inv.slots[1] = Some(Item::new(1, 1, 1));
    inv.slots[2] = Some(Item::new(1, 1, 1));
    inv.slots[3] = Some(Item::new(1, 1, 1));
    assert_eq!(inv.space_for(2, 10), 3);
}

#[test]
fn inventory_space_for_saturates_at_u16_max() {
    let inv = Inventory::new(100);
    // 100 empty slots × max_stack u16::MAX saturates.
    assert_eq!(inv.space_for(1, u16::MAX), u16::MAX);
}

#[test]
fn tile_kind_discriminants_round_trip() {
    let kinds = [
        TileKind::Wall,
        TileKind::Floor,
        TileKind::Door,
        TileKind::Airlock,
        TileKind::Machine,
        TileKind::Storage,
        TileKind::Cable,
        TileKind::Ground,
        TileKind::Space,
        TileKind::Subfloor,
        TileKind::Lamp,
        TileKind::Helm,
        TileKind::Open,
        TileKind::Stairs,
        TileKind::Ladder,
        TileKind::CableRiser,
    ];
    let expected: Vec<u8> = vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    for (i, kind) in kinds.iter().enumerate() {
        assert_eq!(tile_to_discriminant(*kind), expected[i]);
        assert_eq!(discriminant_to_tile(expected[i]).unwrap(), *kind);
    }
    assert!(discriminant_to_tile(16).is_err());
    assert!(discriminant_to_tile(255).is_err());
}

#[test]
fn tile_map_filled_defaults_to_ground_underlay_no_subfloor() {
    let map = TileMap::filled(4, 3, TileKind::Floor);
    assert_eq!(map.underlay(), Underlay::Ground);
    for y in 0..map.height() {
        for x in 0..map.width() {
            assert!(!map.has_subfloor(x, y));
        }
    }
    assert_eq!(map.generation(), 0);
}

#[test]
fn tile_map_new_defaults_to_ground_underlay_no_subfloor() {
    let map = TileMap::new(4, 3);
    assert_eq!(map.underlay(), Underlay::Ground);
    assert_eq!(map.tile(0, 0), Some(TileKind::Floor));
    for y in 0..map.height() {
        for x in 0..map.width() {
            assert!(!map.has_subfloor(x, y));
        }
    }
}

#[test]
fn set_subfloor_in_bounds_works_and_bumps_generation() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    let gen = map.generation();
    assert!(map.set_subfloor(2, 1, true).is_ok());
    assert!(map.has_subfloor(2, 1));
    assert!(!map.has_subfloor(2, 2));
    assert_eq!(map.generation(), gen + 1);
    let gen2 = map.generation();
    assert!(map.set_subfloor(2, 1, false).is_ok());
    assert!(!map.has_subfloor(2, 1));
    assert_eq!(map.generation(), gen2 + 1);
}

#[test]
fn set_subfloor_out_of_bounds_returns_err_and_no_change() {
    let mut map = TileMap::filled(4, 3, TileKind::Floor);
    let gen = map.generation();
    assert!(map.set_subfloor(4, 0, true).is_err());
    assert!(map.set_subfloor(0, 3, true).is_err());
    assert!(map.set_subfloor(9, 9, true).is_err());
    assert!(!map.has_subfloor(4, 0));
    assert_eq!(map.generation(), gen);
}

#[test]
fn has_subfloor_out_of_bounds_returns_false() {
    let map = TileMap::filled(4, 3, TileKind::Floor);
    assert!(!map.has_subfloor(4, 0));
    assert!(!map.has_subfloor(0, 3));
    assert!(!map.has_subfloor(9, 9));
}

#[test]
fn space_is_blocked_ground_and_subfloor_are_not() {
    let mut map = TileMap::new(4, 3);
    // Underlay defaults to Ground; an untouched tile is Floor here.
    assert!(!map.is_blocked(1, 1));
    let _ = map.set_tile(1, 1, TileKind::Space);
    assert!(map.is_blocked(1, 1));
    let _ = map.set_tile(1, 1, TileKind::Ground);
    assert!(!map.is_blocked(1, 1));
    let _ = map.set_subfloor(1, 1, true);
    let _ = map.set_tile(1, 1, TileKind::Subfloor);
    assert!(!map.is_blocked(1, 1));
}

#[test]
fn set_underlay_changes_underlay() {
    let mut map = TileMap::new(4, 3);
    assert_eq!(map.underlay(), Underlay::Ground);
    map.set_underlay(Underlay::Space);
    assert_eq!(map.underlay(), Underlay::Space);
    map.set_underlay(Underlay::Ground);
    assert_eq!(map.underlay(), Underlay::Ground);
}
