//! Guns and magazines: their labels, and the item menu's rows for loading
//! and unloading.

use super::super::*;
use super::support::*;
use crate::game::equipment::{EquipSlot, ItemPlace, Refusal};
use crate::game::view::AmmoView;

const MAGAZINE: u16 = 88;
const ROUND: u16 = 90;

fn pistol(fed: Option<u32>, chambered: bool) -> ItemInfo {
    ItemInfo {
        ammo: Some(AmmoView {
            gun: true,
            fed,
            holds: 12,
            chambered,
            takes: Some(MAGAZINE),
            whole: true,
        }),
        ..item(1, "Pistol", 1)
    }
}

fn magazine(id: u64, fed: u32) -> ItemInfo {
    ItemInfo {
        kind: MAGAZINE,
        ammo: Some(AmmoView {
            gun: false,
            fed: Some(fed),
            holds: 12,
            chambered: false,
            takes: Some(ROUND),
            whole: false,
        }),
        ..item(id, "Pistol Magazine", 1)
    }
}

fn never(_: u64, _: ItemPlace) -> Result<u16, Refusal> {
    Err(Refusal::DoesNotFit)
}

/// The ammunition rows of item `id` with `right` and `left` in hand.
fn labels(right: ItemInfo, left: ItemInfo, id: u64) -> Vec<String> {
    let mut view = empty_view();
    wear(&mut view, EquipSlot::RightHand, right);
    wear(&mut view, EquipSlot::LeftHand, left);
    let menu = ItemMenu::new(&view, id, (0, 0), &never).unwrap();
    let words = ["Load", "Eject", "Clear", "Unload"];
    menu.labels()
        .into_iter()
        .filter(|l| words.iter().any(|w| l.starts_with(w)))
        .map(String::from)
        .collect()
}

#[test]
fn a_gun_is_labelled_with_what_is_loaded() {
    assert_eq!(pistol(Some(12), true).label(), "Pistol (12+1/12)");
    assert_eq!(pistol(None, false).label(), "Pistol (no magazine)");
    assert_eq!(magazine(2, 7).label(), "Pistol Magazine (7/12)");
}

#[test]
fn a_gun_offers_to_load_and_eject() {
    assert_eq!(
        labels(pistol(Some(3), true), magazine(2, 7), 1),
        vec!["Load Pistol Magazine (7/12)", "Eject"]
    );
    assert_eq!(
        labels(pistol(None, true), item(2, "Wrench", 1), 1),
        vec!["Clear the chamber"]
    );
    assert!(labels(pistol(None, false), item(2, "Wrench", 1), 1).is_empty());
}

#[test]
fn rounds_load_into_a_magazine_with_room() {
    let rounds = || ItemInfo {
        kind: ROUND,
        ..item(3, "Pistol Round", 30)
    };
    assert_eq!(
        labels(rounds(), magazine(2, 7), 3),
        vec!["Load into Pistol Magazine (7/12)"]
    );
    assert!(labels(rounds(), magazine(2, 12), 3).is_empty());
    assert_eq!(labels(rounds(), magazine(2, 12), 2), vec!["Unload"]);
}
