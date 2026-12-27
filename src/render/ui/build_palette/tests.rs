//! Tests of the build window's layout: everything on it is clicked where it
//! is drawn, whatever the screen's size.

use super::*;

/// Menus never have less room than the last (`ui_scale::LEAST_ROOM`).
const WINS: [(u32, u32); 3] = [(2560, 1369), (1920, 1010), (1280, 720)];

fn view(groups: &[usize]) -> PaletteView {
    let card = |i| Card {
        name: format!("Thing {i}"),
        line: "1 Steel Sheet".into(),
        icon: Some(1),
    };
    let names = ["Structure", "Power & Light", "Orders"];
    PaletteView {
        tabs: names.map(|n| (n.to_string(), true)).to_vec(),
        tab: Some(1),
        groups: groups.iter().map(|&n| ("Group".into(), n)).collect(),
        cards: (0..groups.iter().sum()).map(card).collect(),
        detail: Some(Detail {
            name: "Thing 0".into(),
            icon: Some(1),
            about: "Does a thing, and says so at some length for the wrapping.".into(),
            needs: vec![("Steel Sheet".into(), 1, 2)],
            parts: [141, 146]
                .map(|item| PartRow {
                    item,
                    ..PartRow::default()
                })
                .into(),
            facts: vec![("Goes on".into(), "Floor".into())],
            hint: "Click".into(),
        }),
        ..PaletteView::default()
    }
}

#[test]
fn everything_is_clicked_where_it_is_drawn() {
    for (win, beside) in WINS.into_iter().flat_map(|w| [(w, false), (w, true)]) {
        let v = PaletteView {
            beside,
            search: "a".into(),
            swatches: (0..14).map(|i| (format!("Dye {i}"), (i, 0, 0))).collect(),
            ..view(&[2, 7])
        };
        let at = layout(&v, win);
        let hit = |r: &Rect| palette_hit(&v, win, r.centre());
        for (i, r) in at.tabs.iter().enumerate() {
            assert_eq!(hit(r), PaletteHit::Tab(i), "{win:?}");
        }
        for (i, r) in at.cards.iter().enumerate() {
            assert_eq!(hit(r), PaletteHit::Card(i), "{win:?}");
            assert!(r.bottom() <= at.window.bottom() && r.right() < at.detail.x);
        }
        for (i, r) in at.swatches.iter().enumerate() {
            assert_eq!(hit(r), PaletteHit::Swatch(i), "{win:?}");
        }
        for (i, r) in part_rows(at.detail, v.detail.as_ref().unwrap())
            .iter()
            .enumerate()
        {
            assert_eq!(hit(r), PaletteHit::Part(i), "{win:?}");
        }
        assert_eq!(hit(&at.clear), PaletteHit::Clear);
        assert_eq!(hit(&at.detail), PaletteHit::Panel);
        let search = (at.search.x + 5, at.search.y + 5);
        assert_eq!(palette_hit(&v, win, search), PaletteHit::Search);
        assert_eq!(palette_hit(&v, win, (1, 1)), PaletteHit::Outside);
    }
}

#[test]
fn beside_someone_it_leaves_them_and_the_tile_in_front_in_view() {
    for win in WINS {
        let v = PaletteView {
            beside: true,
            ..view(&[4])
        };
        // They stand four fifths across, tiles 64 pixels wide.
        let tile_in_front = win.0 as i32 * 4 / 5 - 96;
        assert!(layout(&v, win).window.right() <= tile_in_front, "{win:?}");
    }
}

#[test]
fn the_arrows_go_to_the_card_beside_and_the_nearest_in_the_next_line() {
    let win = (1280, 720);
    let step = |selected, by| {
        let v = PaletteView {
            selected,
            ..view(&[2, 7])
        };
        palette_step(&v, win, by)
    };
    // Three to a line: 0 1 | 2 3 4 | 5 6 7 | 8
    assert_eq!(step(0, (1, 0)), Some(1));
    assert_eq!(step(1, (0, 1)), Some(3));
    assert_eq!(step(4, (0, -1)), Some(1), "none right above");
    assert_eq!(step(7, (0, 1)), Some(8));
    assert_eq!(step(8, (0, 1)), None);
    assert_eq!((step(0, (-1, 0)), step(8, (1, 0))), (None, None));
}

#[test]
fn what_there_is_too_little_of_stands_out() {
    let drawn = palette_elements(&view(&[1]), (1280, 720), None);
    let warns = drawn.iter().filter_map(|e| match e {
        UiElement::Label { color, text, .. } if *color == theme::WARN => Some(text.to_string()),
        _ => None,
    });
    assert_eq!(warns.collect::<Vec<_>>(), ["2 Steel Sheet", "have 1"]);
}
