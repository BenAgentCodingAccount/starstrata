//! The item menu (right click, or M on the cursor's item): equip to the
//! slots it can go in, put in hand, drop all or some (carried items only,
//! not what is in a nearby container), open or close a container, swap
//! hands. Rows the rules would refuse are dimmed; picking one says why.

use super::actions::Rules;
use super::view::{InventoryView, ItemInfo};
use crate::game::equipment::{EquipSlot, ItemPlace, Refusal};
use crate::render::ui::{Anchor, MenuLook, MenuState, UiElement};

/// What an item menu row does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemChoice {
    /// Move the whole stack there.
    Move(ItemPlace),
    /// Drop the whole stack.
    Drop,
    /// Ask how many to drop.
    DropSome,
    /// Open its pane.
    Open,
    /// Close its pane.
    Close,
    /// Swap the active hand.
    SwapHands,
    /// Treat yourself with it, at the target zone: swallow a pill, inject
    /// a syringe or medipen, put on wound care.
    Treat,
    /// Move reagents from one bottle or syringe to another.
    Transfer { from: u64, to: u64 },
    /// Take the gun in the active hand into both hands, or lower it.
    Wield,
    /// Load a magazine, cell or rounds into a gun or magazine.
    Load { ammo: u64, into: u64 },
    /// Take out the magazine, cell or rounds in it.
    Unload,
    /// Read your own body with a health analyzer.
    ScanSelf,
    /// Open the window about it.
    Describe,
}

/// One row: its label, what it does, and the refusal that dims it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemRow {
    /// Shown text.
    pub label: String,
    /// What picking it does.
    pub choice: ItemChoice,
    /// Why the rules would refuse it (dimmed), if they would.
    pub refused: Option<Refusal>,
}

/// An open item menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemMenu {
    /// The item it is for.
    pub item: u64,
    /// Title: the item's label.
    pub title: String,
    /// Its rows.
    pub rows: Vec<ItemRow>,
    /// Keyboard and hover selection.
    pub menu: MenuState,
    /// Its top-left corner, in framebuffer pixels.
    pub at: (i32, i32),
}

/// Whether `item` is offered `slot`: its kind lists it, or the slot takes
/// anything that fits (pockets, suit storage) and the rules agree.
fn offers(item: &ItemInfo, slot: EquipSlot, rules: &dyn Rules) -> bool {
    !slot.is_hand()
        && (item.wear.contains(&slot) || rules.can_move(item.id, ItemPlace::Slot(slot)).is_ok())
}

fn row(label: String, choice: ItemChoice, refused: Option<Refusal>) -> ItemRow {
    ItemRow {
        label,
        choice,
        refused,
    }
}

impl ItemMenu {
    /// The menu for carried `item` at `at`, or `None` when it is not shown.
    pub fn new(view: &InventoryView, item: u64, at: (i32, i32), rules: &dyn Rules) -> Option<Self> {
        let info = view.item(item)?;
        let worn_in = view
            .slots
            .iter()
            .find(|s| s.item.as_ref().is_some_and(|i| i.id == item))
            .map(|s| s.slot);
        let mut rows = Vec::new();
        for slot in EquipSlot::ALL {
            if worn_in != Some(slot) && offers(info, slot, rules) {
                let to = ItemPlace::Slot(slot);
                let refused = rules.can_move(item, to).err();
                let label = format!("Equip: {}", view.slot(slot).name);
                rows.push(row(label, ItemChoice::Move(to), refused));
            }
        }
        if worn_in != Some(view.active.slot()) {
            let to = ItemPlace::Hand(view.active);
            let refused = rules.can_move(item, to).err();
            rows.push(row("Put in hand".into(), ItemChoice::Move(to), refused));
        }
        rows.extend(super::medicine::rows(view, info));
        rows.extend(super::ammo::rows(view, info));
        if info.storage.is_some() {
            rows.push(if view.is_open(item) {
                row("Close".into(), ItemChoice::Close, None)
            } else {
                row("Open".into(), ItemChoice::Open, None)
            });
        }
        if view.carries(item) {
            rows.push(row("Drop".into(), ItemChoice::Drop, None));
            if info.count > 1 {
                rows.push(row("Drop some...".into(), ItemChoice::DropSome, None));
            }
        }
        rows.push(row("What it is".into(), ItemChoice::Describe, None));
        rows.push(row("Swap hands".into(), ItemChoice::SwapHands, None));
        Some(Self {
            item,
            title: info.label(),
            menu: MenuState::new(rows.len()),
            rows,
            at,
        })
    }

    /// The labels, in order.
    pub fn labels(&self) -> Vec<&str> {
        self.rows.iter().map(|r| r.label.as_str()).collect()
    }

    /// The menu element, its top-left at `at` (the window moves it on
    /// screen).
    pub fn element(&self) -> UiElement {
        UiElement::Menu {
            anchor: Anchor::TopLeft,
            x: self.at.0,
            y: self.at.1.max(0) as u32,
            title: self.title.clone(),
            rows: self.rows.iter().map(|r| (&r.label).into()).collect(),
            dimmed: self.rows.iter().map(|r| r.refused.is_some()).collect(),
            selected: Some(self.menu.selected),
            size: 1600,
            closable: false,
            look: MenuLook::List,
            hint: String::new(),
        }
    }
}
