//! Where the panel sits: by default just above the tab, anywhere once
//! dragged (moving it moves everything alike), never fully off screen; and
//! its collapse button.

use super::super::layout::{KEEP_ON_SCREEN, MARGIN};
use super::super::tab::TAB_GAP;
use super::super::*;
use super::support::*;
use crate::game::equipment::EquipSlot;
use crate::render::ui::Rect;

#[test]
fn by_default_the_panel_sits_just_above_the_tab_at_the_left() {
    let view = backpack_view();
    let layout = Layout::new(&view, WIN);
    let tab = tab_rect(WIN);
    assert_eq!(layout.panel.x, MARGIN);
    assert_eq!(layout.panel.bottom(), tab.y - TAB_GAP);
    assert!(layout.panel.y >= 0);
}

#[test]
fn the_tab_sits_at_the_bottom_left_of_the_window() {
    let tab = tab_rect(WIN);
    assert_eq!(tab.x, MARGIN);
    assert!(tab.bottom() <= WIN.1 as i32);
    assert!(tab.bottom() > WIN.1 as i32 - 20);
}

#[test]
fn moving_the_panel_moves_every_part_by_the_same_amount() {
    let view = backpack_view();
    let a = Layout::at(&view, WIN, (24, 24));
    let b = Layout::at(&view, WIN, (324, 124));
    assert_eq!((a.panel.w, a.panel.h), (b.panel.w, b.panel.h));
    let shift = |r: Rect| (r.x + 300, r.y + 100);
    let head = Spot::Slot(EquipSlot::Head);
    let row = Spot::Pane {
        container: 100,
        row: Some(1),
    };
    for spot in [head, row] {
        let (ra, rb) = (a.rect_of(spot).unwrap(), b.rect_of(spot).unwrap());
        assert_eq!(shift(ra), (rb.x, rb.y), "{spot:?}");
    }
    assert_eq!(shift(a.collapse), (b.collapse.x, b.collapse.y));
}

#[test]
fn the_title_bar_drags_but_its_collapse_button_does_not() {
    let view = empty_view();
    let layout = Layout::new(&view, WIN);
    let bar = layout.title_bar;
    assert!(layout.on_title_bar(bar.x + 5, bar.y + 5));
    let (cx, cy) = centre(layout.collapse);
    assert!(!layout.on_title_bar(cx, cy));
    let head = layout.rect_of(Spot::Slot(EquipSlot::Head)).unwrap();
    assert!(!layout.on_title_bar(head.x + 2, head.y + 2));
}

#[test]
fn a_dragged_panel_keeps_part_of_its_title_bar_on_screen() {
    let w = 900;
    assert_eq!(
        clamp_origin((-5000, -50), w, WIN),
        (KEEP_ON_SCREEN - 900, 0)
    );
    let (x, y) = clamp_origin((5000, 5000), w, WIN);
    assert_eq!(x, WIN.0 as i32 - KEEP_ON_SCREEN);
    assert!(y < WIN.1 as i32 - 20);
    assert_eq!(clamp_origin((100, 200), w, WIN), (100, 200));
}

#[test]
fn the_collapse_button_closes_the_panel_and_the_screen_keeps_its_spot() {
    let view = empty_view();
    let mut screen = InventoryScreen::new();
    screen.origin = Some((200, 50));
    let layout = screen.layout(&view, WIN);
    assert_eq!((layout.panel.x, layout.panel.y), (200, 50));
    let at = centre(layout.collapse);
    let effect = screen.handle(InvInput::Click { at, right: false }, &cx(&view, &allow));
    assert_eq!(effect, InvEffect::Close);
}

#[test]
fn clicks_land_on_the_moved_panel() {
    let view = empty_view();
    let mut screen = InventoryScreen::new();
    screen.origin = Some((300, 40));
    let r = screen
        .layout(&view, WIN)
        .rect_of(Spot::Slot(EquipSlot::Head))
        .unwrap();
    screen.point(centre(r), &cx(&view, &allow));
    assert_eq!(screen.hover, Some(Spot::Slot(EquipSlot::Head)));
}
