//! Tests of the fabricator's window with the mouse and the keys.

use super::super::super::pictures::Shown;
use super::*;
use starstrata::game::demo_scene::STATION_FABRICATOR as AT;
use starstrata::render::ui::SortBy;
use StarstrataInput as I;

const WIN: (u32, u32) = (1280, 720);
const CHASSIS: u16 = 74;
const COIL: u16 = 1;
const STEEL: u16 = 4;
const TITANIUM: u16 = 99;

fn at() -> Position {
    Position::primary(AT.0, AT.1)
}

/// The station's one at the chassis.
fn open() -> (FabricatorScreen, Shown) {
    let s = Shown::new(WIN, false);
    let mut screen = FabricatorScreen::open(&s.engine, at(), &s.ui.last_made).unwrap();
    screen.show(CHASSIS, &s.engine, &s.ui.last_made);
    (screen, s)
}

fn cx(s: &mut Shown) -> Cx<'_> {
    Cx {
        engine: &mut s.engine,
        backend: &mut s.backend,
        handler: &mut s.handler,
        ui: &mut s.ui,
    }
}

/// Click where `hit` is drawn.
fn click(f: &mut FabricatorScreen, s: &mut Shown, hit: FabHit) {
    let sheet = f.sheet(&s.engine, WIN).unwrap().1;
    let on = sheet.spots.iter().find(|(_, h)| *h == hit);
    let (x, y) = on.unwrap_or_else(|| panic!("no {hit:?}")).0.centre();
    assert_eq!(sheet.at((x, y)), Some(hit), "nothing lies on it");
    let input = I::MouseLeft { x, y };
    let done = f.handle(input, Some((x as f32, y as f32)), &mut cx(s));
    assert!(matches!(done, Outcome::Stay));
}

fn send(f: &mut FabricatorScreen, s: &mut Shown, inputs: &[I]) {
    for &input in inputs {
        f.handle(input, None, &mut cx(s));
    }
}

/// What is queued: which recipe and how many runs.
fn queue(s: &Shown) -> Vec<(u16, u16)> {
    let view = s.engine.fabricator_view(at()).unwrap();
    view.queue.iter().map(|l| (l.recipe, l.runs)).collect()
}

fn kept(s: &Shown) -> Option<Kept> {
    let view = s.engine.fabricator_view(at()).unwrap();
    let of = view.recipes.into_iter().find(|r| r.id == CHASSIS);
    of.unwrap().kept
}

#[test]
fn numbers_are_typed_or_stepped_and_the_order_added() {
    let (mut f, mut s) = open();
    click(&mut f, &mut s, FabHit::Amount(2));
    assert_eq!(f.amount, 2);
    click(&mut f, &mut s, FabHit::Type(FabField::Amount));
    assert!(f.wants_text());
    send(&mut f, &mut s, &['1', 'x', '2'].map(I::TextChar));
    // Enter takes the number, and only then the order.
    send(&mut f, &mut s, &[I::Confirm]);
    assert_eq!((f.amount, queue(&s)), (12, vec![]));
    click(&mut f, &mut s, FabHit::Add);
    assert_eq!(queue(&s), [(CHASSIS, 12)]);
    assert_eq!(f.amount, 1);
    // In the queue the same, and a click elsewhere takes it too.
    click(&mut f, &mut s, FabHit::Runs(0, 13));
    click(&mut f, &mut s, FabHit::Type(FabField::Runs(0)));
    send(&mut f, &mut s, &[I::TextChar('7')]);
    click(&mut f, &mut s, FabHit::Slot(0));
    assert_eq!(queue(&s), [(CHASSIS, 7)]);
    // Esc forgets it.
    click(&mut f, &mut s, FabHit::Type(FabField::Runs(0)));
    send(&mut f, &mut s, &[I::TextChar('9'), I::Back]);
    assert_eq!(queue(&s), [(CHASSIS, 7)]);
    s.engine.queue_fabrication(at(), COIL, 1);
    click(&mut f, &mut s, FabHit::Up(1));
    assert_eq!(queue(&s), [(COIL, 1), (CHASSIS, 7)]);
    click(&mut f, &mut s, FabHit::Remove(0));
    assert_eq!(queue(&s), [(CHASSIS, 7)]);
}

