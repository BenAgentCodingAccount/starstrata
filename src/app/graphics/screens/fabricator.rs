//! A fabricator's window as a screen: what to make and of what is chosen
//! here, and told to the fabricator with a button. The game goes on behind
//! it, and it closes with the fabricator gone.

use std::collections::HashMap;

use starstrata::game::fabricator::{Kept, Maker, Order, Pick, MOST_KEPT, MOST_RUNS};
use starstrata::game::world::Position;
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::sheet::Sheet;
use starstrata::render::ui::widgets::Tooltip;
use starstrata::render::ui::{
    craft_tip, fabricator_area, fabricator_sheet, line_of, listed, queue_lines, FabArea, FabField,
    FabHit, FabWindow, ItemIcons, RankedKind, TableHit, TableState, UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, ItemScreen, Outcome, Screen};
use crate::app::graphics::state::UiState;

/// The most letters searched for.
const SEARCH_LEN: usize = 24;

/// What was chosen last for each recipe, to choose again, and which were
/// shown, the last one last.
#[derive(Default)]
pub(in crate::app::graphics) struct LastMade {
    of: HashMap<u16, (Vec<Pick>, Maker)>,
    shown: Vec<u16>,
}

/// The window of the fabricator at `at`.
pub(in crate::app::graphics) struct FabricatorScreen {
    at: Position,
    icons: ItemIcons,
    search: String,
    typing: Option<(FabField, String)>,
    recipe: u16,
    picks: Vec<Pick>,
    slot: usize,
    table: TableState,
    maker: Maker,
    amount: u16,
    /// Whether it is chosen what the kept ones are made of.
    keeping: bool,
    first_item: usize,
    first_line: usize,
    cursor: Option<(i32, i32)>,
}

impl FabricatorScreen {
    /// The window of the player's fabricator at `at`, if there is one, as it
    /// was `last`.
    pub fn open(engine: &GameEngine, at: Position, last: &LastMade) -> Option<Self> {
        let view = engine.fabricator_view(at)?;
        let its = |id: &&u16| view.recipes.iter().any(|r| r.id == **id);
        let shown = last.shown.iter().rev().find(its).copied();
        let recipe = shown.or(listed(&view, "").first().map(|r| r.id))?;
        let mut screen = Self {
            at,
            icons: ItemIcons::of(engine.defs()),
            search: String::new(),
            typing: None,
            recipe,
            picks: Vec::new(),
            slot: 0,
            table: TableState::default(),
            maker: Maker::Best,
            amount: 1,
            keeping: false,
            first_item: 0,
            first_line: 0,
            cursor: None,
        };
        screen.show(recipe, engine, last);
        screen.reveal(engine);
        Some(screen)
    }

    /// Show `recipe`, with what was chosen for it last where there is still
    /// some.
    pub fn show(&mut self, recipe: u16, engine: &GameEngine, last: &LastMade) {
        self.recipe = recipe;
        self.picks = engine.usual_picks(recipe).unwrap_or_default();
        self.maker = engine.usual_maker(recipe);
        (self.slot, self.amount, self.keeping) = (0, 1, false);
        self.table = TableState::default();
        let Some(slots) = engine.defs().fabricator.recipe(recipe).map(|r| &r.slots) else {
            return;
        };
        if let Some((picks, maker)) = last.of.get(&recipe) {
            self.maker = *maker;
            let old = picks.iter().zip(slots).zip(&mut self.picks);
            for ((&pick, slot), now) in old {
                let there = match pick {
                    Pick::This(ware) => engine.owned_of(ware) >= u32::from(slot.count),
                    Pick::Any(_) => false,
                };
                if there {
                    *now = pick;
                }
            }
        }
        let asks = |s| engine.defs().slot_asks_which(s);
        self.slot = slots.iter().position(asks).unwrap_or(0);
    }

    /// Have the list show the recipe chosen.
    pub fn reveal(&mut self, engine: &GameEngine) {
        const ABOVE: usize = 6;
        if let Some(view) = engine.fabricator_view(self.at) {
            let line = line_of(&view, &self.search, self.recipe);
            self.first_item = line.saturating_sub(ABOVE);
        }
    }

    /// Choose for slot `slot`.
    pub fn pick_slot(&mut self, slot: usize) {
        self.slot = slot;
        self.table = TableState::default();
    }

