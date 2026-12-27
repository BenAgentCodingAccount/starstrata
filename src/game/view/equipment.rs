//! Read-only views of what characters carry, for viewports: each slot's
//! item, a container's contents and the carried list in carried order.
//! Plain data (kind ids, names, counts, `PersistId`s); renderers pick the
//! sprites.

use bevy_ecs::entity::Entity;

use crate::game::engine::GameEngine;
use crate::game::equipment::carried::{find_by_id, item_mass_g, used_ml};
use crate::game::equipment::rules::can_move;
use crate::game::equipment::{
    carried, outside, EquipSlot, Equipment, ItemPlace, Location, Refusal,
};
use crate::game::world::{Item, PersistId};

/// One item as a viewport sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarriedRow {
    /// The item entity's `PersistId` (what `Drop` and `MoveItem` take).
    pub id: u64,
    /// Its kind (`items.ron` id).
    pub kind: u16,
    /// Its kind's name.
    pub name: String,
    /// How many are in the stack.
    pub count: u16,
    /// The slot it is in, for an item in a slot (`None` inside a
    /// container).
    pub slot: Option<EquipSlot>,
    /// The `PersistId` of the container it is in, if any.
    pub inside: Option<u64>,
    /// Containers it is inside (0 in a slot).
    pub depth: u8,
    /// Mass of the stack and everything inside it, in grams.
    pub mass_g: u64,
    /// Volume of the stack (per-unit volume times count), in millilitres.
    pub volume_ml: u64,
    /// How full it is, when it is a container.
    pub storage: Option<StorageUse>,
    /// What it is and holds, when it is medicine.
    pub medicine: Option<super::MedicineView>,
    /// What is loaded in it, when it is a gun, magazine or power cell.
    pub ammo: Option<super::AmmoView>,
    /// Whether it is wound care (bandages and the like).
    pub wound_care: bool,
    /// Whether it can be eaten.
    pub food: bool,
    /// Whether it is a health analyzer.
    pub scans: bool,
    /// For a blood bag: the blood left and a full one's, in hundredths of
    /// a unit.
    pub blood: Option<(u32, u32)>,
}

/// How full a container is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StorageUse {
    /// Volume of what is inside, in millilitres.
    pub used_ml: u64,
    /// Most it holds, in millilitres.
    pub capacity_ml: u32,
}

/// A container `who` can reach into without carrying it (a box on the
/// floor, a storage unit, or a container inside one), as a viewport sees
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReachedContainer {
    /// Its `PersistId` (what `MoveItem`'s `ItemPlace::Container` takes).
    pub id: u64,
    /// Its name: the item kind's, or the storage tile's.
    pub name: String,
    /// How full it is.
    pub storage: StorageUse,
    /// What is directly inside it, in stored order.
    pub rows: Vec<CarriedRow>,
}

/// One filled slot of a character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotView {
    /// The slot.
    pub slot: EquipSlot,
    /// The slot's name (`slots.ron`).
    pub slot_name: String,
    /// What is in it.
    pub item: CarriedRow,
}

impl GameEngine {
    /// The row for item entity `item`, at `at`, `depth` deep.
    fn carried_row(&self, item: Entity, at: Location, depth: u8) -> Option<CarriedRow> {
        let id_of = |e: Entity| self.ecs.get::<PersistId>(e).map(|p| p.0);
        match at {
            Location::Worn(slot) => self.item_row(item, Some(slot), None, depth),
            Location::In(container) => self.item_row(item, None, id_of(container), depth),
        }
    }

