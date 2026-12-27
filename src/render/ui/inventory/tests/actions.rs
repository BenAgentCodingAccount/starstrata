//! Clicks and the item menu turned into commands, and refusals into words.

use super::super::*;
use super::support::*;
use crate::game::equipment::{EquipSlot, Hand, ItemPlace, Refusal};
use crate::game::world::PlayerCommand;
use crate::render::ui::Rect;
use crate::render::ui::UiElement;

fn move_cmd(item: u64, to: ItemPlace) -> InvEffect {
    InvEffect::Enqueue(PlayerCommand::MoveItem {
        item,
        count: u16::MAX,
        to,
    })
}

fn click(screen: &mut InventoryScreen, view: &InventoryView, spot: Spot, right: bool) -> InvEffect {
    let at = centre(Layout::new(view, WIN).rect_of(spot).unwrap());
    screen.handle(InvInput::Click { at, right }, &cx(view, &allow))
}

#[test]
fn a_click_on_an_item_with_an_empty_hand_takes_it_into_the_active_hand() {
    let mut view = backpack_view();
    view.active = Hand::Right;
    let mut screen = InventoryScreen::new();
    let row = Spot::Pane {
        container: 100,
        row: Some(1),
    };
    assert_eq!(
        click(&mut screen, &view, row, false),
        move_cmd(102, ItemPlace::Hand(Hand::Right))
    );
    assert_eq!(screen.cursor, row, "the click moves the cursor");
    assert_eq!(
        click(&mut screen, &view, Spot::Slot(EquipSlot::Back), false),
        move_cmd(100, ItemPlace::Hand(Hand::Right))
    );
}

#[test]
fn a_click_on_an_empty_slot_with_an_empty_hand_does_nothing() {
    let view = empty_view();
    let mut screen = InventoryScreen::new();
    let spot = Spot::Slot(EquipSlot::Head);
    assert_eq!(click(&mut screen, &view, spot, false), InvEffect::None);
}

#[test]
fn a_click_with_a_held_item_puts_it_in_the_slot_pane_or_worn_container() {
    let mut view = backpack_view();
    let mut jumpsuit = item(7, "Jumpsuit", 1);
    jumpsuit.wear = vec![EquipSlot::Jumpsuit];
    wear(&mut view, EquipSlot::LeftHand, jumpsuit);
    let mut screen = InventoryScreen::new();
    let slot = Spot::Slot(EquipSlot::Jumpsuit);
    assert_eq!(
        click(&mut screen, &view, slot, false),
        move_cmd(7, ItemPlace::Slot(EquipSlot::Jumpsuit))
    );
    let header = Spot::Pane {
        container: 100,
        row: None,
    };
    assert_eq!(
        click(&mut screen, &view, header, false),
        move_cmd(7, ItemPlace::Container(100))
    );
    let row = Spot::Pane {
        container: 100,
        row: Some(1),
    };
    assert_eq!(
        click(&mut screen, &view, row, false),
        move_cmd(7, ItemPlace::Container(100)),
        "a row puts it into that pane's container"
    );
    assert_eq!(
        click(&mut screen, &view, Spot::Slot(EquipSlot::Back), false),
        move_cmd(7, ItemPlace::Container(100)),
        "a worn backpack stores it, as in tg"
    );
}

#[test]
fn a_click_on_the_active_hand_itself_does_nothing() {
    let mut view = empty_view();
    wear(&mut view, EquipSlot::LeftHand, item(7, "Wrench", 1));
    let mut screen = InventoryScreen::new();
    let hand = Spot::Slot(EquipSlot::LeftHand);
    assert_eq!(click(&mut screen, &view, hand, false), InvEffect::None);
    assert_eq!(screen.cursor, hand);
}

