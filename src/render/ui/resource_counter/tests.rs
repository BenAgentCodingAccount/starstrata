//! Tests of the readout and its menu: which rows the settings let show,
//! what they say, fitting the window, and clicks finding what is drawn.

use super::menu::row_rect;
use super::*;
use crate::game::view::ResourceRow;

const STEEL: u16 = 4;
const CABLE: u16 = 5;
const FUEL: u16 = 95;
const MED: u16 = 40;
const LOW: u32 = 800;
const WIN: (u32, u32) = (1280, 720);

fn row(item: u16, name: &str, stockpiled: (u32, u32), owned: (u32, u32)) -> ResourceRow {
    let amount = |(total, reserved)| Amount { total, reserved };
    ResourceRow {
        item,
        name: name.to_string(),
        stockpiled: amount(stockpiled),
        owned: amount(owned),
        grades: Vec::new(),
    }
}

fn all() -> Vec<ResourceCategory> {
    vec![
        ResourceCategory {
            group: ResourceGroup::Materials,
            rows: vec![
                row(STEEL, "Steel Sheet", (42, 12), (50, 12)),
                row(CABLE, "Cable Coil", (0, 0), (8, 0)),
            ],
        },
        ResourceCategory {
            group: ResourceGroup::Fuel,
            rows: vec![row(FUEL, "Fuel Canister", (3, 0), (3, 0))],
        },
    ]
}

/// [`all`], and three kinds of medical item.
fn with_medical() -> Vec<ResourceCategory> {
    let mut all = all();
    all.push(ResourceCategory {
        group: ResourceGroup::Medical,
        rows: vec![
            row(MED, "Bandage", (4, 1), (4, 1)),
            row(MED + 1, "Splint", (0, 0), (2, 0)),
            row(MED + 2, "Painkiller", (9, 0), (9, 0)),
        ],
    });
    all
}

fn texts(elements: &[UiElement]) -> Vec<&str> {
    elements.iter().filter_map(UiElement::text).collect()
}

