use super::super::build_mode::BuildTool;
use super::super::pictures::Shown;
use super::*;
use starstrata::game::construction::{SiteAction, Structure};
use starstrata::game::defs::StockpileFilter;
use starstrata::game::engine::Brush;
use starstrata::game::world::Position;
use StarstrataInput as I;

const RED: PaintColorId = PaintColorId(5);
const CLICK: I = I::MouseLeft { x: 0, y: 0 };

/// The window open in a game with nobody possessed.
fn open() -> (BuildPalette, Shown) {
    let mut s = Shown::new((1280, 720), false);
    s.free();
    (BuildPalette::open(&s.engine, None), s)
}

/// The window open beside someone possessed, who faces bare floor.
fn beside() -> (BuildPalette, Shown) {
    let mut s = Shown::new((1280, 720), false);
    let player = s.engine.player().unwrap();
    let on = Position::primary(80, 90);
    s.engine.ecs.entity_mut(player).insert(on);
    s.engine.tick();
    let rows = starstrata::render::snapshot::faced_site_menu(&s.engine);
    (BuildPalette::beside(&s.engine, &rows), s)
}

fn act(p: &mut BuildPalette, s: &mut Shown, input: I, hit: Option<PaletteHit>) -> Outcome {
    let mut cx = Cx {
        engine: &mut s.engine,
        backend: &mut s.backend,
        handler: &mut s.handler,
        ui: &mut s.ui,
    };
    p.act(input, hit, (1280, 720), &mut cx)
}

fn find(p: &mut BuildPalette, name: &str) {
    p.search = name.into();
    p.selected = 0;
    assert_eq!(p.picked().unwrap().name, name);
}

#[test]
fn what_it_says_of_a_thing_comes_from_the_game() {
    let (p, s) = open();
    let defs = s.engine.defs();
    let all: Vec<&Entry> = p.tabs.iter().flat_map(Tab::entries).collect();
    let of = |name: &str| *all.iter().find(|e| e.name == name).unwrap();
    let fact = |name: &str, what: &str| {
        let facts = &of(name).facts;
        let found = facts.iter().find(|f| f.0 == what);
        found.map(|f| f.1.clone()).unwrap_or_default()
    };
    assert_eq!(of("Wall").cost, [(4, 1)]);
    assert_eq!(fact("Wall", "Goes on"), "Floor");
    assert_eq!(fact("Wall", "Placing"), "Drag out a line");
    assert_eq!(fact("Reactor", "Size"), "2 by 2 tiles");
    assert_eq!(fact("Reactor", "Power"), "Makes 20");
    assert!(fact("Scrubber", "Power").starts_with("Uses 1,"));
    assert!(fact("Stove", "Power").starts_with("Uses 1 to "));
    assert!(fact("Storage", "Holds").starts_with("100 L"));
    assert_ne!(
        fact("Window", "Strength"),
        fact("Reinforced window", "Strength")
    );
    let steel = defs.item(4).unwrap().name.clone();
    assert_eq!(p.detail(defs, of("Wall")).needs[0].0, steel);
}

#[test]
fn a_machine_is_planned_with_the_parts_chosen_in_its_details() {
    let (mut p, mut s) = open();
    find(&mut p, "Battery bank");
    let row = |p: &BuildPalette, s: &Shown| {
        let detail = p.view(s.engine.defs()).detail.unwrap();
        detail.parts[0].choice.clone()
    };
    assert_eq!(row(&p, &s), "none");
    let mut said = Vec::new();
    while said.last().is_none_or(|s| s != "none") && said.len() < 20 {
        act(&mut p, &mut s, CLICK, Some(PaletteHit::Part(0)));
        said.push(row(&p, &s));
    }
    assert_eq!(said[0], "best (0)");
    assert_eq!(said.last().unwrap(), "none", "{said:?}: round again");
    act(&mut p, &mut s, CLICK, Some(PaletteHit::Part(0)));
    let done = act(&mut p, &mut s, CLICK, Some(PaletteHit::Card(0)));
    assert!(matches!(done, Outcome::Close));
    assert_eq!(s.ui.build.parts, [(141, PartWish::Best)]);
}

#[test]
fn all_about_everything_fits_the_smallest_window() {
    let (mut p, s) = open();
    for tab in 0..p.tabs.len() {
        for i in 0..p.tabs[tab].entries().count() {
            (p.tab, p.selected) = (tab, i);
            // It says so itself if it does not fit.
            let view = p.view(s.engine.defs());
            assert!(view.detail.is_some());
            palette_elements(&view, (1280, 720), None);
        }
    }
}

#[test]
fn the_mouse_reaches_the_details_past_other_cards() {
    let (mut p, mut s) = open();
    let mut to = |p: &mut BuildPalette, at| p.point(at, &s.engine, &mut s.backend);
    find(&mut p, "Battery bank");
    to(&mut p, (400.0, 300.0));
    to(&mut p, (420.0, 305.0));
    assert!(p.crossing, "on the way right");
    to(&mut p, (421.0, 330.0));
    assert!(!p.crossing, "looking at another");
    find(&mut p, "Wall");
    to(&mut p, (500.0, 330.0));
    assert!(!p.crossing, "a wall has nothing to click there");
}

