//! Guns and ammunition in the inventory: how full one is, in words, and
//! the item menu's rows for wielding, loading and unloading.

use super::item_menu::{ItemChoice, ItemRow};
use super::view::{InventoryView, ItemInfo};
use crate::game::equipment::Refusal;
use crate::game::view::AmmoView;

/// How full it is: `12+1/12` (the chamber's round after the plus), `7/12`,
/// `no magazine`.
pub fn summary(a: &AmmoView) -> String {
    let chamber = if a.chambered { "+1" } else { "" };
    match a.fed {
        Some(n) => format!("{n}{chamber}/{}", a.holds),
        None if a.chambered => "no magazine, 1 chambered".to_string(),
        None => "no magazine".to_string(),
    }
}

/// The item menu's gun and ammunition rows for the carried `item`: wield
/// it when it is the gun in hand; load it with
/// what is carried that fits, or take out what is in it; for a magazine
/// or rounds, load them into what takes them.
pub fn rows(view: &InventoryView, item: &ItemInfo) -> Vec<ItemRow> {
    if !view.carries(item.id) {
        return Vec::new();
    }
    let mut out = Vec::new();
    if view.held_gun().is_some_and(|gun| gun.id == item.id) {
        let free = view.wielded || view.free_hand().is_some();
        let label = if view.wielded {
            "Hold in one hand"
        } else {
            "Wield in both hands"
        };
        out.push(ItemRow {
            label: label.to_string(),
            choice: ItemChoice::Wield,
            refused: (!free).then_some(Refusal::SlotTaken),
        });
    }
    for other in carried(view).filter(|o| o.id != item.id) {
        if takes(item, other) {
            let choice = load(other.id, item.id);
            out.push(row(format!("Load {}", other.label()), choice));
        } else if takes(other, item) {
            let choice = load(item.id, other.id);
            out.push(row(format!("Load into {}", other.label()), choice));
        }
    }
    let label = item.ammo.as_ref().and_then(|a| match (a.fed, a.takes) {
        (Some(_), Some(_)) if a.whole => Some("Eject"),
        (None, _) if a.chambered => Some("Clear the chamber"),
        (Some(1..), Some(_)) => Some("Unload"),
        _ => None,
    });
    if let Some(label) = label {
        out.push(row(label.to_string(), ItemChoice::Unload));
    }
    out
}

/// Whether `ammo` goes into `into` now: it is the kind that loads it, and
/// there is room (a magazine always fits: the one in the gun comes out).
fn takes(into: &ItemInfo, ammo: &ItemInfo) -> bool {
    into.ammo
        .as_ref()
        .is_some_and(|a| a.takes == Some(ammo.kind) && (a.whole || a.fed.unwrap_or(0) < a.holds))
}

/// Everything in `view` the player carries, in view order.
fn carried(view: &InventoryView) -> impl Iterator<Item = &ItemInfo> {
    view.slots
        .iter()
        .filter_map(|s| s.item.as_ref())
        .chain(view.panes.iter().flat_map(|p| p.rows.iter()))
        .filter(|i| view.carries(i.id))
}

fn load(ammo: u64, into: u64) -> ItemChoice {
    ItemChoice::Load { ammo, into }
}

fn row(label: String, choice: ItemChoice) -> ItemRow {
    ItemRow {
        label,
        choice,
        refused: None,
    }
}
