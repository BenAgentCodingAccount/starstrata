//! A fabricator's window: what it is doing, a tab for each kind of thing it
//! makes, and each recipe of the tab shown with what a run
//! takes and there is of it, how many runs are queued and how many of what
//! it makes to keep in stock, with the buttons that change both. A tab with
//! something queued or kept has a dot.

use super::console::{frame, open_over};
use super::widgets::{self, boxed, button, label, Ink, Look, Rich, Rows};
use super::{theme, Align, ItemIcons, Rect, UiElement};
use crate::game::defs::{Boost, FabTab};
use crate::game::view::{FabItem, FabRecipe, FabricatorView};
use crate::game::world::TileKind;

/// How wide a recipe's box is.
const W: i32 = 800;
const ROW_H: i32 = 80;
/// This many recipes stay in one column.
const SHORT: usize = 4;
const LINE: i32 = theme::BUTTON_H - 4;
/// What the line above the recipes takes.
const STATUS_H: i32 = 34;
/// The tabs, and what their row takes.
const TAB_H: i32 = 30;
const TABS_H: i32 = TAB_H + theme::GAP;
/// How wide the buttons are, and what they add at once.
const STEP_W: i32 = 48;
const CLEAR_W: i32 = 68;
const RUNS: [u16; 2] = [1, 5];

/// What a click on the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FabHit {
    Outside,
    /// The window, on nothing that does anything.
    Panel,
    Close,
    Tab(FabTab),
    /// Queue this many more runs of a recipe.
    Queue(u16, u16),
    /// Take a recipe out of the queue.
    Clear(u16),
    /// Keep this many of what a recipe makes in stock.
    Keep(u16, u16),
    /// Have a recipe take a component of the next material.
    Choose(u16, u16),
    /// All about an item kind.
    About(u16),
}

/// The recipes under `tab`.
pub fn recipes_in(view: &FabricatorView, tab: FabTab) -> impl Iterator<Item = &FabRecipe> {
    view.recipes.iter().filter(move |r| r.tab == tab)
}

/// The window and the boxes of its recipes, in two columns where a long tab
/// and a wide window allow. As high as the tab with the most in it needs, so
/// that it keeps one size.
fn panel(view: &FabricatorView, tab: FabTab, (w, h): (u32, u32)) -> (Rect, Rows) {
    let most = FabTab::of(view.kind).map(|tab| recipes_in(view, tab).count());
    let most = most.max().unwrap_or(0);
    let wide = |columns| Rows::width(columns, W) + 2 * theme::PAD;
    let room = w as i32 - 2 * theme::SCREEN_MARGIN;
    let columns = if most > SHORT && wide(2) <= room {
        2
    } else {
        1
    };
    let (wide, lines) = (wide(columns), most.div_ceil(columns));
    let above = theme::TITLE_H + STATUS_H + TABS_H;
    let high = above + lines as i32 * ROW_H + theme::PAD;
    let panel = Rect::new((w as i32 - wide) / 2, (h as i32 - high) / 2, wide, high);
    let (x, y) = (panel.x + theme::PAD, panel.y + above);
    let rows = Rows {
        first: Rect::new(x, y, W, ROW_H - theme::GAP),
        step: ROW_H,
        lines: recipes_in(view, tab).count().div_ceil(columns),
    };
    (panel, rows)
}

/// The word on `tab`, with a dot when it is `busy`.
fn tab_word(tab: FabTab, busy: bool) -> String {
    format!("{tab:?}{}", if busy { " •" } else { "" })
}

/// The buttons of the tabs, over the whole width: each as wide as its word
/// and dot need, and as much more as the others.
fn tabs(view: &FabricatorView, panel: Rect) -> Vec<(FabTab, Rect)> {
    let needs = |tab| widgets::text_width(&tab_word(tab, true), theme::BODY);
    let count = FabTab::of(view.kind).count() as i32;
    let gaps = (count - 1) * theme::GAP;
    let room = panel.w as i32 - 2 * theme::PAD - gaps;
    let spare = room - FabTab::of(view.kind).map(needs).sum::<i32>();
    let y = panel.y + theme::TITLE_H + STATUS_H;
    let mut x = panel.x + theme::PAD;
    let place = |tab| {
        let r = Rect::new(x, y, needs(tab) + spare / count, TAB_H);
        x = r.right() + theme::GAP;
        (tab, r)
    };
    FabTab::of(view.kind).map(place).collect()
}

