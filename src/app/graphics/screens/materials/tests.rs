//! Tests of the question what to build something of.

use super::super::super::build_mode::{follow, BuildMode, BuildTool};
use super::super::super::pictures::Shown;
use super::*;
use starstrata::game::construction::Structure;
use starstrata::game::equipment::stock;
use starstrata::render::ui::SortBy;
use StarstrataInput as I;

const WIN: (u32, u32) = (1280, 720);
const STEEL: u16 = 4;
const TITANIUM: u16 = 99;
const WALL: SiteAction = SiteAction::Build(Structure::Wall);

fn at(x: u16, y: u16) -> Position {
    Position::primary(x, y)
}

/// Nobody possessed, and three titanium about.
fn free() -> Shown {
    let mut s = Shown::new(WIN, false);
    s.free();
    stock::put_down(&mut s.engine.ecs, at(80, 90), TITANIUM, 3);
    s
}

fn asked(s: &Shown, purpose: Purpose) -> MaterialScreen {
    let of = (at(80, 90), WALL);
    MaterialScreen::open(&s.engine, of, purpose, &s.ui.last_built, None).unwrap()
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
fn click(m: &mut MaterialScreen, s: &mut Shown, hit: MaterialHit) -> Outcome {
    let sheet = m.sheet(&s.engine, WIN);
    let on = sheet.spots.iter().find(|(_, h)| *h == hit);
    let (x, y) = on.unwrap_or_else(|| panic!("no {hit:?}")).0.centre();
    assert_eq!(sheet.at((x, y)), Some(hit), "nothing lies on it");
    let input = I::MouseLeft { x, y };
    m.handle(input, Some((x as f32, y as f32)), &mut cx(s))
}

fn take(item: u16) -> MaterialHit {
    MaterialHit::Table(TableHit::Take(item.into()))
}

fn picks(s: &Shown, at: Position) -> Vec<Pick> {
    s.engine.plan_picks(at).expect("planned").1
}

#[test]
fn a_line_is_asked_about_once_and_planned_of_what_is_chosen() {
    let mut s = free();
    let (from, to) = (at(80, 90), at(82, 90));
    let mut m = asked(&s, Purpose::Plan { to, turned: None });
    let window = m.window(&s.engine, None);
    assert_eq!(
        (window.title.as_str(), window.slots[0].need),
        ("Wall ×3", 3)
    );
    assert_eq!(m.plans(&s.engine).len(), 3, "it shows where");
    assert!(
        s.engine.plan_at(from).is_none(),
        "nothing before the answer"
    );
    click(
        &mut m,
        &mut s,
        MaterialHit::Table(TableHit::Sort(SortBy::Near)),
    );
    click(&mut m, &mut s, take(TITANIUM));
    assert_eq!(click(&mut m, &mut s, MaterialHit::Build), Outcome::Close);
    for x in 80..=82 {
        assert_eq!(picks(&s, at(x, 90)), [Pick::This(TITANIUM.into())]);
    }
    // The next time it is chosen already.
    let again = asked(&s, Purpose::Plan { to, turned: None });
    assert_eq!(again.picks, [Pick::This(TITANIUM.into())]);
}

#[test]
fn what_it_comes_to_follows_the_mouse() {
    let s = free();
    let mut m = asked(
        &s,
        Purpose::Plan {
            to: at(80, 90),
            turned: None,
        },
    );
    assert_eq!(m.picks, [Pick::This(STEEL.into())]);
    let words = |m: &MaterialScreen| format!("{:?}", m.sheet(&s.engine, WIN).ui);
    assert!(!words(&m).contains('%'));
    let sheet = m.sheet(&s.engine, WIN);
    let on = sheet.spots.iter().find(|(_, h)| *h == take(TITANIUM));
    m.cursor = Some(on.unwrap().0.centre());
    assert!(words(&m).contains('%'), "better than steel");
    assert_eq!(m.picks, [Pick::This(STEEL.into())], "only looked at");
}

#[test]
fn the_keys_do_it_all_and_esc_plans_nothing() {
    let mut s = free();
    let here = Purpose::Plan {
        to: at(80, 90),
        turned: None,
    };
    let mut m = asked(&s, here);
    m.handle(I::Down, None, &mut cx(&mut s));
    let chosen = m.picks.clone();
    assert_ne!(chosen, [Pick::This(STEEL.into())]);
    assert_eq!(m.handle(I::Back, None, &mut cx(&mut s)), Outcome::Close);
    assert!(s.engine.plan_at(at(80, 90)).is_none());
    assert_eq!(m.handle(I::Confirm, None, &mut cx(&mut s)), Outcome::Close);
    assert_eq!(picks(&s, at(80, 90)), chosen);
}

#[test]
fn a_plan_can_be_changed_until_it_is_built() {
    let mut s = free();
    let here = at(80, 90);
    s.engine.place_line(here, here, WALL, None, &[]);
    let mut m = MaterialScreen::change(&s.engine, here, None).unwrap();
    click(&mut m, &mut s, take(TITANIUM));
    click(&mut m, &mut s, MaterialHit::Build);
    assert_eq!(picks(&s, here), [Pick::This(TITANIUM.into())]);
    // It counts what is set aside for itself.
    let m = MaterialScreen::change(&s.engine, here, None).unwrap();
    assert_eq!(m.window(&s.engine, None).slots[0].have, 3);
    assert!(MaterialScreen::change(&s.engine, at(81, 90), None).is_none());
}

#[test]
fn letting_go_of_the_button_asks_and_the_tool_stays_in_hand() {
    let mut s = free();
    s.ui.build = BuildMode::with(BuildTool::Place(WALL));
    let look = |s: &mut Shown, at| {
        s.ui.build.press_at(at);
        follow(&mut s.engine, &mut s.backend, &s.handler, &mut s.ui);
    };
    look(&mut s, at(80, 90));
    assert!(s.ui.screens.any_open() && s.ui.build.active());
    s.ui.screens.clear();
    // Cables have nothing to choose.
    let cable = SiteAction::Lay(starstrata::game::world::SubfloorKind::Cable);
    s.ui.build = BuildMode::with(BuildTool::Place(cable));
    look(&mut s, at(80, 90));
    assert!(!s.ui.screens.any_open());
}
