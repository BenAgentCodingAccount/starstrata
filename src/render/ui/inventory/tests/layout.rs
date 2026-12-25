//! Layout and hit tests: a pixel lands on the slot or row drawn there.

use super::super::paperdoll::{self, DOLL};
use super::super::*;
use super::support::*;
use crate::game::equipment::EquipSlot;
use crate::render::ui::UiElement;

#[test]
fn every_slot_has_its_own_cell_inside_the_grid() {
    let mut cells: Vec<(u8, u8)> = DOLL.iter().map(|&(_, c, r)| (c, r)).collect();
    cells.sort();
    cells.dedup();
    assert_eq!(cells.len(), 19, "19 slots, no two on one cell");
    for slot in EquipSlot::ALL {
        let (c, r) = paperdoll::cell(slot);
        assert!(c < paperdoll::COLS && r < paperdoll::ROWS, "{slot:?}");
    }
}

#[test]
fn a_click_inside_each_slot_box_finds_that_slot() {
    let view = empty_view();
    let layout = Layout::new(&view, WIN);
    for slot in EquipSlot::ALL {
        let r = layout.rect_of(Spot::Slot(slot)).unwrap();
        assert_eq!(layout.spot_at(r.x, r.y), Some(Spot::Slot(slot)));
        let (x, y) = centre(r);
        assert_eq!(layout.spot_at(x, y), Some(Spot::Slot(slot)));
        assert_eq!(
            layout.spot_at(r.right() - 1, r.bottom() - 1),
            Some(Spot::Slot(slot))
        );
    }
}

#[test]
fn the_gap_between_boxes_is_no_slot() {
    let view = empty_view();
    let layout = Layout::new(&view, WIN);
    let head = layout.rect_of(Spot::Slot(EquipSlot::Head)).unwrap();
    assert_eq!(layout.spot_at(head.right() + 1, head.y + 5), None);
}

#[test]
fn the_body_reads_top_to_bottom_with_the_right_hand_on_the_left() {
    let view = empty_view();
    let layout = Layout::new(&view, WIN);
    let at = |slot| layout.rect_of(Spot::Slot(slot)).unwrap();
    assert!(at(EquipSlot::Head).y < at(EquipSlot::Jumpsuit).y);
    assert!(at(EquipSlot::Jumpsuit).y < at(EquipSlot::Shoes).y);
    assert!(at(EquipSlot::RightHand).x < at(EquipSlot::Jumpsuit).x);
    assert!(at(EquipSlot::Jumpsuit).x < at(EquipSlot::LeftHand).x);
    assert_eq!(at(EquipSlot::RightHand).y, at(EquipSlot::LeftHand).y);
}

#[test]
fn pane_rows_and_header_are_hit_and_the_panes_sit_right_of_the_doll() {
    let view = backpack_view();
    let layout = Layout::new(&view, WIN);
    let pane = &layout.panes[0];
    let doll_right = layout
        .rect_of(Spot::Slot(EquipSlot::LeftHand))
        .unwrap()
        .right();
    assert!(pane.rect.x > doll_right);
    let (x, y) = centre(pane.header);
    assert_eq!(
        layout.spot_at(x, y),
        Some(Spot::Pane {
            container: 100,
            row: None
        })
    );
    let (x, y) = centre(pane.rows[1]);
    assert_eq!(
        layout.spot_at(x, y),
        Some(Spot::Pane {
            container: 100,
            row: Some(1)
        })
    );
    assert!(layout.panel.contains(pane.rect.right() - 1, pane.rect.y));
}

#[test]
fn panes_wrap_into_a_new_column_at_the_bottom() {
    let mut view = empty_view();
    for i in 0..6 {
        let c = container(200 + i, "Box", 3000);
        let rows = (0..8)
            .map(|n| item(300 + i * 10 + n, "Ration", 1))
            .collect();
        open_pane(&mut view, &c, rows);
    }
    let layout = Layout::new(&view, (1280, 600));
    let xs: Vec<i32> = layout.panes.iter().map(|p| p.rect.x).collect();
    assert!(xs.windows(2).any(|w| w[1] > w[0]), "a second column");
    assert!(layout.panes.iter().all(|p| p.rect.bottom() <= 600));
}

#[test]
fn in_a_large_window_panes_stand_side_by_side_and_it_stays_low() {
    let mut view = empty_view();
    for i in 0..4 {
        let c = container(200 + i, "Box", 3000);
        let rows = (0..8)
            .map(|n| item(300 + i * 10 + n, "Ration", 1))
            .collect();
        open_pane(&mut view, &c, rows);
    }
    let with = |win| Layout::new(&view, win);
    let (large, none) = (with((2560, 1369)), {
        let panes = Vec::new();
        Layout::new(
            &InventoryView {
                panes,
                ..view.clone()
            },
            (2560, 1369),
        )
    });
    assert_eq!(large.panel.h, none.panel.h);
    let right = large.panes.iter().map(|p| p.rect.right()).max().unwrap();
    assert!(right < large.panel.right() && right < 2560 - 490);
}

#[test]
fn the_elements_draw_names_items_and_the_active_hand() {
    let mut view = backpack_view();
    wear(&mut view, EquipSlot::LeftHand, item(7, "Wrench", 1));
    view.slots[EquipSlot::Belt.index()].needs = Some(EquipSlot::Jumpsuit);
    let screen = InventoryScreen::new();
    let texts: Vec<String> = screen
        .elements(&view, WIN)
        .iter()
        .filter_map(|e| e.text().map(str::to_string))
        .collect();
    assert!(texts.contains(&"LeftHand (active)".to_string()));
    assert!(texts.contains(&"Wrench".to_string()));
    assert!(texts.contains(&"Backpack 0.0/25.0 L".to_string()));
    assert!(
        texts.contains(&"+ Box".to_string()),
        "containers are marked"
    );
    assert!(texts.contains(&"Ration x5".to_string()));
    assert!(texts.iter().any(|t| t.starts_with("Carried 5.0 kg")));
}

#[test]
fn the_mass_bar_marks_both_limits_and_fills_to_the_mass() {
    let view = empty_view();
    let layout = Layout::new(&view, WIN);
    let screen = InventoryScreen::new();
    let bar = layout.bar;
    let panels: Vec<(i32, u32)> = screen
        .elements(&view, WIN)
        .into_iter()
        .filter_map(|e| match e {
            UiElement::Panel { x, w, y, .. }
                if y as i32 >= bar.y - 3 && (y as i32) < bar.bottom() =>
            {
                Some((x, w))
            }
            UiElement::Frame { rect, .. } if rect.y == bar.y => Some((rect.x, rect.w)),
            _ => None,
        })
        .collect();
    // 5 kg of a 50 kg limit fills a tenth; the soft mark is at 20/50.
    assert!(panels.contains(&(bar.x, bar.w / 10)), "{panels:?}");
    assert!(panels.contains(&(bar.x + (bar.w * 2 / 5) as i32, 2)));
    assert!(panels.contains(&(bar.x + bar.w as i32 - 2, 2)));
}