/// The buttons of `recipe` in `row`: where, their word, what they do and
/// whether they do anything now.
fn buttons(row: Rect, recipe: &FabRecipe) -> [(Rect, String, FabHit, bool); 5] {
    let id = recipe.id;
    let made = recipe.output.count;
    let right = row.right() - theme::GAP;
    let (top, low) = (row.y + 4, row.y + 4 + LINE + 2);
    let at = |x: i32, y, w| Rect::new(right - x, y, w, LINE);
    let fives = CLEAR_W + theme::GAP + STEP_W;
    let ones = fives + theme::GAP + STEP_W;
    let more = |x, n: u16| {
        (
            at(x, top, STEP_W),
            format!("+{n}"),
            FabHit::Queue(id, n),
            true,
        )
    };
    let keep = |x, word: &str, n: u16| {
        let does = FabHit::Keep(id, n);
        (at(x, low, STEP_W), word.to_string(), does, n != recipe.keep)
    };
    [
        more(ones, RUNS[0]),
        more(fives, RUNS[1]),
        (
            at(CLEAR_W, top, CLEAR_W),
            "Clear".to_string(),
            FabHit::Clear(id),
            recipe.queued > 0,
        ),
        keep(fives, "−", recipe.keep.saturating_sub(made)),
        keep(CLEAR_W, "+", recipe.keep + made),
    ]
}

/// What of the window, showing `tab`, is at pixel `(x, y)`.
pub fn fabricator_hit(
    view: &FabricatorView,
    tab: FabTab,
    win: (u32, u32),
    (x, y): (i32, i32),
) -> FabHit {
    let (panel, rows) = panel(view, tab, win);
    if !panel.contains(x, y) {
        return FabHit::Outside;
    }
    if widgets::close_button(panel).contains(x, y) {
        return FabHit::Close;
    }
    if let Some((tab, _)) = tabs(view, panel)
        .into_iter()
        .find(|(_, r)| r.contains(x, y))
    {
        return FabHit::Tab(tab);
    }
    let mut all = recipes_in(view, tab).enumerate();
    let found = all.find_map(|(i, recipe)| {
        let mut on = buttons(rows.at(i), recipe).into_iter();
        let button = on.find(|(r, _, _, live)| *live && r.contains(x, y));
        let mut parts = inputs(rows.at(i), recipe).into_iter();
        let mut part = || parts.find(|(_, r)| r.contains(x, y)).map(|p| p.0);
        let made = || (made_name(rows.at(i), recipe).contains(x, y)).then_some(&recipe.output);
        let named = || {
            Some(match part().or_else(made)? {
                item if item.choice => FabHit::Choose(recipe.id, item.item),
                item => FabHit::About(item.item),
            })
        };
        button.map(|b| b.2).or_else(named)
    });
    found.unwrap_or(FabHit::Panel)
}

/// `count name (have)`, a count there is too little for standing out, and a
/// component, which a click changes. One of those is just named.
fn input(item: &FabItem) -> Rich {
    let words = match (item.choice, item.count) {
        (true, 1) => format!("{} ({})", item.name, item.have),
        _ => format!("{} {} ({})", item.count, item.name, item.have),
    };
    match (item.have < u32::from(item.count), item.choice) {
        (true, _) => Rich::inked(words, Ink::Warn),
        (false, true) => Rich::inked(words, Ink::Material),
        (false, false) => words.into(),
    }
}

/// What comes before what a run takes, and between two of them.
const FROM: &str = "From ";
const AND: &str = ", ";

/// Where the line of what `recipe` takes is in `row`.
fn takes_line(row: Rect, recipe: &FabRecipe) -> Rect {
    let keep = buttons(row, recipe)[3].0;
    Rect::new(row.x + 10, keep.y, keep.x - 90 - row.x - 18, LINE)
}

/// Where the line of what `recipe` makes is in `row`.
fn makes_line(row: Rect, recipe: &FabRecipe) -> Rect {
    let first = buttons(row, recipe)[0].0;
    Rect::new(row.x + 10, first.y, first.x - row.x - 18, LINE)
}

/// Where what `recipe` in `row` makes is named.
fn made_name(row: Rect, recipe: &FabRecipe) -> Rect {
    let line = makes_line(row, recipe);
    let width = |words: &str| widgets::text_width(words, theme::BODY);
    let x = line.x + width(&format!("{} ", recipe.output.count));
    Rect::new(x, line.y, width(&recipe.output.name), LINE)
}

/// What `recipe` in `row` takes, and where each is named.
fn inputs(row: Rect, recipe: &FabRecipe) -> Vec<(&FabItem, Rect)> {
    let line = takes_line(row, recipe);
    let width = |words: &str| widgets::text_width(words, theme::SMALL);
    let mut x = line.x + width(FROM);
    let place = |item| {
        let r = Rect::new(x, line.y, width(&input(item)), LINE);
        x = r.right() + width(AND);
        (item, r)
    };
    recipe.inputs.iter().map(place).collect()
}