#[test]
fn what_was_chosen_last_is_chosen_again_while_there_is_some() {
    let (mut f, mut s) = open();
    let near = Position::primary(AT.0, AT.1 + 2);
    let sheets = s.engine.defs().new_item(TITANIUM, 8);
    let sheets = s.engine.spawn_with_id((near, sheets));
    let chosen = |f: &FabricatorScreen| f.picks[0].item();
    assert_eq!(chosen(&f), STEEL, "there is the most of it");
    click(
        &mut f,
        &mut s,
        FabHit::Table(TableHit::Take(TITANIUM.into())),
    );
    assert_eq!(chosen(&f), TITANIUM);
    let last = |s: &Shown| FabricatorScreen::open(&s.engine, at(), &s.ui.last_made).unwrap();
    let again = last(&s);
    assert_eq!((again.recipe, chosen(&again)), (CHASSIS, TITANIUM));
    s.engine.ecs.despawn(sheets);
    assert_eq!(chosen(&last(&s)), STEEL);
}

#[test]
fn what_is_kept_has_a_list_of_its_own() {
    let (mut f, mut s) = open();
    click(&mut f, &mut s, FabHit::Keep(1));
    assert_eq!(kept(&s).unwrap().lists, [[STEEL]]);
    click(&mut f, &mut s, FabHit::KeptOf);
    click(&mut f, &mut s, FabHit::Toggle(TITANIUM));
    click(&mut f, &mut s, FabHit::Raise(TITANIUM));
    assert_eq!(kept(&s).unwrap().lists, [[TITANIUM, STEEL]]);
    click(&mut f, &mut s, FabHit::Toggle(TITANIUM));
    // The last stays on it.
    click(&mut f, &mut s, FabHit::Toggle(STEEL));
    assert_eq!(kept(&s).unwrap().lists, [[STEEL]]);
    click(&mut f, &mut s, FabHit::Type(FabField::Kept));
    send(&mut f, &mut s, &[I::TextChar('0'), I::Confirm]);
    assert_eq!(kept(&s), None);
    assert!(!f.keeping);
}

#[test]
fn a_search_narrows_the_list_and_keys_go_through_it() {
    let (mut f, mut s) = open();
    click(&mut f, &mut s, FabHit::Type(FabField::Search));
    send(
        &mut f,
        &mut s,
        &"RIFLE".chars().map(I::TextChar).collect::<Vec<_>>(),
    );
    send(&mut f, &mut s, &[I::Confirm]);
    let view = s.engine.fabricator_view(at()).unwrap();
    let found: Vec<u16> = listed(&view, &f.search).iter().map(|r| r.id).collect();
    assert_eq!(found, [11, 15, 82, 83]);
    let mut seen = Vec::new();
    for _ in 0..4 {
        send(&mut f, &mut s, &[I::Down]);
        seen.push(f.recipe);
    }
    assert_eq!(seen, found);
    // The three slots of a gun, round again.
    let slots = [1, 2, 0].map(|_| {
        send(&mut f, &mut s, &[I::Right]);
        f.slot
    });
    assert_eq!(slots, [1, 2, 0]);
    click(&mut f, &mut s, FabHit::ClearSearch);
    assert_eq!(f.search, "");
}

#[test]
fn a_heading_sorts_and_makers_are_gone_through() {
    let (mut f, mut s) = open();
    let sort = FabHit::Table(TableHit::Sort(SortBy::Near));
    click(&mut f, &mut s, sort);
    click(&mut f, &mut s, sort);
    assert_eq!(f.table.sort, Some((SortBy::Near, true)));
    assert_eq!(f.maker, Maker::Best);
    click(&mut f, &mut s, FabHit::Maker(true));
    assert_eq!(f.maker, Maker::Anyone);
    click(&mut f, &mut s, FabHit::Maker(true));
    assert!(matches!(f.maker, Maker::This(_)));
    click(&mut f, &mut s, FabHit::Add);
    let level = s.engine.base_level();
    assert_eq!(level.fabricators[&AT].queue[0].maker, f.maker);
}

#[test]
fn the_wheel_turns_what_is_under_the_mouse() {
    let (mut f, mut s) = open();
    for recipe in [1, 2, 10, 11, 60, 72, 74] {
        s.engine.queue_fabrication(at(), recipe, 1);
    }
    f.cursor = Some((640, 640));
    send(&mut f, &mut s, &[I::Down; 5]);
    assert_eq!(f.first_line, 3, "the last four");
    let (first, recipe) = (f.first_item, f.recipe);
    f.cursor = Some((100, 300));
    send(&mut f, &mut s, &[I::Down]);
    assert_eq!((f.first_item, f.recipe), (first + 1, recipe));
}
