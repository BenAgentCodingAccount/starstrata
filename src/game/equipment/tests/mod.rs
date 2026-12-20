//! Tests of the equipment rules, one file per area. Item kinds used (from
//! `items.ron`): 1 Wrench (tool), 2 Ration (stacks of 10, 300 ml),
//! 7 Grey Jumpsuit, 8 Armour Vest (suit storage takes tool, light, tank),
//! 16 ID Card, 17 Toolbelt (tools up to 1 L), 18 Backpack (8 L; takes up to
//! 5 L each, 25 L in all), 19 Box (3.5 L; takes up to 500 ml, 3 L in all),
//! 22 Oxygen Tank (tank), 23 Flashlight (tool, light).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::rules::{equip, pick_up};
use super::{EquipSlot, Equipment};
use crate::game::defs::Defs;
use crate::game::engine::NextPersistId;
use crate::game::grid::{GridTransform, Grids};
use crate::game::spawn_with_id;
use crate::game::world::{Item, PersistId, Position, TileKind, TileMap};

mod carry;
mod containers;
mod load;
mod outside;
mod persist;
mod slots;
mod stacks;

/// Where test characters stand.
pub(super) const FEET: Position = Position::primary(5, 5);

/// A world with the built-in defs, ids from 1 and a grid of nothing but
/// Storage tiles, so a storage unit may stand anywhere on it.
pub(super) fn world() -> World {
    let mut w = World::new();
    w.insert_resource(Defs::builtin().clone());
    w.insert_resource(NextPersistId(1));
    let mut grids = Grids::new();
    let tiles = TileMap::filled(16, 16, TileKind::Storage);
    grids.spawn_grid(tiles, GridTransform::default(), true);
    w.insert_resource(grids);
    w
}

/// A character at [`FEET`] with empty equipment.
pub(super) fn person(w: &mut World) -> Entity {
    spawn_with_id(w, (FEET, Equipment::default()))
}

/// `count` of `kind` on the ground at [`FEET`].
pub(super) fn ground(w: &mut World, kind: u16, count: u16) -> Entity {
    let item = w.resource::<Defs>().new_item(kind, count);
    spawn_with_id(w, (FEET, item))
}

/// `count` of `kind` picked up by `who` (into a hand or worn storage).
pub(super) fn hold(w: &mut World, who: Entity, kind: u16, count: u16) -> Entity {
    let item = ground(w, kind, count);
    pick_up(w, who, item, count).expect("picked up");
    item
}

/// One `kind` worn by `who` in `slot`.
pub(super) fn wear(w: &mut World, who: Entity, kind: u16, slot: EquipSlot) -> Entity {
    let item = hold(w, who, kind, 1);
    equip(w, who, item, slot).expect("worn");
    item
}

/// The item in `slot` of `who`.
pub(super) fn in_slot(w: &World, who: Entity, slot: EquipSlot) -> Option<Entity> {
    w.get::<Equipment>(who).and_then(|e| e.get(slot))
}

/// The `PersistId` of `e`.
pub(super) fn pid(w: &World, e: Entity) -> u64 {
    w.get::<PersistId>(e).unwrap().0
}

/// The stack count of `e`.
pub(super) fn count(w: &World, e: Entity) -> u16 {
    w.get::<Item>(e).unwrap().stack_count
}

/// Whether `e` lies on the ground at [`FEET`].
pub(super) fn on_ground(w: &World, e: Entity) -> bool {
    w.get::<Position>(e) == Some(&FEET)
}

/// Store `item` in the carried `container` of `who`.
pub(super) fn put_in(
    w: &mut World,
    who: Entity,
    item: Entity,
    container: Entity,
) -> Result<u16, super::Refusal> {
    let id = pid(w, container);
    super::rules::store(w, who, item, id)
}

/// The place inside `container`.
pub(super) fn inside(w: &World, container: Entity) -> super::ItemPlace {
    super::ItemPlace::Container(pid(w, container))
}
