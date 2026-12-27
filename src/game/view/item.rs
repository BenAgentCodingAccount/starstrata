//! One item, wherever it is, as the window about it shows it.

use bevy_ecs::entity::Entity;

use super::CarriedRow;
use crate::game::engine::GameEngine;
use crate::game::equipment::{carried, EquipSlot, Equipment};
use crate::game::medical::gear::tank_gas;
use crate::game::persist_index::by_id;
use crate::game::world::{Item, PersistId};

/// An item and how full it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemView {
    pub row: CarriedRow,
    /// What is directly inside it, in stored order.
    pub inside: Vec<CarriedRow>,
    /// For a gas tank: the gas in it and a full one's.
    pub gas: Option<(u64, u64)>,
}

impl GameEngine {
    /// The `PersistId` of `entity`: what commands and views call it by.
    pub fn persist_id(&self, entity: Entity) -> Option<u64> {
        self.ecs.get::<PersistId>(entity).map(|p| p.0)
    }

    /// The item with `PersistId` `id`, lying, worn or inside something.
    pub fn item_view(&self, id: u64) -> Option<ItemView> {
        let item = by_id(&self.ecs, id)?;
        let row = self.item_row(item, None, None, 0)?;
        let capacity = self.defs().item(row.kind).map_or(0, |d| d.gas_capacity);
        let gas = (capacity > 0).then(|| (tank_gas(&self.ecs, item).total(), capacity.into()));
        let inside = carried::contents(&self.ecs, item).iter();
        let inside = inside.filter_map(|&e| self.item_row(e, None, Some(id), 1));
        Some(ItemView {
            inside: inside.collect(),
            row,
            gas,
        })
    }

    /// What `who` has now in place of an item of kind `kind`: what they
    /// wear where it goes, or the gun they carry for a gun.
    pub fn instead_of(&self, who: Entity, kind: u16) -> Option<CarriedRow> {
        let def = self.defs().item(kind)?;
        let equipment = self.ecs.get::<Equipment>(who)?;
        if def.gun.is_some() {
            let carried = self.carried_list(who).into_iter();
            return carried
                .min_by_key(|r| (r.ammo.is_none_or(|a| !a.gun), r.depth))
                .filter(|r| r.ammo.is_some_and(|a| a.gun));
        }
        let worn = |&slot: &EquipSlot| equipment.get(slot);
        let item = def.slots.iter().find_map(worn)?;
        self.ecs.get::<Item>(item)?;
        self.item_row(item, None, None, 0)
    }
}
