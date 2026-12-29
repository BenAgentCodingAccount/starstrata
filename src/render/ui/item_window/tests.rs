use super::*;
use crate::game::GameEngine;

const WIN: (u32, u32) = (1280, 720);
const BUTTONS: [ItemButton; 4] = [
    ("Pick up", true),
    ("Put on", true),
    ("Carry it to...", true),
    ("Leave alone", true),
];

fn sheet(kind: u16) -> ItemSheet {
    let defs = Defs::builtin();
    ItemSheet::new(defs, &ItemIcons::of(defs), kind, None, None)
}

/// The value of the line `label` of `sheet`'s block `title`.
fn value<'a>(sheet: &'a ItemSheet, title: &str, label: &str) -> &'a str {
    let block = sheet.blocks.iter().find(|b| b.title == title).unwrap();
    &block.facts.iter().find(|f| f.label == label).unwrap().value
}

#[test]
fn every_item_fits_the_smallest_window_whole() {
    for def in &Defs::builtin().items {
        let mut sheet = sheet(def.id);
        sheet.beside = Some("Beside something".into());
        let layout = Layout::new(&sheet, &BUTTONS, WIN);
        assert!(layout.panel.y >= 0, "{}: {:?}", def.name, layout.panel);
        let words = layout.about.len() as i32 + sheet.basics.len() as i32;
        assert!(
            LINE_H * (words + 1) + 4 <= layout.picture.h as i32,
            "{}",
            def.name
        );
        for block in &sheet.blocks {
            for f in block.facts.iter().filter(|f| !f.label.is_empty()) {
                let both = [&*f.label, &*f.value];
                let wide: i32 = (both.iter())
                    .map(|t| widgets::text_width(t, theme::SMALL))
                    .sum();
                assert!(wide + 40 < COLUMN_W, "{}: {both:?}", def.name);
            }
        }
    }
}

#[test]
fn aside_it_leaves_the_middle_of_the_screen_clear() {
    let mut cut = 0;
    for def in &Defs::builtin().items {
        let sheet = ItemSheet {
            aside: true,
            beside: Some("Beside something".into()),
            ..sheet(def.id)
        };
        let layout = Layout::new(&sheet, &BUTTONS, WIN);
        let panel = layout.panel;
        assert!(panel.x > WIN.0 as i32 / 2 + 80, "{}", def.name);
        assert!(panel.y >= 0 && panel.bottom() <= WIN.1 as i32, "{panel:?}");
        let inside = |r: &Rect| r.x >= panel.x && r.right() <= panel.right();
        assert!(layout.buttons.iter().all(inside), "{}", def.name);
        for basic in &sheet.basics {
            let words = widgets::text_width(basic, theme::SMALL);
            assert!(words < COLUMN_W - ASIDE_BOX - SPACE, "{}", def.name);
        }
        let last = layout.blocks.last().map(|b| b.1.len());
        cut += usize::from(last == Some(1));
        assert!(!layout.blocks.is_empty() || sheet.blocks.is_empty());
    }
    assert!((1..30).contains(&cut), "only the longest: {cut}");
}

#[test]
fn a_gun_shows_its_shot_and_food_its_feeding() {
    let gun = sheet(85);
    assert_eq!(value(&gun, "Gun", "Damage"), "20 brute");
    assert_eq!(value(&gun, "Gun", "Loads"), "Pistol Magazine");
    assert_eq!(value(&gun, "Gun", "Range"), "30 tiles");
    let soup = sheet(128);
    assert_eq!(value(&soup, "Food", "Holds off hunger for"), "11 min 40 s");
    assert!(soup.blocks.iter().all(|b| b.title != "Gun"));
}

#[test]
fn armour_is_better_than_none_and_no_different_from_the_same() {
    let defs = Defs::builtin();
    let mut engine = GameEngine::new_with_test_room();
    let vest = engine.spawn_with_id((defs.new_item(8, 1),));
    let vest = engine.item_view(engine.persist_id(vest).unwrap()).unwrap();
    let suit = engine.spawn_with_id((defs.new_item(27, 1),));
    let suit = engine.item_view(engine.persist_id(suit).unwrap()).unwrap();
    let with = |kind, has: &ItemView| {
        let how = "worn by Mara".to_string();
        ItemSheet::new(
            defs,
            &ItemIcons::default(),
            kind,
            None,
            Some(Beside { how, has }),
        )
    };
    let same = with(8, &vest);
    assert_eq!(value(&same, "Armour", "Takes off brute damage"), "50%");
    let better = with(8, &suit);
    let said = value(&better, "Armour", "Takes off brute damage");
    assert_eq!(said, "50%  +50%");
    let worse = with(27, &vest);
    let said = value(&worse, "Armour", "Takes off brute damage");
    assert_eq!(said, "none  -50%");
}

#[test]
fn a_click_finds_the_buttons_and_the_way_out() {
    let sheet = sheet(1);
    let layout = Layout::new(&sheet, &BUTTONS, WIN);
    let hit = |at| item_hit(&sheet, &BUTTONS, WIN, at);
    assert_eq!(hit(layout.buttons[2].centre()), ItemHit::Button(2));
    assert_eq!(hit(layout.picture.centre()), ItemHit::Panel);
    let close = widgets::close_button(layout.panel).centre();
    assert_eq!(hit(close), ItemHit::Close);
    assert_eq!(hit((1, 1)), ItemHit::Outside);
}
