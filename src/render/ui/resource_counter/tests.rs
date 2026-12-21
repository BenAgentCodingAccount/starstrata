//! Tests of the readout and its menu: which rows the settings let show,
//! what they say, fitting the window, and clicks finding what is drawn.

use super::menu::row_rect;
use super::*;
use crate::game::view::ResourceRow;

const STEEL: u16 = 4;
const CABLE: u16 = 5;
const FUEL: u16 = 95;
const LOW: u32 = 800;

fn row(item: u16, name: &str, stockpiled: (u32, u32), owned: (u32, u32)) -> ResourceRow {
    let amount = |(total, reserved)| Amount { total, reserved };
    ResourceRow {
        item,
        name: name.to_string(),
        stockpiled: amount(stockpiled),
        owned: amount(owned),
    }
}

fn all() -> Vec<ResourceCategory> {
    let category = |filter, name: &str, rows| ResourceCategory {
        filter,
        name: name.to_string(),
        rows,
    };
    vec![
        category(
            StockpileFilter::Materials,
            "Materials",
            vec![
                row(STEEL, "Steel Sheet", (42, 12), (50, 12)),
                row(CABLE, "Cable Coil", (0, 0), (8, 0)),
            ],
        ),
        category(
            StockpileFilter::Fuel,
            "Fuel",
            vec![row(FUEL, "Fuel Canister", (3, 0), (3, 0))],
        ),
    ]
}

fn texts(elements: &[UiElement]) -> Vec<&str> {
    let mut out = Vec::new();
    for element in elements {
        if let UiElement::Text { text, .. } = element {
            out.push(text.as_str());
        }
    }
    out
}

#[test]
fn kinds_there_are_none_of_show_only_pinned() {
    use ReadoutRow as R;
    let mut prefs = ResourcePrefs::default();
    let materials = R::Category(StockpileFilter::Materials);
    let fuel = R::Category(StockpileFilter::Fuel);
    let shown = [materials, R::Item(STEEL), fuel, R::Item(FUEL)];
    assert_eq!(readout_rows(&all(), &prefs), shown);
    prefs.cycle_item(CABLE);
    assert_eq!(prefs.item(CABLE), ItemShown::Pinned);
    let pinned = [
        materials,
        R::Item(STEEL),
        R::Item(CABLE),
        fuel,
        R::Item(FUEL),
    ];
    assert_eq!(readout_rows(&all(), &prefs), pinned);
    prefs.cycle_item(CABLE);
    prefs.count_owned = true;
    assert_eq!(readout_rows(&all(), &prefs), shown, "hidden, though owned");
    prefs.cycle_item(CABLE);
    assert_eq!(prefs.item(CABLE), ItemShown::Auto);
    assert_eq!(readout_rows(&all(), &prefs), pinned, "some are owned");
}

#[test]
fn a_hidden_category_takes_its_kinds_with_it() {
    let mut prefs = ResourcePrefs::default();
    prefs.toggle_category(StockpileFilter::Materials);
    let fuel = ReadoutRow::Category(StockpileFilter::Fuel);
    assert_eq!(readout_rows(&all(), &prefs), [fuel, ReadoutRow::Item(FUEL)]);
    prefs.cycle_item(FUEL);
    prefs.cycle_item(FUEL);
    assert_eq!(readout_rows(&all(), &prefs), [ReadoutRow::Empty]);
    prefs.toggle_category(StockpileFilter::Materials);
    assert_eq!(readout_rows(&all(), &prefs).len(), 2, "back again");
}

#[test]
fn rows_say_how_many_and_how_many_are_free() {
    let mut prefs = ResourcePrefs::default();
    let drawn = readout_elements(&all(), &prefs, LOW, None);
    let said = texts(&drawn);
    for want in ["Stockpiled", "Steel Sheet", "42 (30 free)", "3"] {
        assert!(said.contains(&want), "{want} in {said:?}");
    }
    assert!(!said.contains(&"Cable Coil"));
    prefs.count_owned = true;
    let drawn = readout_elements(&all(), &prefs, LOW, None);
    let said = texts(&drawn);
    for want in ["All owned", "50 (38 free)", "Cable Coil"] {
        assert!(said.contains(&want), "{want} in {said:?}");
    }
    prefs.collapsed = true;
    assert_eq!(texts(&readout_elements(&all(), &prefs, LOW, None)).len(), 2);
}

#[test]
fn what_does_not_fit_is_counted() {
    let prefs = ResourcePrefs::default();
    let bottom = (TOP + HEADER_H + 3 * ROW_H) as u32;
    let rows: Vec<ReadoutRow> = placed(&all(), &prefs, bottom).iter().map(|p| p.0).collect();
    assert_eq!(rows[2], ReadoutRow::More(1));
    let lowest = placed(&all(), &prefs, bottom).last().unwrap().1.bottom();
    assert!(lowest <= bottom as i32);
}

#[test]
fn clicks_find_what_is_drawn() {
    let prefs = ResourcePrefs::default();
    let hit = |at| readout_hit(&all(), &prefs, LOW, at);
    let steel = ReadoutRow::Item(STEEL);
    let r = readout_rect(&all(), &prefs, LOW, steel).unwrap();
    assert_eq!(hit((r.x + 5, r.y + 5)), Some(ReadoutHit::Row(steel)));
    assert_eq!(hit((LEFT + 5, TOP + 5)), Some(ReadoutHit::Header));
    let button = collapse_rect();
    assert_eq!(hit((button.x + 5, TOP + 5)), Some(ReadoutHit::Collapse));
    assert_eq!(hit((LEFT + WIDTH as i32 + 1, TOP + 5)), None);
}

#[test]
fn the_menu_lists_an_open_categorys_kinds_a_page_at_a_time() {
    use ResourceMenuRow as R;
    let mut all = all();
    let many = (0..ITEMS_A_PAGE as u16 + 2).map(|i| row(200 + i, "Pill", (0, 0), (0, 0)));
    all[1].rows = many.collect();
    let mut menu = ResourceMenu::default();
    assert_eq!(
        menu_hit(&all, &menu, (LEFT + WIDTH as i32 + 9, TOP + 5)),
        None
    );
    menu.open = true;
    assert_eq!(menu_rows(&all, &menu).len(), 5);
    menu.expanded = Some(StockpileFilter::Fuel);
    let rows = menu_rows(&all, &menu);
    assert_eq!(rows.len(), 5 + ITEMS_A_PAGE + 1);
    assert_eq!(rows.last(), Some(&R::Page(2)));
    menu.page = 1;
    let rows = menu_rows(&all, &menu);
    assert_eq!(&rows[5..], [R::Item(212), R::Item(213), R::Page(2)]);
    // The box before a category's name is its own target.
    let r = row_rect(3);
    let materials = StockpileFilter::Materials;
    assert_eq!(
        menu_hit(&all, &menu, (r.x + 5, r.y + 5)),
        Some(R::Check(materials))
    );
    let name = (r.x + CHECK_FROM, r.y + 5);
    assert_eq!(menu_hit(&all, &menu, name), Some(R::Category(materials)));
}

/// Past the box before a category's name.
const CHECK_FROM: i32 = 60;