#[test]
fn kinds_there_are_none_of_show_only_pinned() {
    use ReadoutRow as R;
    let mut prefs = ResourcePrefs::default();
    let materials = R::Category(ResourceGroup::Materials);
    let fuel = R::Category(ResourceGroup::Fuel);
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
fn a_category_not_listed_is_one_line_for_all_of_it() {
    use ReadoutRow as R;
    let all = with_medical();
    let mut prefs = ResourcePrefs::default();
    let rows = readout_rows(&all, &prefs);
    let medical = R::Category(ResourceGroup::Medical);
    assert_eq!(rows.last(), Some(&medical), "no line for a kind of it");
    let drawn = readout_elements(&all, &prefs, &ItemIcons::default(), LOW, None);
    let said = texts(&drawn);
    for want in ["Medical items", "13 (12 free)", "Steel Sheet"] {
        assert!(said.contains(&want), "{want} in {said:?}");
    }
    prefs.cycle_item(MED + 1);
    let rows = readout_rows(&all, &prefs);
    assert_eq!(
        rows[rows.len() - 2..],
        [medical, R::Item(MED + 1)],
        "pinned"
    );
    prefs.toggle_listed(ResourceGroup::Medical);
    assert_eq!(readout_rows(&all, &prefs).len(), rows.len() + 2);
}

#[test]
fn the_mouse_on_a_line_shows_what_is_in_it() {
    let all = with_medical();
    let prefs = ResourcePrefs::default();
    let on = |row| {
        let at = readout_rect(&all, &prefs, LOW, row).unwrap().centre();
        readout_tooltip(&all, &prefs, &ItemIcons::default(), LOW, Some(at), WIN)
    };
    let tip = on(ReadoutRow::Category(ResourceGroup::Medical));
    let said = texts(&tip);
    let most_first = ["Medical items", "Painkiller", "9", "Bandage", "4 (3 free)"];
    assert_eq!(said[..5], most_first, "and no splints: there are none");
    let tip = on(ReadoutRow::Item(STEEL));
    let said = texts(&tip);
    for want in ["Steel Sheet", "In stockpiles", "42", "Owned in all", "50"] {
        assert!(said.contains(&want), "{want} in {said:?}");
    }
    assert!(readout_tooltip(&all, &prefs, &ItemIcons::default(), LOW, None, WIN).is_empty());
}

#[test]
fn a_hidden_category_takes_its_kinds_with_it() {
    let mut prefs = ResourcePrefs::default();
    prefs.toggle_category(ResourceGroup::Materials);
    let fuel = ReadoutRow::Category(ResourceGroup::Fuel);
    assert_eq!(readout_rows(&all(), &prefs), [fuel, ReadoutRow::Item(FUEL)]);
    prefs.cycle_item(FUEL);
    prefs.cycle_item(FUEL);
    assert_eq!(readout_rows(&all(), &prefs), [ReadoutRow::Empty]);
    prefs.toggle_category(ResourceGroup::Materials);
    assert_eq!(readout_rows(&all(), &prefs).len(), 2, "back again");
}

#[test]
fn rows_say_how_many_and_how_many_are_free() {
    let mut prefs = ResourcePrefs::default();
    let drawn = readout_elements(&all(), &prefs, &ItemIcons::default(), LOW, None);
    let said = texts(&drawn);
    for want in ["Stockpiled", "Steel Sheet", "42 (30 free)", "3"] {
        assert!(said.contains(&want), "{want} in {said:?}");
    }
    assert!(!said.contains(&"Cable Coil"));
    prefs.count_owned = true;
    let drawn = readout_elements(&all(), &prefs, &ItemIcons::default(), LOW, None);
    let said = texts(&drawn);
    for want in ["All owned", "50 (38 free)", "Cable Coil"] {
        assert!(said.contains(&want), "{want} in {said:?}");
    }
    prefs.collapsed = true;
    assert_eq!(
        texts(&readout_elements(
            &all(),
            &prefs,
            &ItemIcons::default(),
            LOW,
            None
        ))
        .len(),
        3
    );
}

#[test]
fn ore_fuel_and_what_is_spoken_for_look_different() {
    const ORE: u16 = 96;
    let mut all = all();
    all[0].rows.push(row(ORE, "Titanium Ore", (5, 5), (5, 5)));
    let icons = ItemIcons::of(crate::game::defs::Defs::builtin());
    let drawn = readout_elements(&all, &ResourcePrefs::default(), &icons, LOW, None);
    let said: Vec<_> = drawn.iter().flat_map(UiElement::inked).collect();
    let want = [
        (Ink::Material, "Steel Sheet"),
        (Ink::Good, "(30 free)"),
        (Ink::Ore, "Titanium Ore"),
        (Ink::Warn, "(0 free)"),
        (Ink::Fuel, "Fuel Canister"),
    ];
    assert_eq!(said, want);
    // In its category's own tooltip only the ore stands out.
    let prefs = ResourcePrefs::default();
    let row = ReadoutRow::Category(ResourceGroup::Materials);
    let at = readout_rect(&all, &prefs, LOW, row).unwrap().centre();
    let tip = readout_tooltip(&all, &prefs, &icons, LOW, Some(at), WIN);
    let said: Vec<_> = tip.iter().flat_map(UiElement::inked).collect();
    let want = [
        (Ink::Material, "Materials"),
        (Ink::Good, "(30 free)"),
        (Ink::Ore, "Titanium Ore"),
        (Ink::Warn, "(0 free)"),
    ];
    assert_eq!(said, want);
}

#[test]
fn what_does_not_fit_is_counted() {
    let prefs = ResourcePrefs::default();
    let bottom = (TOP + HEADER_H + 3 * ROW_H + 10) as u32;
    let rows: Vec<ReadoutRow> = placed(&all(), &prefs, bottom).iter().map(|p| p.0).collect();
    assert_eq!(rows[2], ReadoutRow::More(2));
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
    assert_eq!(
        hit((button.x + 5, button.y + 5)),
        Some(ReadoutHit::Collapse)
    );
    assert_eq!(hit((LEFT + WIDTH as i32 + 1, TOP + 5)), None);
}

#[test]
fn the_menu_lists_an_open_categorys_kinds_a_page_at_a_time() {
    use ResourceMenuRow as R;
    let mut all = all();
    let many = (0..12u16 + 2).map(|i| row(200 + i, "Pill", (0, 0), (0, 0)));
    all[1].rows = many.collect();
    let mut menu = ResourceMenu::default();
    assert_eq!(
        menu_hit(&all, &menu, (LEFT + WIDTH as i32 + 9, TOP + 5)),
        None
    );
    menu.open = true;
    assert_eq!(menu_rows(&all, &menu).len(), 4);
    menu.expanded = Some(ResourceGroup::Fuel);
    let rows = menu_rows(&all, &menu);
    assert_eq!(rows.len(), 4 + 12 + 1);
    assert_eq!(rows.last(), Some(&R::Page(2)));
    menu.page = 1;
    let rows = menu_rows(&all, &menu);
    assert_eq!(&rows[4..], [R::Item(212), R::Item(213), R::Page(2)]);
    menu.fit(WIN.1);
    let last = row_rect(menu_rows(&all, &menu).len() - 1);
    assert!(last.bottom() < WIN.1 as i32, "fewer in a short window");
    menu.fit(LOW * 2);
    // The box before a category's name is its own target.
    let r = row_rect(2);
    let materials = ResourceGroup::Materials;
    assert_eq!(
        menu_hit(&all, &menu, (r.x + 5, r.y + 5)),
        Some(R::Check(materials))
    );
    let name = (r.x + CHECK_FROM, r.y + 5);
    assert_eq!(menu_hit(&all, &menu, name), Some(R::Category(materials)));
    let lines = (r.right() - 20, r.y + 10);
    assert_eq!(menu_hit(&all, &menu, lines), Some(R::Lines(materials)));
}

/// Past the box before a category's name.
const CHECK_FROM: i32 = 60;
