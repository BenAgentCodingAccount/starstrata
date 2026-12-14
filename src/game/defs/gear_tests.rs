//! Unit tests for the item stats and the equipment tables: slots, layers,
//! encumbrance and outfits.

use super::*;
use crate::game::equipment::EquipSlot;
use crate::game::heading::Heading;
use crate::game::routine::CrewRole;

fn item<'a>(defs: &'a Defs, name: &str) -> &'a ItemDef {
    defs.items.iter().find(|d| d.name == name).expect(name)
}

#[test]
fn every_item_has_mass_volume_and_known_slots() {
    let defs = Defs::builtin();
    assert!(defs.items.len() >= 26);
    for d in &defs.items {
        assert!(d.mass_g > 0 && d.volume_ml > 0, "{}", d.name);
        for slot in &d.slots {
            assert_eq!(defs.slots.iter().filter(|s| s.slot == *slot).count(), 1);
        }
    }
    assert_eq!(defs.slots.len(), EquipSlot::ALL.len());
}

#[test]
fn bad_item_stats_are_refused() {
    let mut defs = Defs::builtin().clone();
    defs.items[0].mass_g = 0;
    assert!(defs
        .validate()
        .unwrap_err()
        .contains("mass_g and a volume_ml"));
    let mut defs = Defs::builtin().clone();
    defs.items[1].volume_ml = 0;
    assert!(defs
        .validate()
        .unwrap_err()
        .contains("mass_g and a volume_ml"));
    let mut defs = Defs::builtin().clone();
    defs.items[0].slots = vec![EquipSlot::Head, EquipSlot::Handcuffs];
    assert!(defs
        .validate()
        .unwrap_err()
        .contains("lists slot Handcuffs"));
    let mut defs = Defs::builtin().clone();
    defs.items[0].slots = vec![EquipSlot::LeftPocket];
    assert!(defs
        .validate()
        .unwrap_err()
        .contains("lists slot LeftPocket"));
}

#[test]
fn every_slot_has_one_entry() {
    let mut defs = Defs::builtin().clone();
    defs.slots.retain(|s| s.slot != EquipSlot::Neck);
    assert!(defs.validate().unwrap_err().contains("Neck has 0 entries"));
    let mut defs = Defs::builtin().clone();
    let extra = defs.slots[0].clone();
    defs.slots.push(extra);
    assert!(defs
        .validate()
        .unwrap_err()
        .contains("LeftHand has 2 entries"));
}

#[test]
fn slots_follow_tg_rules() {
    let defs = Defs::builtin();
    for s in [
        EquipSlot::Id,
        EquipSlot::Belt,
        EquipSlot::LeftPocket,
        EquipSlot::RightPocket,
    ] {
        assert_eq!(defs.slot(s).requires, Some(EquipSlot::Jumpsuit), "{s:?}");
    }
    assert_eq!(
        defs.slot(EquipSlot::SuitStorage).requires,
        Some(EquipSlot::OuterSuit)
    );
    let (cuffs, wrench) = (item(defs, "Handcuffs"), item(defs, "Wrench"));
    assert!(defs.fits_slot(cuffs, EquipSlot::Handcuffs, None));
    assert!(!defs.fits_slot(wrench, EquipSlot::Handcuffs, None));
    assert!(
        defs.fits_slot(wrench, EquipSlot::LeftPocket, None),
        "small: a pocket"
    );
    assert!(!defs.fits_slot(item(defs, "Backpack"), EquipSlot::LeftPocket, None));
    assert!(defs.fits_slot(item(defs, "Backpack"), EquipSlot::RightHand, None));
    let vest = item(defs, "Armour Vest");
    assert!(defs.fits_slot(
        item(defs, "Oxygen Tank"),
        EquipSlot::SuitStorage,
        Some(vest)
    ));
    assert!(!defs.fits_slot(item(defs, "Ration"), EquipSlot::SuitStorage, Some(vest)));
    assert!(
        !defs.fits_slot(wrench, EquipSlot::SuitStorage, None),
        "no suit"
    );
}

#[test]
fn storage_takes_by_size_and_tag() {
    let defs = Defs::builtin();
    let pack = item(defs, "Backpack").storage.as_ref().unwrap();
    let belt = item(defs, "Toolbelt").storage.as_ref().unwrap();
    let boxed = item(defs, "Box").storage.as_ref().unwrap();
    assert!(pack.admits(item(defs, "Box")), "a box fits in a backpack");
    assert!(!pack.admits(item(defs, "Backpack")), "a backpack does not");
    assert!(belt.admits(item(defs, "Wrench")) && !belt.admits(item(defs, "Ration")));
    assert!(!boxed.admits(item(defs, "Box")));
}