#[test]
fn a_refused_move_sends_nothing_and_says_why() {
    let mut view = empty_view();
    wear(&mut view, EquipSlot::LeftHand, item(7, "Wrench", 1));
    let mut screen = InventoryScreen::new();
    let at = centre(
        Layout::new(&view, WIN)
            .rect_of(Spot::Slot(EquipSlot::Head))
            .unwrap(),
    );
    let effect = screen.handle(InvInput::Click { at, right: false }, &cx(&view, &refuse));
    assert_eq!(effect, InvEffect::None);
    assert_eq!(
        screen.refusal.as_deref(),
        Some("Something is already there")
    );
    // The next successful action clears it.
    screen.handle(
        InvInput::Key(crate::render::StarstrataInput::SwapHands),
        &cx(&view, &allow),
    );
    let hand = Spot::Slot(EquipSlot::Jumpsuit);
    click(&mut screen, &view, hand, false);
    assert_eq!(screen.refusal, None);
}

#[test]
fn a_click_outside_the_screen_closes_it() {
    let view = empty_view();
    let mut screen = InventoryScreen::new();
    let effect = screen.handle(
        InvInput::Click {
            at: (1270, 710),
            right: false,
        },
        &cx(&view, &allow),
    );
    assert_eq!(effect, InvEffect::Close);
}

#[test]
fn a_jumpsuit_menu_offers_its_slot_and_no_open() {
    let mut view = backpack_view();
    let mut jumpsuit = item(7, "Jumpsuit", 1);
    jumpsuit.wear = vec![EquipSlot::Jumpsuit];
    view.panes[0].rows.push(jumpsuit);
    // Only the jumpsuit slot takes it (pockets refuse).
    let rules = |_: u64, to: ItemPlace| match to {
        ItemPlace::Slot(EquipSlot::Jumpsuit) | ItemPlace::Hand(_) => Ok(1),
        _ => Err(Refusal::DoesNotFit),
    };
    let menu = ItemMenu::new(&view, 7, (0, 0), &rules).unwrap();
    assert_eq!(
        menu.labels(),
        vec![
            "Equip: Jumpsuit",
            "Put in hand",
            "Drop",
            "What it is",
            "Swap hands"
        ]
    );
    assert!(menu.rows.iter().all(|r| r.refused.is_none()));
}

#[test]
fn a_box_menu_offers_open_and_no_equip() {
    let view = backpack_view();
    let rules = |_: u64, to: ItemPlace| match to {
        ItemPlace::Hand(_) => Ok(1),
        _ => Err(Refusal::DoesNotFit),
    };
    let menu = ItemMenu::new(&view, 101, (0, 0), &rules).unwrap();
    assert_eq!(
        menu.labels(),
        vec!["Put in hand", "Open", "Drop", "What it is", "Swap hands"]
    );
    let menu = ItemMenu::new(&view, 100, (0, 0), &rules).unwrap();
    assert!(
        menu.labels().contains(&"Close"),
        "the worn backpack is open"
    );
    let menu = ItemMenu::new(&view, 102, (0, 0), &rules).unwrap();
    assert!(menu.labels().contains(&"Drop some..."), "a stack splits");
}

#[test]
fn a_refused_menu_row_is_dimmed_and_picking_it_says_why() {
    let mut view = backpack_view();
    let mut jumpsuit = item(7, "Jumpsuit", 1);
    jumpsuit.wear = vec![EquipSlot::Jumpsuit];
    view.panes[0].rows.push(jumpsuit);
    let mut screen = InventoryScreen::new();
    let row = Spot::Pane {
        container: 100,
        row: Some(2),
    };
    let at = centre(Layout::new(&view, WIN).rect_of(row).unwrap());
    screen.handle(InvInput::Click { at, right: true }, &cx(&view, &refuse));
    let Some(Popup::Menu(menu)) = &screen.popup else {
        panic!("a right click opens the item menu");
    };
    assert_eq!(menu.at, at, "at the click");
    assert_eq!(menu.rows[0].refused, Some(Refusal::SlotTaken));
    assert!(matches!(menu.element(), UiElement::Menu { dimmed, .. } if dimmed[0]));
    let effect = screen.handle(InvInput::Popup(PopupHit::Row(0)), &cx(&view, &refuse));
    assert_eq!(effect, InvEffect::None);
    assert_eq!(screen.popup, None);
    assert_eq!(
        screen.refusal.as_deref(),
        Some("Something is already there")
    );
}

