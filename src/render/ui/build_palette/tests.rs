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
    }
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
    for want in ["Build", "Doors and power", "Thing 1", "1 Steel Sheet"] {
        assert!(texts.contains(&want), "{want} in {texts:?}");
    }
}