    /// All it shows now.
    fn window(&self, engine: &GameEngine) -> Option<FabWindow> {
        let view = engine.fabricator_view(self.at)?;
        let defs = engine.defs();
        let recipe = view.recipes.iter().position(|r| r.id == self.recipe);
        // The slot says which component it is; what of is all there is to add.
        let slots = defs.fabricator.recipe(self.recipe).map(|r| &r.slots[..]);
        let exact = |i: usize| slots.and_then(|s| s.get(i)?.exact()).is_some();
        let name = |i: usize, pick: &Pick| match *pick {
            Pick::This(ware) if exact(i) => engine.ware_made_of(ware),
            Pick::This(ware) => engine.ware_name(ware),
            Pick::Any(item) => defs.item_name(item).to_string(),
        };
        let kept = recipe.and_then(|i| view.recipes[i].kept.as_ref());
        let ranked = kept.filter(|_| self.keeping).map(|kept| {
            let kinds = engine.recipe_kinds(self.recipe, self.slot);
            let list = kept.lists.get(self.slot).map_or(&[][..], |l| l);
            ranked(kinds, list)
        });
        let preview = engine.recipe_preview(self.at, self.recipe, &self.picks, self.maker);
        Some(FabWindow {
            recipe,
            search: self.search.clone(),
            typing: self.typing.clone(),
            picks: (self.picks.iter().enumerate())
                .map(|(i, p)| (*p, name(i, p)))
                .collect(),
            slot: self.slot,
            choices: engine.recipe_choices(self.at, self.recipe, self.slot),
            table: self.table,
            maker: self.maker,
            makers: engine.recipe_makers(self.at, self.recipe),
            preview: preview.unwrap_or_default(),
            amount: self.amount,
            ranked,
            first_item: self.first_item,
            first_line: self.first_line,
            view,
        })
    }

    fn sheet(&self, engine: &GameEngine, win: (u32, u32)) -> Option<(FabWindow, Sheet<FabHit>)> {
        let window = self.window(engine)?;
        let sheet = fabricator_sheet(&window, &self.icons, win, self.cursor);
        Some((window, sheet))
    }

    fn hit_at(&self, at: (f32, f32), engine: &GameEngine, win: (u32, u32)) -> FabHit {
        let sheet = self.sheet(engine, win);
        let hit = sheet.and_then(|(_, sheet)| sheet.at((at.0 as i32, at.1 as i32)));
        hit.unwrap_or(FabHit::Outside)
    }

    /// How good ones of what is under the mouse come about.
    fn tip(&self, engine: &GameEngine, window: &FabWindow, hit: FabHit) -> Option<Tooltip> {
        let defs = engine.defs();
        let makes = window.shown()?.item;
        let (kind, note) = match hit {
            FabHit::About(kind) => (kind, "Click for all about it"),
            FabHit::Table(TableHit::Take(ware)) => (ware.item, "Click to use it"),
            FabHit::Slot(i) => (window.picks.get(i)?.0.item(), ""),
            _ => return None,
        };
        let effects = defs.crafting.gear(makes).map(|g| &g.effects[..]);
        let into = effects.map(|e| (defs.item_name(makes), e));
        craft_tip(defs, kind, into.filter(|_| kind != makes), note)
    }

    /// Up or down, by a key or the wheel: what is under the mouse moves.
    fn step(&mut self, down: bool, engine: &GameEngine, win: (u32, u32), last: &LastMade) {
        let by = |n: usize| if down { n + 1 } else { n.saturating_sub(1) };
        let area = self.cursor.map(|at| fabricator_area(win, at));
        match area {
            Some(FabArea::Queue) => {
                let count = engine.fabricator_view(self.at).map_or(0, |v| v.queue.len());
                self.first_line = by(self.first_line).min(count.saturating_sub(queue_lines(win)));
            }
            Some(FabArea::Table) if !self.keeping => {
                let choices = engine.recipe_choices(self.at, self.recipe, self.slot);
                let count = choices.map_or(0, |c| c.rows.len());
                self.table.first = by(self.table.first).min(count.saturating_sub(1));
            }
            Some(FabArea::Items) => self.first_item = by(self.first_item).min(self.longest(engine)),
            _ => self.next_recipe(down, engine, last),
        }
    }

    /// How far down the items can start: with headings, about as many as
    /// there are.
    fn longest(&self, engine: &GameEngine) -> usize {
        let view = engine.fabricator_view(self.at);
        view.map_or(0, |v| listed(&v, &self.search).len())
    }

    fn next_recipe(&mut self, down: bool, engine: &GameEngine, last: &LastMade) {
        let Some(view) = engine.fabricator_view(self.at) else {
            return;
        };
        let all = listed(&view, &self.search);
        let now = all.iter().position(|r| r.id == self.recipe);
        let to = match (now, down) {
            (None, _) => 0,
            (Some(i), true) => (i + 1).min(all.len() - 1),
            (Some(i), false) => i.saturating_sub(1),
        };
        if let Some(recipe) = all.get(to) {
            self.show(recipe.id, engine, last);
            self.reveal(engine);
        }
    }

    /// The next slot there is something to choose for, or the one before.
    fn next_slot(&mut self, forward: bool, engine: &GameEngine) {
        let defs = engine.defs();
        let Some(recipe) = defs.fabricator.recipe(self.recipe) else {
            return;
        };
        let count = recipe.slots.len();
        let by = if forward { 1 } else { count - 1 };
        self.pick_slot((self.slot + by) % count);
    }

