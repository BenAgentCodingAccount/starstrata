//! Read-only views of what characters carry, for viewports: each slot's
//! item, a container's contents and the carried list in carried order.
//! Plain data (kind ids, names, counts, `PersistId`s); renderers pick the
//! sprites.

use bevy_ecs::entity::Entity;

use crate::game::engine::GameEngine;
use crate::game::equipment::{carried, EquipSlot, Equipment, Location};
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
        let it = self.ecs.get::<Item>(item)?;
        let id_of = |e: Entity| self.ecs.get::<PersistId>(e).map(|p| p.0);
        Some(CarriedRow {
            id: id_of(item)?,
            kind: it.item_type_id,
            name: self.defs().item_name(it.item_type_id).to_string(),
            count: it.stack_count,
            slot: match at {
                Location::Worn(slot) => Some(slot),
                Location::In(_) => None,
            },
            inside: match at {
                Location::Worn(_) => None,
                Location::In(container) => id_of(container),
            },
            depth,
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

    /// Mass of everything `who` carries, in grams.
    pub fn carried_mass_g(&self, who: Entity) -> u64 {
        crate::game::equipment::carried_mass_g(&self.ecs, who)
    }
}