#[test]
fn a_search_finds_by_name_first_then_by_what_things_are_for() {
    let (mut p, mut s) = open();
    act(&mut p, &mut s, CLICK, Some(PaletteHit::Search));
    assert!(p.wants_text());
    for c in "carbon".chars() {
        act(&mut p, &mut s, I::TextChar(c), None);
    }
    let found = |p: &BuildPalette| -> Vec<String> {
        let shown = p.shown().into_iter().flat_map(|(_, e)| e);
        shown.map(|e| e.name.clone()).collect()
    };
    assert_eq!(found(&p), ["Scrubber"], "none is called that");
    p.search = "Air Vent".into();
    assert_eq!(found(&p)[0], "Air vent");
    p.search = "air".into();
    assert!(
        !found(&p).contains(&"Stairs".to_string()),
        "words by their start"
    );
    p.search = "a".into();
    assert_eq!(found(&p).len(), MOST_FOUND);
    p.search = "xyz".into();
    assert!(p.picked().is_none());
    assert_eq!(act(&mut p, &mut s, I::Confirm, None), Outcome::Stay);
    // Esc leaves the search, then the window.
    assert_eq!(act(&mut p, &mut s, I::Back, None), Outcome::Stay);
    assert!(p.search.is_empty() && !p.wants_text());
    assert_eq!(act(&mut p, &mut s, I::Back, None), Outcome::Close);
}

#[test]
fn a_click_or_enter_takes_a_thing_in_hand() {
    for (input, hit) in [(CLICK, Some(PaletteHit::Card(1))), (I::Confirm, None)] {
        let (mut p, mut s) = open();
        act(&mut p, &mut s, I::Right, None);
        assert_eq!(act(&mut p, &mut s, input, hit), Outcome::Close);
        let floor = BuildTool::Place(SiteAction::Build(Structure::Floor));
        assert_eq!(s.ui.build.tool, floor);
    }
    let (mut p, mut s) = open();
    let closed = act(&mut p, &mut s, CLICK, Some(PaletteHit::Close));
    assert_eq!((closed, s.ui.build.active()), (Outcome::Close, false));
}

#[test]
fn past_the_last_thing_comes_the_next_category() {
    let (mut p, mut s) = open();
    act(&mut p, &mut s, I::Left, None);
    assert_eq!(p.tabs[p.tab].name, "Orders & Zones", "round to the last");
    act(&mut p, &mut s, CLICK, Some(PaletteHit::Tab(0)));
    p.selected = p.tabs[0].entries().count() - 1;
    act(&mut p, &mut s, I::Right, None);
    assert_eq!((p.tab, p.selected), (1, 0));
}

#[test]
fn the_box_tools_are_all_there() {
    let (p, _) = open();
    let picks: Vec<Pick> = p.tabs.last().unwrap().entries().map(|e| e.pick).collect();
    // The two orders, a stockpile of each kind, taking them away.
    assert_eq!(picks.len(), 2 + StockpileFilter::ALL.len() + 1);
    for tool in [
        BuildTool::DeconstructRect,
        BuildTool::CancelRect,
        BuildTool::StockpileRect(Some(StockpileFilter::Food)),
        BuildTool::StockpileRect(None),
    ] {
        assert!(picks.contains(&Pick::Tool(tool)), "{tool:?}");
    }
}

#[test]
fn paint_comes_in_the_colour_chosen_and_that_is_remembered() {
    let (mut p, mut s) = open();
    let paint = p.tabs.iter().position(|t| t.paints).unwrap();
    p.show(paint);
    let defs = Defs::builtin();
    let red = defs.paint.colors.iter().position(|c| c.id == RED).unwrap();
    let stays = act(&mut p, &mut s, CLICK, Some(PaletteHit::Swatch(red)));
    assert_eq!((stays, s.ui.build.active()), (Outcome::Stay, false));
    act(&mut p, &mut s, CLICK, Some(PaletteHit::Card(1)));
    let border = Brush::Marking(defs.paint.patterns[0].id, RED);
    assert_eq!(s.ui.build.tool, BuildTool::Paint(border));
    s.ui.build.stop();
    let again = BuildPalette::open(&s.engine, s.ui.build.color);
    assert_eq!(again.color, red);
}

#[test]
fn beside_someone_only_what_goes_there_is_shown() {
    let (mut p, s) = beside();
    let names: Vec<&str> = p
        .tabs
        .iter()
        .flat_map(Tab::entries)
        .map(|e| &*e.name)
        .collect();
    assert!(
        names.contains(&"Wall") && names.contains(&"Deconstruct"),
        "{names:?}"
    );
    assert!(!names.contains(&"Floor"), "there is floor already");
    assert!(!names.contains(&"Engine"), "that goes outside");
    find(&mut p, "Wall");
    assert!(p.plan(&s.engine).is_some(), "it shows in front of them");
}

#[test]
fn beside_someone_picking_has_them_build_it_if_they_carry_what_it_takes() {
    let (mut p, mut s) = beside();
    find(&mut p, "Wall");
    p.stock.clear();
    assert_eq!(act(&mut p, &mut s, I::Confirm, None), Outcome::Stay);
    assert!(s.ui.message.is_some(), "it says what is missing");
    p.stock.insert(4, 1);
    assert_eq!(act(&mut p, &mut s, I::Confirm, None), Outcome::Close);
}
