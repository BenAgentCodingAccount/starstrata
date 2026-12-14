//! The keyboard: the cursor's moves, Enter as a left click, M as a right
//! click, X, number keys and closing.

use super::super::paperdoll::neighbour;
use super::super::*;
use super::support::*;
use crate::game::equipment::{EquipSlot, Hand, ItemPlace};
use crate::game::world::PlayerCommand;
use crate::render::StarstrataInput as I;

fn press(screen: &mut InventoryScreen, view: &InventoryView, key: I) -> InvEffect {
    screen.handle(InvInput::Key(key), &cx(view, &allow))
}

#[test]
fn arrows_walk_the_paperdoll_like_a_body() {
    use EquipSlot as S;
    assert_eq!(neighbour(S::Jumpsuit, (0, -1)), Some(S::Neck));
    assert_eq!(neighbour(S::Neck, (0, -1)), Some(S::Head));
    assert_eq!(neighbour(S::Head, (0, -1)), None);
    assert_eq!(neighbour(S::Jumpsuit, (0, 1)), Some(S::Belt));
    assert_eq!(neighbour(S::Belt, (0, 1)), Some(S::Shoes));
    assert_eq!(neighbour(S::Jumpsuit, (-1, 0)), Some(S::OuterSuit));
    assert_eq!(neighbour(S::OuterSuit, (-1, 0)), Some(S::RightHand));
    assert_eq!(neighbour(S::SuitStorage, (1, 0)), Some(S::LeftHand));
    assert_eq!(neighbour(S::Head, (-1, 0)), Some(S::Glasses));
    // Off a row with a gap the nearest box across it is taken.
    assert_eq!(neighbour(S::Shoes, (1, 0)), Some(S::Legcuffs));
}

#[test]
fn the_cursor_crosses_into_the_panes_and_back() {
    let view = backpack_view();
    let mut screen = InventoryScreen::new();
    assert_eq!(screen.cursor, Spot::Slot(EquipSlot::LeftHand));
    press(&mut screen, &view, I::Right);
    let header = Spot::Pane {
        container: 100,
        row: None,
    };
    assert_eq!(screen.cursor, header);
    press(&mut screen, &view, I::Down);
    press(&mut screen, &view, I::FaceDown);
    assert_eq!(
        screen.cursor,
        Spot::Pane {
            container: 100,
            row: Some(1)
        },
        "terminal arrows (turns) move it too"
    );
    press(&mut screen, &view, I::Down);
    assert_eq!(screen.cursor, header, "wraps to the first header");
    press(&mut screen, &view, I::Left);
    assert_eq!(screen.cursor, Spot::Slot(EquipSlot::LeftHand));
}

#[test]
fn enter_is_a_left_click_on_the_cursor() {
    let mut view = backpack_view();
    view.active = Hand::Right;
    let mut screen = InventoryScreen::new();
    screen.cursor = Spot::Slot(EquipSlot::Back);
    assert_eq!(
        press(&mut screen, &view, I::Confirm),
        InvEffect::Enqueue(PlayerCommand::MoveItem {
            item: 100,
            count: u16::MAX,
            to: ItemPlace::Hand(Hand::Right)
        })
    );
}

#[test]
fn m_opens_the_item_menu_which_takes_arrows_and_enter() {
    let view = backpack_view();
    let mut screen = InventoryScreen::new();
    screen.cursor = Spot::Pane {
        container: 100,
        row: Some(1),
    };
    press(&mut screen, &view, I::ItemMenu);
    let Some(Popup::Menu(menu)) = &screen.popup else {
        panic!("M opens the menu");
    };
    let drop = menu.labels().iter().position(|l| *l == "Drop").unwrap();
    for _ in 0..drop {
        press(&mut screen, &view, I::Down);
    }
    assert_eq!(
        press(&mut screen, &view, I::Confirm),
        InvEffect::Enqueue(PlayerCommand::Drop {
            item: 102,
            count: u16::MAX
        })
    );
    assert_eq!(screen.popup, None);
    // Esc closes a menu, then the screen.
    press(&mut screen, &view, I::ItemMenu);
    assert_eq!(press(&mut screen, &view, I::Back), InvEffect::None);
    assert_eq!(press(&mut screen, &view, I::Back), InvEffect::Close);
}

#[test]
fn x_swaps_hands_and_i_closes() {
    let view = empty_view();
    let mut screen = InventoryScreen::new();
    assert_eq!(
        press(&mut screen, &view, I::SwapHands),
        InvEffect::Enqueue(PlayerCommand::SwapHands)
    );
    assert_eq!(
        press(&mut screen, &view, I::ToggleInventory),
        InvEffect::Close
    );
}

#[test]
fn number_keys_select_rows_of_the_pane() {
    let view = backpack_view();
    let mut screen = InventoryScreen::new();
    press(&mut screen, &view, I::SlotKey(1));
    assert_eq!(
        screen.cursor,
        Spot::Pane {
            container: 100,
            row: Some(1)
        }
    );
    press(&mut screen, &view, I::Drop(0));
    assert_eq!(
        screen.cursor,
        Spot::Pane {
            container: 100,
            row: Some(0)
        },
        "terminal digits too"
    );
    press(&mut screen, &view, I::SlotKey(7));
    assert_eq!(
        screen.cursor,
        Spot::Pane {
            container: 100,
            row: Some(0)
        },
        "no such row: it stays"
    );
}

#[test]
fn the_cursor_stays_on_something_that_exists() {
    let mut view = backpack_view();
    let mut screen = InventoryScreen::new();
    screen.cursor = Spot::Pane {
        container: 100,
        row: Some(1),
    };
    view.panes[0].rows.pop();
    press(&mut screen, &view, I::Skip);
    assert_eq!(
        screen.cursor,
        Spot::Pane {
            container: 100,
            row: Some(0)
        }
    );
    view.panes.clear();
    press(&mut screen, &view, I::Skip);
    assert_eq!(screen.cursor, Spot::Slot(EquipSlot::LeftHand));
}

#[test]
fn the_terminal_text_marks_the_cursor_and_the_active_hand() {
    let mut view = backpack_view();
    wear(&mut view, EquipSlot::LeftHand, item(7, "Wrench", 1));
    view.slots[EquipSlot::Belt.index()].needs = Some(EquipSlot::Jumpsuit);
    let screen = InventoryScreen::new();
    let lines = screen.text_lines(&view);
    assert!(
        lines.contains(&"> LeftHand*: Wrench".to_string()),
        "{lines:?}"
    );
    assert!(lines.contains(&"  Belt: - (needs Jumpsuit)".to_string()));
    assert!(lines.contains(&"  [Backpack 0.0/25.0 L]".to_string()));
    assert!(lines.contains(&"    2. Ration x5".to_string()));
}