    /// A key while something is typed into. Returns whether it was one for
    /// that.
    fn type_in(&mut self, input: StarstrataInput, cx: &mut Cx) -> bool {
        use StarstrataInput as I;
        let Some((field, words)) = &mut self.typing else {
            return false;
        };
        let words = match field {
            FabField::Search => &mut self.search,
            _ => words,
        };
        match input {
            I::TextChar(c) => {
                let fits = match field {
                    FabField::Search => words.chars().count() < SEARCH_LEN,
                    _ => c.is_ascii_digit() && words.len() < 4,
                };
                if fits {
                    words.push(c);
                }
            }
            I::TextBackspace => drop(words.pop()),
            I::Confirm | I::Back => {
                self.typed(input == I::Confirm, cx);
                return true;
            }
            _ => return false,
        }
        self.first_item = 0;
        true
    }

    /// Typing is over: take the number, if `kept` and there is one.
    fn typed(&mut self, kept: bool, cx: &mut Cx) {
        let Some((field, words)) = self.typing.take() else {
            return;
        };
        let number = words.parse::<u16>().ok().filter(|_| kept);
        match (field, number) {
            (FabField::Amount, Some(n)) => self.amount = n.clamp(1, MOST_RUNS),
            (FabField::Kept, Some(n)) => self.keep(n, cx),
            (FabField::Runs(line), Some(n)) => cx.engine.set_fabrication_runs(self.at, line, n),
            (FabField::Search, _) if !kept => self.search.clear(),
            _ => {}
        }
    }

    /// The order the window describes.
    fn order(&self) -> Order {
        Order {
            recipe: self.recipe,
            runs: self.amount,
            picks: self.picks.clone(),
            maker: self.maker,
            plan: None,
        }
    }

    /// Queue what is chosen.
    fn add(&mut self, cx: &mut Cx) {
        cx.engine.order_fabrication(self.at, self.order());
        let count = cx
            .engine
            .fabricator_view(self.at)
            .map_or(0, |v| v.queue.len());
        self.first_line = count.saturating_sub(queue_lines(win(cx.backend)));
        self.amount = 1;
    }

    /// Keep `count` in stock: made of what they are now, or, new, of what is
    /// chosen.
    fn keep(&mut self, count: u16, cx: &mut Cx) {
        let engine = &mut *cx.engine;
        let kept = self.kept(engine);
        let kept = kept.or_else(|| engine.kept_of(self.recipe, &self.picks, self.maker));
        if let Some(kept) = kept {
            let count = count.min(MOST_KEPT);
            self.keeping &= count > 0;
            engine.keep_in_stock(self.at, Kept { count, ..kept });
        }
    }

    fn kept(&self, engine: &GameEngine) -> Option<Kept> {
        let view = engine.fabricator_view(self.at)?;
        view.recipes.into_iter().find(|r| r.id == self.recipe)?.kept
    }

    /// Change the list of what the kept ones are made of for the slot shown.
    fn change_list(&mut self, cx: &mut Cx, change: impl FnOnce(&mut Vec<u16>)) {
        if let Some(mut kept) = self.kept(cx.engine) {
            if let Some(list) = kept.lists.get_mut(self.slot) {
                change(list);
                cx.engine.keep_in_stock(self.at, kept);
            }
        }
    }

    /// The next who may make it: the best, anyone, then each by name.
    fn next_maker(&mut self, forward: bool, engine: &GameEngine) {
        let makers = engine.recipe_makers(self.at, self.recipe).into_iter();
        let named = makers.map(|m| Maker::This(m.id));
        let all: Vec<Maker> = [Maker::Best, Maker::Anyone]
            .into_iter()
            .chain(named)
            .collect();
        let now = all.iter().position(|&m| m == self.maker).unwrap_or(0);
        let by = if forward { 1 } else { all.len() - 1 };
        self.maker = all[(now + by) % all.len()];
    }

    fn remember(&self, ui: &mut UiState) {
        let chosen = (self.picks.clone(), self.maker);
        ui.last_made.of.insert(self.recipe, chosen);
        ui.last_made.shown.retain(|&r| r != self.recipe);
        ui.last_made.shown.push(self.recipe);
    }

