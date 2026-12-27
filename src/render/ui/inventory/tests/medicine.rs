//! The item menu's medicine rows and how bottles and syringes are
//! labelled.

use super::super::*;
use super::support::*;
use crate::game::defs::MedicineKind;
use crate::game::equipment::{EquipSlot, ItemPlace, Refusal};

fn medicine(id: u64, name: &str, kind: MedicineKind, amount: u32, room: u32) -> ItemInfo {
    let summary = if amount == 0 {
        "empty".to_string()
    } else {
        format!("Bicaridine {}u", units(amount))
    };
    ItemInfo {
        medicine: Some(MedicineInfo {
            kind,
            summary,
            amount,
            room,
        }),
        ..item(id, name, 1)
    }
}

fn hands_only(_: u64, to: ItemPlace) -> Result<u16, Refusal> {
    match to {
        ItemPlace::Hand(_) => Ok(1),
        _ => Err(Refusal::DoesNotFit),
    }
}

#[test]
fn a_bottle_or_syringe_is_labelled_with_what_it_holds() {
    let syringe = medicine(1, "Syringe", MedicineKind::Syringe, 0, 1500);
    assert_eq!(syringe.label(), "Syringe (empty)");
    let bottle = medicine(2, "Bicaridine Bottle", MedicineKind::Bottle, 3000, 0);
    assert_eq!(bottle.label(), "Bicaridine Bottle (Bicaridine 30u)");
    let mut pills = medicine(3, "Bicaridine Pill", MedicineKind::Pill, 1000, 0);
    pills.count = 4;
    assert_eq!(pills.label(), "Bicaridine Pill x4");
}

#[test]
fn an_empty_syringe_offers_to_draw_and_a_full_one_to_inject_or_fill() {
    let mut view = empty_view();
    let bottle = medicine(2, "Bicaridine Bottle", MedicineKind::Bottle, 1500, 1500);
    wear(&mut view, EquipSlot::RightHand, bottle);
    wear(
        &mut view,
        EquipSlot::LeftHand,
        medicine(1, "Syringe", MedicineKind::Syringe, 0, 1500),
    );
    let menu = ItemMenu::new(&view, 1, (0, 0), &hands_only).unwrap();
    assert_eq!(
        menu.labels(),
        vec![
            "Draw from Bicaridine Bottle (Bicaridine 15u)",
            "Drop",
            "What it is",
            "Swap hands"
        ]
    );
    assert_eq!(menu.rows[0].choice, ItemChoice::Transfer { from: 2, to: 1 });
    wear(
        &mut view,
        EquipSlot::LeftHand,
        medicine(1, "Syringe", MedicineKind::Syringe, 1500, 0),
    );
    let menu = ItemMenu::new(&view, 1, (0, 0), &hands_only).unwrap();
    assert_eq!(menu.rows[0].label, "Inject yourself");
    assert_eq!(menu.rows[0].choice, ItemChoice::Treat);
    assert_eq!(menu.rows[1].choice, ItemChoice::Transfer { from: 1, to: 2 });
}

#[test]
fn pills_are_swallowed_and_bottles_are_not_taken() {
    let mut view = empty_view();
    wear(
        &mut view,
        EquipSlot::LeftHand,
        medicine(3, "Bicaridine Pill", MedicineKind::Pill, 1000, 0),
    );
    wear(
        &mut view,
        EquipSlot::RightHand,
        medicine(2, "Bicaridine Bottle", MedicineKind::Bottle, 3000, 0),
    );
    let pill = ItemMenu::new(&view, 3, (0, 0), &hands_only).unwrap();
    assert_eq!(pill.labels()[0], "Swallow");
    let bottle = ItemMenu::new(&view, 2, (0, 0), &hands_only).unwrap();
    assert_eq!(
        bottle.labels(),
        vec!["Put in hand", "Drop", "What it is", "Swap hands"]
    );
}

#[test]
fn carried_wound_care_offers_apply() {
    let mut view = empty_view();
    let gauze = ItemInfo {
        wound_care: true,
        ..item(4, "Gauze", 5)
    };
    wear(&mut view, EquipSlot::LeftHand, gauze);
    let menu = ItemMenu::new(&view, 4, (0, 0), &hands_only).unwrap();
    assert_eq!(menu.labels()[0], "Apply");
    assert_eq!(menu.rows[0].choice, ItemChoice::Treat);
}

#[test]
fn a_carried_analyzer_offers_scan_yourself() {
    let mut view = empty_view();
    let analyzer = ItemInfo {
        scans: true,
        ..item(5, "Health Analyzer", 1)
    };
    wear(&mut view, EquipSlot::LeftHand, analyzer);
    let menu = ItemMenu::new(&view, 5, (0, 0), &hands_only).unwrap();
    assert_eq!(menu.labels()[0], "Scan yourself");
    assert_eq!(menu.rows[0].choice, ItemChoice::ScanSelf);
}
