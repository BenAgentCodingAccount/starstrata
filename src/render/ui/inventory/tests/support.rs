//! Hand-built views for the inventory tests.

use super::super::*;
use crate::game::equipment::{Hand, ItemPlace, Refusal};
use crate::game::view::{LoadView, StorageUse};
use crate::render::ui::Rect;

/// A framebuffer the size of the fallback window.
pub const WIN: (u32, u32) = (1280, 720);

/// An item that is not a container.
pub fn item(id: u64, name: &str, count: u16) -> ItemInfo {
    ItemInfo {
        id,
        kind: 0,
        name: name.to_string(),
        count,
        mass_g: 1000,
        volume_ml: 500,
        storage: None,
        wear: Vec::new(),
        medicine: None,
        ammo: None,
        wound_care: false,
        food: false,
        scans: false,
        size: Some(crate::game::defs::SizeClass::Small),
        armor: String::new(),
        sprite: None,
        ink: crate::render::ui::widgets::Ink::Item,
    }
}

/// A container holding `capacity_ml`.
pub fn container(id: u64, name: &str, capacity_ml: u32) -> ItemInfo {
    ItemInfo {
        storage: Some(StorageUse {
            used_ml: 0,
            capacity_ml,
        }),
        ..item(id, name, 1)
    }
}

/// Nothing worn or held, the left hand active, no panes.
pub fn empty_view() -> InventoryView {
    InventoryView {
        slots: EquipSlot::ALL
            .into_iter()
            .map(|slot| SlotBox {
                slot,
                name: format!("{slot:?}"),
                item: None,
                needs: None,
            })
            .collect(),
        active: Hand::Left,
        wielded: false,
        panes: Vec::new(),
        load: LoadView {
            mass_g: 5000,
            soft_g: 20000,
            hard_g: 50000,
            extra_step_ticks: 0,
            step_wait: 0,
        },
    }
}

/// Put `info` in `slot`.
pub fn wear(view: &mut InventoryView, slot: EquipSlot, info: ItemInfo) {
    view.slots[slot.index()].item = Some(info);
}

/// Open a pane for `container` holding `rows`.
pub fn open_pane(view: &mut InventoryView, container: &ItemInfo, rows: Vec<ItemInfo>) {
    view.panes.push(Pane {
        container: container.id,
        name: container.name.clone(),
        storage: container.storage.expect("a container"),
        rows,
        nearby: false,
    });
}

/// Rules that allow every move.
pub fn allow(_: u64, _: ItemPlace) -> Result<u16, Refusal> {
    Ok(1)
}

/// Rules that refuse every move with `SlotTaken`.
pub fn refuse(_: u64, _: ItemPlace) -> Result<u16, Refusal> {
    Err(Refusal::SlotTaken)
}

/// A context over `view` with `rules` in [`WIN`].
pub fn cx<'a>(view: &'a InventoryView, rules: &'a dyn Rules) -> InvCx<'a> {
    InvCx {
        view,
        rules,
        win: WIN,
        target: Default::default(),
    }
}

/// The centre of `rect`.
pub fn centre(rect: Rect) -> (i32, i32) {
    (rect.x + rect.w as i32 / 2, rect.y + rect.h as i32 / 2)
}

/// A backpack (id 100) on the back with a box (101) and rations (102)
/// inside, its pane open.
pub fn backpack_view() -> InventoryView {
    let mut view = empty_view();
    let pack = container(100, "Backpack", 25000);
    wear(&mut view, EquipSlot::Back, pack.clone());
    open_pane(
        &mut view,
        &pack,
        vec![container(101, "Box", 3000), item(102, "Ration", 5)],
    );
    view
}