#[test]
fn menu_rows_drop_open_close_and_swap() {
    let view = backpack_view();
    let mut screen = InventoryScreen::new();
    let pick = |screen: &mut InventoryScreen, item_row: usize, label: &str| {
        let spot = Spot::Pane {
            container: 100,
            row: Some(item_row),
        };
        click(screen, &view, spot, true);
        let Some(Popup::Menu(menu)) = &screen.popup else {
            panic!("menu");
        };
        let row = menu.labels().iter().position(|l| *l == label).unwrap();
        screen.handle(InvInput::Popup(PopupHit::Row(row)), &cx(&view, &allow))
    };
    assert_eq!(
        pick(&mut screen, 1, "Drop"),
        InvEffect::Enqueue(PlayerCommand::Drop {
            item: 102,
            count: u16::MAX
        })
    );
    assert_eq!(pick(&mut screen, 0, "Open"), InvEffect::None);
    assert_eq!(screen.open.opened, vec![101]);
    assert_eq!(
        pick(&mut screen, 1, "Swap hands"),
        InvEffect::Enqueue(PlayerCommand::SwapHands)
    );
    assert_eq!(pick(&mut screen, 1, "Drop some..."), InvEffect::None);
    assert!(matches!(
        screen.popup,
        Some(Popup::Prompt { item: 102, .. })
    ));
    // The prompt starts at the whole stack; one less, then OK.
    screen.handle(
        InvInput::Key(crate::render::StarstrataInput::Left),
        &cx(&view, &allow),
    );
    assert_eq!(
        screen.handle(
            InvInput::Key(crate::render::StarstrataInput::Confirm),
            &cx(&view, &allow)
        ),
        InvEffect::Enqueue(PlayerCommand::Drop {
            item: 102,
            count: 4
        })
    );
}

#[test]
fn closing_a_worn_container_hides_its_pane_until_opened() {
    let view = backpack_view();
    let mut screen = InventoryScreen::new();
    let back = Spot::Slot(EquipSlot::Back);
    click(&mut screen, &view, back, true);
    let Some(Popup::Menu(menu)) = &screen.popup else {
        panic!("menu");
    };
    let close = menu.labels().iter().position(|l| *l == "Close").unwrap();
    screen.handle(InvInput::Popup(PopupHit::Row(close)), &cx(&view, &allow));
    assert_eq!(screen.open.closed, vec![100]);
    assert!(screen.open.opened.is_empty());
}

#[test]
fn a_click_off_the_popup_closes_only_the_popup() {
    let view = backpack_view();
    let mut screen = InventoryScreen::new();
    click(&mut screen, &view, Spot::Slot(EquipSlot::Back), true);
    assert!(screen.popup.is_some());
    let effect = screen.handle(InvInput::Popup(PopupHit::Outside), &cx(&view, &allow));
    assert_eq!(effect, InvEffect::None);
    assert_eq!(screen.popup, None);
}

#[test]
fn a_right_click_on_an_empty_slot_opens_nothing() {
    let view = empty_view();
    let mut screen = InventoryScreen::new();
    click(&mut screen, &view, Spot::Slot(EquipSlot::Head), true);
    assert_eq!(screen.popup, None);
}