#[test]
fn layers_place_every_drawn_slot_once() {
    let defs = Defs::builtin();
    let base = defs.layer_order(Heading::S);
    for s in &defs.slots {
        let n = base.iter().filter(|&&l| l == Layer::Slot(s.slot)).count();
        assert_eq!(n, usize::from(s.drawn), "{:?}", s.slot);
    }
    assert_eq!(base.first(), Some(&Layer::Body));
    let north = defs.layer_order(Heading::N);
    assert_eq!(north.len(), base.len());
    let at = |o: &[Layer], l| o.iter().position(|&x| x == l).unwrap();
    assert_eq!(
        at(&north, Layer::Slot(EquipSlot::Back)),
        at(&north, Layer::Hair) + 1
    );
    let (l, r) = (
        Layer::Slot(EquipSlot::LeftHand),
        Layer::Slot(EquipSlot::RightHand),
    );
    assert!(at(&base, l) < at(&base, r) && at(&north, l) > at(&north, r));
}

#[test]
fn bad_layers_are_refused() {
    let mut defs = Defs::builtin().clone();
    defs.layers
        .base
        .retain(|&l| l != Layer::Slot(EquipSlot::Head));
    assert!(defs
        .validate()
        .unwrap_err()
        .contains("Head is in base 0 times"));
    let mut defs = Defs::builtin().clone();
    defs.layers.base.push(Layer::Slot(EquipSlot::LeftPocket));
    assert!(defs
        .validate()
        .unwrap_err()
        .contains("LeftPocket is in base 1 times"));
}

#[test]
fn encumbrance_tiers_slow_past_the_soft_limit() {
    let defs = Defs::builtin();
    assert_eq!(defs.extra_step_ticks(0), 0);
    assert_eq!(defs.extra_step_ticks(defs.encumbrance.soft_g), 0);
    assert_eq!(defs.extra_step_ticks(25_000), 1);
    assert_eq!(defs.extra_step_ticks(45_000), 4);
    let mut defs = defs.clone();
    defs.encumbrance.hard_g = defs.encumbrance.soft_g;
    assert!(defs
        .validate()
        .unwrap_err()
        .contains("soft_g must be below"));
    let mut defs = Defs::builtin().clone();
    defs.encumbrance.tiers.reverse();
    assert!(defs.validate().unwrap_err().contains("tiers must rise"));
}

#[test]
fn outfits_cover_player_and_every_role() {
    let defs = Defs::builtin();
    let player = defs.outfit(Who::Player, None).expect("player outfit");
    for slot in [
        EquipSlot::Jumpsuit,
        EquipSlot::Back,
        EquipSlot::Belt,
        EquipSlot::Id,
    ] {
        assert!(player.worn.iter().any(|w| w.slot == slot), "{slot:?}");
    }
    assert!(defs.outfit(Who::Crew, None).is_some());
    for role in [CrewRole::Engineer, CrewRole::Quartermaster] {
        assert_eq!(defs.outfit(Who::Crew, Some(role)).unwrap().role, Some(role));
    }
}

/// The builtin outfits with `edit` applied to the player's.
fn edited_player(edit: impl FnOnce(&mut OutfitDef)) -> Result<(), String> {
    let mut defs = Defs::builtin().clone();
    edit(
        defs.outfits
            .iter_mut()
            .find(|o| o.who == Who::Player)
            .unwrap(),
    );
    defs.validate()
}

/// The outfit's back slot entry.
fn back(o: &mut OutfitDef) -> &mut OutfitItem {
    o.worn
        .iter_mut()
        .find(|w| w.slot == EquipSlot::Back)
        .unwrap()
}

#[test]
fn bad_outfits_are_refused() {
    let err = edited_player(|o| back(o).item = 999).unwrap_err();
    assert!(err.contains("item id 999"), "{err}");
    let err = edited_player(|o| back(o).item = 7).unwrap_err();
    assert!(err.contains("does not fit Back"), "{err}");
    let err = edited_player(|o| o.worn.retain(|w| w.slot != EquipSlot::Jumpsuit)).unwrap_err();
    assert!(err.contains("needs Jumpsuit worn"), "{err}");
    let err = edited_player(|o| back(o).contents = vec![(2, 100)]).unwrap_err();
    assert!(err.contains("over its 25000 ml"), "{err}");
    let err = edited_player(|o| back(o).contents = vec![(18, 1)]).unwrap_err();
    assert!(err.contains("Backpack does not go in Backpack"), "{err}");
    let err = edited_player(|o| {
        let belt = o
            .worn
            .iter_mut()
            .find(|w| w.slot == EquipSlot::Belt)
            .unwrap();
        belt.contents = vec![(2, 1)];
    })
    .unwrap_err();
    assert!(err.contains("Ration does not go in Toolbelt"), "{err}");
    let err = edited_player(|o| {
        o.worn.push(OutfitItem {
            slot: EquipSlot::SuitStorage,
            item: 22,
            contents: vec![],
        })
    })
    .unwrap_err();
    assert!(
        err.contains("Oxygen Tank does not fit SuitStorage"),
        "{err}"
    );
    edited_player(|o| {
        o.worn.push(OutfitItem {
            slot: EquipSlot::OuterSuit,
            item: 8,
            contents: vec![],
        });
        o.worn.push(OutfitItem {
            slot: EquipSlot::SuitStorage,
            item: 22,
            contents: vec![],
        });
    })
    .expect("a tank in a vest's suit storage");
}