    /// The row for item entity `item`, in `slot` or `inside` a container.
    pub(super) fn item_row(
        &self,
        item: Entity,
        slot: Option<EquipSlot>,
        inside: Option<u64>,
        depth: u8,
    ) -> Option<CarriedRow> {
        let it = self.ecs.get::<Item>(item)?;
        let def = self.defs().item(it.item_type_id);
        Some(CarriedRow {
            id: self.ecs.get::<PersistId>(item)?.0,
            kind: it.item_type_id,
            name: self.defs().item_name(it.item_type_id).to_string(),
            count: it.stack_count,
            slot,
            inside,
            depth,
            mass_g: item_mass_g(&self.ecs, item),
            volume_ml: u64::from(def.map_or(0, |d| d.volume_ml)) * u64::from(it.stack_count),
            storage: def.and_then(|d| d.storage.as_ref()).map(|s| StorageUse {
                used_ml: used_ml(&self.ecs, item),
                capacity_ml: s.capacity_ml,
            }),
            medicine: self.medicine_of(item),
            ammo: self.ammo_of(item),
            wound_care: def.is_some_and(|d| d.wound_care.is_some()),
            food: def.is_some_and(|d| d.food.is_some()),
            scans: def.is_some_and(|d| d.scans),
            blood: def.and_then(|d| d.blood_bag).map(|bag| {
                let left = crate::game::medical::iv::blood_left(&self.ecs, item);
                (left.unwrap_or(bag.capacity), bag.capacity)
            }),
        })
    }

    /// Everything `who` carries, in carried order (active hand, other hand,
    /// worn slots in slot order, each followed depth-first by what is
    /// inside it).
    pub fn carried_list(&self, who: Entity) -> Vec<CarriedRow> {
        carried(&self.ecs, who)
            .into_iter()
            .filter_map(|c| self.carried_row(c.item, c.at, c.depth))
            .collect()
    }

    /// The filled slots of `who` (hands included), in slot order.
    pub fn equipment_of(&self, who: Entity) -> Vec<SlotView> {
        let Some(equipment) = self.ecs.get::<Equipment>(who) else {
            return Vec::new();
        };
        EquipSlot::ALL
            .into_iter()
            .filter_map(|slot| {
                let item = equipment.get(slot)?;
                Some(SlotView {
                    slot,
                    slot_name: self.defs().slot(slot).name.clone(),
                    item: self.carried_row(item, Location::Worn(slot), 0)?,
                })
            })
            .collect()
    }

    /// The active hand of `who`, if they have equipment.
    pub fn active_hand(&self, who: Entity) -> Option<crate::game::equipment::Hand> {
        self.ecs.get::<Equipment>(who).map(|e| e.active)
    }

    /// What is directly inside the carried container with `PersistId`
    /// `container` of `who`, in stored order.
    pub fn container_contents(&self, who: Entity, container: u64) -> Vec<CarriedRow> {
        self.carried_list(who)
            .into_iter()
            .filter(|r| r.inside == Some(container))
            .collect()
    }

    /// How many of the item with `PersistId` `item` (carried, or inside a
    /// container in reach) `who` could move to `to` now (at least 1), or
    /// why not: the rules' own answer ([`can_move`]), read-only, so a UI
    /// can say why before it asks.
    pub fn can_move_item(&self, who: Entity, item: u64, to: ItemPlace) -> Result<u16, Refusal> {
        let found = find_by_id(&self.ecs, who, item)
            .or_else(|| outside::find_by_id(&self.ecs, who, item))
            .ok_or(Refusal::NoSuchItem)?;
        can_move(&self.ecs, who, found.item, to)
    }

    /// The container with `PersistId` `id` that `who` can reach into
    /// without carrying it ([`outside::container_by_id`]), with what is
    /// directly inside it; `None` when it is out of reach or carried.
    pub fn reached_container(&self, who: Entity, id: u64) -> Option<ReachedContainer> {
        let container = outside::container_by_id(&self.ecs, who, id)?;
        let storage = outside::storage_def(&self.ecs, container)?;
        let name = match self.ecs.get::<Item>(container) {
            Some(it) => self.defs().item_name(it.item_type_id).to_string(),
            None => {
                let tile = crate::game::storage::unit_def(&self.ecs, container)?;
                tile.name.clone()
            }
        };
        let rows = crate::game::equipment::carried::contents(&self.ecs, container)
            .iter()
            .filter_map(|&inner| self.carried_row(inner, Location::In(container), 1))
            .collect();
        Some(ReachedContainer {
            id,
            name,
            storage: StorageUse {
                used_ml: used_ml(&self.ecs, container),
                capacity_ml: storage.capacity_ml,
            },
            rows,
        })
    }

    /// Mass of everything `who` carries, in grams.
    pub fn carried_mass_g(&self, who: Entity) -> u64 {
        crate::game::equipment::carried_mass_g(&self.ecs, who)
    }
}
