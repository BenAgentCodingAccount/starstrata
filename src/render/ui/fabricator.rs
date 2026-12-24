//! A fabricator's window: what it is doing, and each recipe with what a run
//! takes and there is of it, how many runs are queued and how many of what
//! it makes to keep in stock, with the buttons that change both.

use super::console::{frame, open_over};
use super::widgets::{self, boxed, button, label, Ink, Look, Rich};
use super::{theme, Align, ItemIcons, Rect, UiElement};
use crate::game::view::{FabItem, FabRecipe, FabricatorView};

const W: i32 = 720;
const ROW_H: i32 = 80;
const LINE: i32 = theme::BUTTON_H - 4;
/// What the line above the recipes takes.
const STATUS_H: i32 = 34;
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
    /// Queue this many more runs of a recipe.
    Queue(u16, u16),
    /// Take a recipe out of the queue.
    Clear(u16),
    /// Keep this many of what a recipe makes in stock.
    Keep(u16, u16),
}

fn panel(view: &FabricatorView, (w, h): (u32, u32)) -> Rect {
    let rows = view.recipes.len() as i32 * ROW_H;
    let high = theme::TITLE_H + STATUS_H + rows + theme::PAD;
    Rect::new((w as i32 - W) / 2, (h as i32 - high) / 2, W, high)
}

/// The box of recipe `i`.
fn row(panel: Rect, i: usize) -> Rect {
    let y = panel.y + theme::TITLE_H + STATUS_H + i as i32 * ROW_H;
    Rect::new(
        panel.x + theme::PAD,
        y,
        W - 2 * theme::PAD,
        ROW_H - theme::GAP,
    )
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

/// What of the window is at pixel `(x, y)`.
pub fn fabricator_hit(view: &FabricatorView, win: (u32, u32), (x, y): (i32, i32)) -> FabHit {
    let panel = panel(view, win);
    if !panel.contains(x, y) {
        return FabHit::Outside;
    }
    if widgets::close_button(panel).contains(x, y) {
        return FabHit::Close;
    }
    let mut all = view.recipes.iter().enumerate();
    let found = all.find_map(|(i, recipe)| {
        let mut on = buttons(row(panel, i), recipe).into_iter();
        on.find(|(r, _, _, live)| *live && r.contains(x, y))
    });
    found.map_or(FabHit::Panel, |(_, _, does, _)| does)
}

/// `count name (have)`, a count there is too little for standing out.
fn input(item: &FabItem) -> Rich {
    let words = format!("{} {} ({})", item.count, item.name, item.have);
    match item.have < u32::from(item.count) {
        true => Rich::inked(words, Ink::Warn),
        false => words.into(),
    }
}

/// The window, recipe `selected` lit, what is under `cursor` brighter.
pub fn fabricator_elements(
    view: &FabricatorView,
    icons: &ItemIcons,
    win: (u32, u32),
    selected: usize,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let panel = panel(view, win);
    let mut out = frame(panel, "Fabricator", "IND-2", cursor);
    let top = Rect::new(
        panel.x + theme::PAD,
        panel.y + theme::TITLE_H,
        W - 2 * theme::PAD,
        STATUS_H,
    );
    let says = view.says.as_str();
    out.push(label(top, Align::Left, theme::BODY, theme::TEXT_DIM, says));
    for (i, recipe) in view.recipes.iter().enumerate() {
        let r = row(panel, i);
        let edge = match i == selected {
            true => theme::ACCENT_EDGE,
            false => theme::EDGE,
        };
        out.push(boxed(r, theme::WELL, edge));
        let on = buttons(r, recipe);
        let line = |y: i32, end: i32| Rect::new(r.x + 10, y, end - r.x - 18, LINE);
        let (first, second) = (on[0].0, on[3].0);
        // What it makes and how many there are; the runs queued.
        let made = icons.named(recipe.output.item, &recipe.output.name);
        let name = Rich::from(format!("{} ", recipe.output.count))
            .then(&made)
            .plain(&format!(" ({})", recipe.output.have));
        let words = line(first.y, first.x);
        out.push(label(words, Align::Left, theme::BODY, theme::TEXT, name));
        if recipe.queued > 0 {
            let queued = format!("Queued {}", recipe.queued);
            out.push(label(words, Align::Right, theme::BODY, theme::GOOD, queued));
        }
        // What it takes; how many to keep.
        let mut takes = Rich::from("From ");
        for (n, item) in recipe.inputs.iter().enumerate() {
            let joined = if n > 0 { takes.plain(", ") } else { takes };
            takes = joined.then(&input(item));
        }
        let (skill, level) = recipe.skill;
        let takes = takes.plain(&format!("  ·  {skill:?} {level}"));
        let words = line(second.y, second.x - 90);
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
        let panel = panel(view, WIN);
        let mut rows = view.recipes.iter().enumerate();
        let found = rows.find_map(|(i, r)| {
            let mut all = buttons(row(panel, i), r).into_iter();
            all.find(|b| b.2 == does)
        });
        let r = found.expect("a button does that").0;
        r.centre()
    }

    fn texts(view: &FabricatorView) -> Vec<Rich> {
        let icons = ItemIcons::default();
        let drawn = fabricator_elements(view, &icons, WIN, 0, None);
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
        let hit = |v: &FabricatorView, at| fabricator_hit(v, WIN, at);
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
    fn what_there_is_too_little_of_stands_out() {
        let engine = GameEngine::new_demo_scene();
        let mut seen = view(&engine);
        assert!(seen.recipes.iter().all(FabRecipe::affordable));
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