/// What a meal's `boost` does.
fn boost_words(boost: Boost) -> &'static str {
    match boost {
        Boost::Energy => "works faster",
        Boost::Mending => "wounds heal",
        Boost::Steady => "aims better",
    }
}

/// The window showing `tab`, its recipe `selected` lit, what is under
/// `cursor` brighter.
pub fn fabricator_elements(
    view: &FabricatorView,
    icons: &ItemIcons,
    win: (u32, u32),
    (tab, selected): (FabTab, usize),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let (panel, rows) = panel(view, tab, win);
    let tag = match view.kind {
        TileKind::Stove => "GAL-1",
        _ => "IND-2",
    };
    let mut out = frame(panel, &view.name, tag, cursor);
    let top = Rect::new(
        panel.x + theme::PAD,
        panel.y + theme::TITLE_H,
        panel.w as i32 - 2 * theme::PAD,
        STATUS_H,
    );
    let says = view.says.as_str();
    out.push(label(top, Align::Left, theme::BODY, theme::TEXT_DIM, says));
    let mut shown = recipes_in(view, tab).flat_map(|r| &r.inputs);
    let hint = match shown.any(|i| i.choice) {
        true => "Click a component to choose its material, a name for all about it",
        false => "Click a name for all about it",
    };
    let width = |words: &str, size| widgets::text_width(words, size);
    if width(says, theme::BODY) + width(hint, theme::SMALL) + 24 < top.w as i32 {
        out.push(label(
            top,
            Align::Right,
            theme::SMALL,
            theme::TEXT_DIM,
            hint,
        ));
    }
    for (of, r) in tabs(view, panel) {
        let busy = recipes_in(view, of).any(|r| r.queued > 0 || r.keep > 0);
        let word = tab_word(of, busy);
        let hovered = cursor.is_some_and(|(x, y)| r.contains(x, y));
        out.extend(button(r, &word, Look::on(of == tab), hovered));
    }
    for (i, recipe) in recipes_in(view, tab).enumerate() {
        let r = rows.at(i);
        let edge = match i == selected {
            true => theme::ACCENT_EDGE,
            false => theme::EDGE,
        };
        out.push(boxed(r, theme::WELL, edge));
        let on = buttons(r, recipe);
        let second = on[3].0;
        // What it makes and how many there are, the skill it takes; the runs
        // queued.
        let made = icons.named(recipe.output.item, &recipe.output.name);
        let (skill, level) = recipe.skill;
        let name = Rich::from(format!("{} ", recipe.output.count))
            .then(&made)
            .plain(&format!(" ({})  ·  {skill:?} {level}", recipe.output.have));
        let name = match recipe.boost {
            None => name,
            Some((boost, secs)) => {
                let does = format!("{} for {} min", boost_words(boost), secs / 60);
                name.plain("  ·  ").ink(Ink::Good, &does)
            }
        };
        let words = makes_line(r, recipe);
        out.push(label(words, Align::Left, theme::BODY, theme::TEXT, name));
        if recipe.queued > 0 {
            let queued = format!("Queued {}", recipe.queued);
            out.push(label(words, Align::Right, theme::BODY, theme::GOOD, queued));
        }
        // What it takes; how many to keep.
        let mut takes = Rich::from(FROM);
        for (n, item) in recipe.inputs.iter().enumerate() {
            let joined = if n > 0 { takes.plain(AND) } else { takes };
            takes = joined.then(&input(item));
        }
        let words = takes_line(r, recipe);
        let dim = theme::TEXT_DIM;
        out.push(label(words, Align::Left, theme::SMALL, dim, takes));
        let keep = match recipe.keep {
            0 => "Keep none".to_string(),
            n => format!("Keep {n}"),
        };
        let words = Rect::new(second.x - 98, second.y, 90, LINE);
        let color = if recipe.keep > 0 { theme::GOOD } else { dim };
        out.push(label(words, Align::Right, theme::SMALL, color, keep));
        for (at, word, _, live) in on {
            let look = if live { Look::Normal } else { Look::Off };
            let hovered = live && cursor.is_some_and(|(x, y)| at.contains(x, y));
            out.extend(button(at, &word, look, hovered));
        }
    }
    out.push(UiElement::Shape(open_over(panel)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::demo_scene::STATION_FABRICATOR as AT;
    use crate::game::world::Position;
    use crate::game::GameEngine;

    const WIN: (u32, u32) = (1280, 720);

    fn view(engine: &GameEngine) -> FabricatorView {
        let at = Position::primary(AT.0, AT.1);
        engine.fabricator_view(at).expect("the station has one")
    }

    /// The middle of the button that does `does`.
    fn on(view: &FabricatorView, does: FabHit) -> (i32, i32) {
        let (_, rows) = panel(view, FabTab::Parts, WIN);
        let mut all = view.recipes.iter().enumerate();
        let found = all.find_map(|(i, r)| {
            let mut all = buttons(rows.at(i), r).into_iter();
            all.find(|b| b.2 == does)
        });
        let r = found.expect("a button does that").0;
        r.centre()
    }

    fn texts(view: &FabricatorView) -> Vec<Rich> {
        let icons = ItemIcons::default();
        let drawn = fabricator_elements(view, &icons, WIN, (FabTab::Parts, 0), None);
        let texts = drawn.into_iter().filter_map(|e| match e {
            UiElement::Label { text, .. } => Some(text),
            _ => None,
        });
        texts.collect()
    }

    #[test]
    fn its_buttons_say_what_they_do() {
        let mut engine = GameEngine::new_demo_scene();
        let seen = view(&engine);
        let coil = &seen.recipes[0];
        let hit = |v: &FabricatorView, at| fabricator_hit(v, FabTab::Parts, WIN, at);
        for does in [
            FabHit::Queue(coil.id, 1),
            FabHit::Queue(coil.id, 5),
            FabHit::Keep(coil.id, coil.output.count),
        ] {
            assert_eq!(hit(&seen, on(&seen, does)), does);
        }
        // With nothing queued there is nothing to clear.
        let clear = FabHit::Clear(coil.id);
        assert_eq!(hit(&seen, on(&seen, clear)), FabHit::Panel);
        engine.queue_fabrication(seen.at, coil.id, 2);
        let queued = view(&engine);
        assert_eq!(hit(&queued, on(&queued, clear)), clear);
        assert!(texts(&queued).iter().any(|t| **t == *"Queued 2"));
        assert_eq!(hit(&seen, (2, 2)), FabHit::Outside);
    }

    #[test]
    fn each_tab_fits_the_window_and_shows_its_own() {
        let engine = GameEngine::new_demo_scene();
        let seen = view(&engine);
        for (win, columns) in [(WIN, 1), ((2560, 1369), 2)] {
            let (panel, _) = panel(&seen, FabTab::Parts, win);
            assert!(panel.y >= 0 && panel.bottom() <= win.1 as i32, "{panel:?}");
            assert!(panel.w as i32 >= Rows::width(columns, W));
            for (tab, r) in tabs(&seen, panel) {
                let word = widgets::text_width(&tab_word(tab, true), theme::BODY);
                assert!(word + 12 <= r.w as i32, "{tab:?}");
                assert!(r.right() <= panel.right() - theme::PAD, "{tab:?}");
                let (_, rows) = super::panel(&seen, tab, win);
                let hit = |at| fabricator_hit(&seen, tab, win, at);
                assert_eq!(hit(r.centre()), FabHit::Tab(tab));
                for (i, recipe) in recipes_in(&seen, tab).enumerate() {
                    let r = rows.at(i);
                    assert!(panel.contains(r.x, r.y) && r.bottom() < panel.bottom());
                    let queue = buttons(r, recipe)[0].0.centre();
                    assert_eq!(hit(queue), FabHit::Queue(recipe.id, 1));
                }
            }
        }
    }

    #[test]
    fn a_click_on_a_component_chooses_its_material() {
        let engine = GameEngine::new_demo_scene();
        let seen = view(&engine);
        let (_, rows) = super::panel(&seen, FabTab::Weapons, WIN);
        let rifle = recipes_in(&seen, FabTab::Weapons).nth(2).unwrap();
        let hit = |r: Rect| fabricator_hit(&seen, FabTab::Weapons, WIN, r.centre());
        let parts = inputs(rows.at(2), rifle);
        assert_eq!(parts.len(), 3);
        for (part, r) in parts {
            assert_eq!(hit(r), FabHit::Choose(rifle.id, part.item));
        }
        assert_eq!(hit(made_name(rows.at(2), rifle)), FabHit::About(106));
        // Plain sheets are always the same.
        let vest = recipes_in(&seen, FabTab::Weapons).last().unwrap();
        for (part, r) in inputs(rows.at(6), vest) {
            assert_eq!(hit(r), FabHit::About(part.item));
        }
    }

    #[test]
    fn what_there_is_too_little_of_stands_out() {
        let engine = GameEngine::new_demo_scene();
        let mut seen = view(&engine);
        assert!(seen.recipes[..2].iter().all(FabRecipe::affordable));
        seen.recipes.truncate(2);
        seen.recipes[1].inputs[0].have = 1;
        let warned: Vec<String> = texts(&seen)
            .iter()
            .flat_map(|t| t.words().into_iter().map(|(i, w)| (i, w.to_string())))
            .filter(|(ink, _)| *ink == Ink::Warn)
            .map(|(_, w)| w)
            .collect();
        assert_eq!(warned, ["2 Steel Sheet (1)"]);
    }
}