#[test]
fn every_refusal_has_words_and_needs_names_the_slot() {
    use crate::game::equipment::Refusal as R;
    let all = [
        R::NoEquipment,
        R::NoSuchItem,
        R::ZeroCount,
        R::AlreadyThere,
        R::SlotTaken,
        R::DoesNotFit,
        R::Needs(EquipSlot::Jumpsuit),
        R::NotAContainer,
        R::TooBig,
        R::NotAllowed,
        R::Full,
        R::IntoItself,
        R::NoRoom,
        R::TooHeavy,
        R::NoPlace,
        R::NotEnough,
    ];
    let name = |_: EquipSlot| "Jumpsuit".to_string();
    let mut texts: Vec<String> = all.iter().map(|r| refusal_text(*r, name)).collect();
    assert_eq!(texts[6], "You need to wear something in Jumpsuit first");
    assert_eq!(
        refusal_text(R::TooHeavy, name),
        "That would be too heavy to carry"
    );
    texts.sort();
    texts.dedup();
    assert_eq!(texts.len(), all.len(), "each refusal reads differently");
}

#[test]
fn the_info_line_shows_mass_and_volume_of_the_hovered_item() {
    let view = backpack_view();
    let mut screen = InventoryScreen::new();
    let at = centre(
        Layout::new(&view, WIN)
            .rect_of(Spot::Pane {
                container: 100,
                row: Some(1),
            })
            .unwrap(),
    );
    screen.point(at, &cx(&view, &allow));
    assert_eq!(screen.info_line(&view), "Ration x5 - small, 1.0 kg, 0.5 L");
    let at = centre(
        Layout::new(&view, WIN)
            .rect_of(Spot::Slot(EquipSlot::Back))
            .unwrap(),
    );
    screen.point(at, &cx(&view, &allow));
    assert_eq!(
        screen.info_line(&view),
        "Backpack - small, 1.0 kg, 0.5 L, holds 0.0/25.0 L"
    );
}

#[test]
fn an_item_with_a_picture_shows_its_icon_in_its_slot_and_pane_row() {
    let mut view = backpack_view();
    view.slots
        .iter_mut()
        .find(|b| b.slot == EquipSlot::Back)
        .and_then(|b| b.item.as_mut())
        .unwrap()
        .sprite = Some(7);
    view.panes[0].rows[1].sprite = Some(9);
    let elements = InventoryScreen::new().elements(&view, WIN);
    let icons: Vec<(i32, i32, u32, u32)> = elements
        .iter()
        .filter_map(|e| match e {
            UiElement::Sprite {
                x, y, size, sprite, ..
            } => Some((*x, *y, *size, *sprite)),
            _ => None,
        })
        .collect();
    let layout = Layout::new(&view, WIN);
    let back = layout.rect_of(Spot::Slot(EquipSlot::Back)).unwrap();
    let row = layout
        .rect_of(Spot::Pane {
            container: 100,
            row: Some(1),
        })
        .unwrap();
    let inside = |r: Rect, (x, y, s, _): (i32, i32, u32, u32)| {
        x >= r.x && y >= r.y && x + s as i32 <= r.right() && y + s as i32 <= r.bottom()
    };
    let slot_icon = icons.iter().find(|i| i.3 == 7).copied().unwrap();
    assert!(
        inside(back, slot_icon),
        "in the Back box: {slot_icon:?} {back:?}"
    );
    let row_icon = icons.iter().find(|i| i.3 == 9).copied().unwrap();
    assert!(inside(row, row_icon), "in its row: {row_icon:?} {row:?}");
    // Items without a picture show none.
    assert_eq!(icons.len(), 2);
}

#[test]
fn the_info_line_says_what_armour_covers() {
    let defs = crate::game::Defs::builtin();
    let vest = ItemInfo {
        armor: super::super::view::armor_words(defs, 8),
        ..item(8, "Armour Vest", 1)
    };
    assert_eq!(
        vest.info_line(),
        "Armour Vest - small, 1.0 kg, 0.5 L, armour (chest): brute 50%, burn 30%"
    );
    assert_eq!(super::super::view::armor_words(defs, 1), "");
}