    fn act(&mut self, hit: FabHit, win: (u32, u32), cx: &mut Cx) -> Outcome {
        match hit {
            FabHit::Outside | FabHit::Close => return Outcome::Close,
            FabHit::Panel => {}
            FabHit::Type(field) => self.typing = Some((field, String::new())),
            FabHit::ClearSearch => self.search.clear(),
            FabHit::Recipe(recipe) => self.show(recipe, cx.engine, &cx.ui.last_made),
            FabHit::About(kind) => {
                let screen = ItemScreen::of_kind(cx.engine, kind);
                cx.ui.screens.push(screen);
            }
            FabHit::Slot(slot) => self.pick_slot(slot),
            FabHit::Table(TableHit::Sort(by)) => self.table.sort_by(by),
            // What is made here is made of what there is.
            FabHit::Table(TableHit::Make(_)) => {}
            FabHit::Table(TableHit::Take(ware)) => {
                if let Some(pick) = self.picks.get_mut(self.slot) {
                    *pick = Pick::This(ware);
                }
            }
            FabHit::Toggle(kind) => self.change_list(cx, |list| {
                match list.iter().position(|&k| k == kind) {
                    // The last one stays: it has to be made of something.
                    Some(i) if list.len() > 1 => drop(list.remove(i)),
                    Some(_) => {}
                    None => list.push(kind),
                }
            }),
            FabHit::Raise(kind) => self.change_list(cx, |list| {
                if let Some(i @ 1..) = list.iter().position(|&k| k == kind) {
                    list.swap(i, i - 1);
                }
            }),
            FabHit::Maker(forward) => self.next_maker(forward, cx.engine),
            FabHit::Amount(n) => self.amount = n.clamp(1, MOST_RUNS),
            FabHit::Add => self.add(cx),
            FabHit::Keep(count) => self.keep(count, cx),
            FabHit::KeptOf => self.keeping = !self.keeping,
            FabHit::Runs(line, n) => cx.engine.set_fabrication_runs(self.at, line, n),
            FabHit::Up(line) => cx.engine.move_fabrication(self.at, line, true),
            FabHit::Down(line) => cx.engine.move_fabrication(self.at, line, false),
            FabHit::Remove(line) => {
                cx.engine.set_fabrication_runs(self.at, line, 0);
                self.step(false, cx.engine, win, &cx.ui.last_made);
            }
        }
        self.remember(cx.ui);
        Outcome::Stay
    }

    /// What a key does: Enter queues what is chosen, up and down go through
    /// the items, left and right through the slots.
    fn key(&mut self, input: StarstrataInput, win: (u32, u32), cx: &mut Cx) -> FabHit {
        use StarstrataInput as I;
        match input {
            I::Back | I::Interact => return FabHit::Close,
            I::Confirm => return FabHit::Add,
            I::Up | I::FaceUp => self.step(false, cx.engine, win, &cx.ui.last_made),
            I::Down | I::FaceDown => self.step(true, cx.engine, win, &cx.ui.last_made),
            I::Right | I::FaceRight => self.next_slot(true, cx.engine),
            I::Left | I::FaceLeft => self.next_slot(false, cx.engine),
            _ => {}
        }
        FabHit::Panel
    }
}

/// `kinds` with their places on `list`, those on it first.
fn ranked(kinds: Vec<(u16, String, u32)>, list: &[u16]) -> Vec<RankedKind> {
    let place = |kind: u16| list.iter().position(|&k| k == kind);
    let line = |(item, name, have)| RankedKind {
        item,
        name,
        have,
        place: place(item),
    };
    let mut all: Vec<RankedKind> = kinds.into_iter().map(line).collect();
    all.sort_by_key(|k| (k.place.is_none(), k.place, std::cmp::Reverse(k.have)));
    all
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

impl Screen for FabricatorScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let win = win(backend);
        let Some((window, sheet)) = self.sheet(engine, win) else {
            return Vec::new();
        };
        let hit = self.cursor.and_then(|at| Some((at, sheet.at(at)?)));
        let mut out = sheet.ui;
        if let Some((at, hit)) = hit {
            let tip = self.tip(engine, &window, hit);
            out.extend(tip.map_or(Vec::new(), |t| t.at_pointer(at, win)));
        }
        out
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        match self.hit_at(at, engine, win(backend)) {
            FabHit::Outside => MenuHit::Outside,
            FabHit::Close => MenuHit::Close,
            _ => MenuHit::Panel,
        }
    }

    fn point(&mut self, at: (f32, f32), _: &GameEngine, _: &mut RenderBackend) {
        self.cursor = Some((at.0 as i32, at.1 as i32));
    }

    fn wants_text(&self) -> bool {
        self.typing.is_some()
    }

    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        let win = win(cx.backend);
        let hit = match click {
            Some(at) => {
                let hit = self.hit_at(at, cx.engine, win);
                // A click elsewhere takes what was typed.
                self.typed(true, cx);
                hit
            }
            None if self.type_in(input, cx) => FabHit::Panel,
            None => self.key(input, win, cx),
        };
        self.act(hit, win, cx)
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }

    fn stale(&self, engine: &GameEngine) -> bool {
        !engine.is_players_fabricator(self.at)
    }
}

#[cfg(test)]
mod tests;
