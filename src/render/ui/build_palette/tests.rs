//! Tests of the palette's layout: every tab and thing is a button of its
//! own, on the window, whatever the screen's size.

use super::*;

fn view(rows: usize) -> PaletteView {
    PaletteView {
        tabs: ["Walls and floors", "Doors and power", "Orders"]
            .map(String::from)
            .to_vec(),
        tab: 1,
        rows: (0..rows)
            .map(|i| (format!("Thing {i}"), "1 Steel Sheet".into()))
            .collect(),
        icons: vec![Some(1); rows],
        selected: 0,
        most_rows: rows,
        ..PaletteView::default()
    }
}

/// As [`view`], with fourteen colours, the third chosen.
fn painted(rows: usize) -> PaletteView {
    PaletteView {
        swatches: (0..14).map(|i| (format!("Dye {i}"), (i, 0, 0))).collect(),
        swatch: 2,
        most_rows: rows + SWATCH_ROOM,
        ..view(rows)
    }
}

#[test]
fn every_colour_is_a_square_of_its_own_over_the_things() {
    for win in [(2176, 1224), (1280, 720), (1000, 600)] {
        for rows in [1, 14] {
            let v = painted(rows);
            let at = layout(&v, win);
            assert_eq!(at.swatches.len(), 14);
            for (i, r) in at.swatches.iter().enumerate() {
                let hit = palette_hit(&v, win, r.centre());
                assert_eq!(hit, PaletteHit::Swatch(i), "{win:?}");
                assert!(r.w >= 20 && r.right() <= at.window.right());
            }
            for (i, r) in at.rows.iter().enumerate() {
                assert_eq!(palette_hit(&v, win, r.centre()), PaletteHit::Row(i));
                assert!(r.y >= at.swatch_name.bottom() && r.bottom() <= at.hint.y);
            }
        }
    }
}

#[test]
fn the_pictures_are_in_the_chosen_colour_and_a_pointed_one_is_named() {
    let (v, win) = (painted(2), (1280, 720));
    let named = |cursor| {
        let drawn = palette_elements(&v, win, cursor);
        let icons = drawn.iter().filter_map(|e| match e {
            UiElement::Sprite { tint, .. } => Some(*tint),
            _ => None,
        });
        assert!(icons.into_iter().all(|t| t == Some((2, 0, 0))));
        let mut words = drawn.iter().filter_map(|e| e.text());
        let said = words.find(|t| t.starts_with("Colour"));
        said.map(String::from).unwrap()
    };
    assert_eq!(named(None), "Colour: Dye 2");
    let fifth = layout(&v, win).swatches[5].centre();
    assert_eq!(named(Some(fifth)), "Colour: Dye 5");
}

#[test]
fn every_tab_and_thing_is_clicked_where_it_is_drawn() {
    for win in [(2176, 1224), (1280, 720), (1000, 600)] {
        for rows in [1, 7, 18] {
            let v = view(rows);
            let at = layout(&v, win);
            let hit = |r: &Rect| palette_hit(&v, win, r.centre());
            for (i, r) in at.tabs.iter().enumerate() {
                assert_eq!(hit(r), PaletteHit::Tab(i), "{win:?}");
            }
            for (i, r) in at.rows.iter().enumerate() {
                assert_eq!(hit(r), PaletteHit::Row(i), "{win:?} {rows}");
                assert!(r.bottom() <= at.hint.y, "{win:?} {rows}");
            }
            assert_eq!(hit(&at.previous), PaletteHit::Previous);
            assert_eq!(hit(&at.next), PaletteHit::Next);
            let bottom = at.window.bottom();
            assert!(at.window.x >= 0 && at.window.y >= 0 && bottom <= win.1 as i32);
        }
    }
    assert_eq!(
        palette_hit(&view(3), (1280, 720), (2, 2)),
        PaletteHit::Outside
    );
}

#[test]
fn the_window_keeps_its_size_from_tab_to_tab() {
    let win = (1280, 720);
    let few = PaletteView {
        most_rows: 18,
        ..view(2)
    };
    assert_eq!(layout(&few, win).window, layout(&view(18), win).window);
}

#[test]
fn each_thing_says_its_name_and_cost() {
    let drawn = palette_elements(&view(2), (1280, 720), None);
    let texts: Vec<_> = drawn.iter().filter_map(|e| e.text()).collect();
    for want in ["BUILD", "Doors and power", "Thing 1", "1 Steel Sheet"] {
        assert!(texts.contains(&want), "{want} in {texts:?}");
    }
}
