//! The build window as a screen ([`starstrata::render::ui::PaletteView`] is
//! how it looks, [`contents`] what is in it). With nobody possessed, picking
//! a thing takes it in hand ([`super::build_mode`]); beside someone possessed,
//! it lists what can be done with the tile before them, and picking has them
//! do it.
//!
//! The mouse and the arrow keys move one mark, which the details at the right
//! are of. A click or Enter picks.

mod contents;

use std::collections::HashMap;

use starstrata::game::blueprint::designate::Plan;
use starstrata::game::construction::SiteAction;
use starstrata::game::defs::{Defs, PaintColorId};
use starstrata::game::facing;
use starstrata::game::world::{Heading, PlayerCommand, TileShape};
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::snapshot::SiteMenuRow;
use starstrata::render::ui::widgets::{Ink, Rich};
use starstrata::render::ui::{
    build_hint, next_shape, palette_elements, palette_hit, palette_step, shape_picked,
};
use starstrata::render::ui::{Card, Detail, PaletteHit, PaletteView, UiElement};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::build_mode::{BuildMode, BuildTool, Stencil};
use super::screens::{Cx, MaterialScreen, Outcome, Purpose, Screen, WordsScreen};
use contents::{Entry, Pick, Tab};

/// The most that a search shows.
const MOST_FOUND: usize = 18;
/// The longest search.
const SEARCH_LEN: usize = 20;

/// The open build window.
pub(super) struct BuildPalette {
    tabs: Vec<Tab>,
    tab: usize,
    /// The one pointed at, of [`Self::shown`].
    selected: usize,
    search: String,
    /// Keys go to the search box.
    typing: bool,
    /// How many of each kind of item there are to build with.
    stock: HashMap<u16, u32>,
    /// The paint colours, and which is chosen.
    colors: Vec<(String, (u8, u8, u8))>,
    color: usize,
    /// The shape walls and windows are built in.
    shape: Option<TileShape>,
    /// It is about the tile before the possessed person.
    beside: bool,
    /// The thing R turned there, and which way.
    turned: Option<(usize, Heading)>,
    /// The mouse, in framebuffer pixels.
    cursor: Option<(i32, i32)>,
}

impl BuildPalette {
    /// For planning, with what `engine`'s player has to build with now, and
    /// the paint colour last chosen, `color`.
    pub fn open(engine: &GameEngine, color: Option<PaintColorId>) -> Self {
        let kinds = engine.resources().into_iter().flat_map(|c| c.rows);
        let stock = kinds.map(|r| (r.item, r.owned.available())).collect();
        let defs = engine.defs();
        let colors = &defs.paint.colors;
        let chosen = colors.iter().position(|c| Some(c.id) == color);
        let chosen = chosen.unwrap_or(0);
        let id = colors.get(chosen).map_or(PaintColorId(0), |c| c.id);
        Self {
            colors: colors.iter().map(|c| (c.name.clone(), c.color)).collect(),
            color: chosen,
            ..Self::with(contents::all(defs, id), with_plating(defs, stock))
        }
    }

    /// With the makes chosen that were last time, `last` ([`BuildMode::makes`]).
    pub fn choosing(mut self, last: &[SiteAction]) -> Self {
        let entries = self.tabs.iter_mut().flat_map(|t| &mut t.groups);
        for entry in entries.flat_map(|g| &mut g.entries) {
            let known = |e: &Entry| e.builds_or_lays().is_some_and(|a| last.contains(&a));
            entry.make = entry.makes.iter().position(known).unwrap_or(0);
        }
        self
    }

    /// For the possessed person, who can do `rows` to a tile with what they
    /// carry. On the first category with something in it.
    pub fn beside(engine: &GameEngine, rows: &[SiteMenuRow]) -> Self {
        let mut stock = HashMap::new();
        for item in engine.player().iter().flat_map(|&p| engine.carried_list(p)) {
            *stock.entry(item.kind).or_default() += u32::from(item.count);
        }
        let tabs = contents::at_tile(engine.defs(), rows);
        let first = tabs.iter().position(|t| !t.groups.is_empty());
        Self {
            tab: first.unwrap_or(0),
            beside: true,
            ..Self::with(tabs, with_plating(engine.defs(), stock))
        }
    }

    /// [`Self::open`] on the thing called `name`: for a picture.
    #[cfg(test)]
    pub fn showing(engine: &GameEngine, name: &str) -> Self {
        let mut open = Self::open(engine, None);
        let has = |t: &Tab| t.entries().position(|e| e.name == name);
        let found = (open.tabs.iter().enumerate()).find_map(|(i, t)| Some((i, has(t)?)));
        (open.tab, open.selected) = found.expect("there is one");
        open
    }

    fn with(tabs: Vec<Tab>, stock: HashMap<u16, u32>) -> Self {
        Self {
            tabs,
            tab: 0,
            selected: 0,
            search: String::new(),
            typing: false,
            stock,
            colors: Vec::new(),
            color: 0,
            shape: None,
            beside: false,
            turned: None,
            cursor: None,
        }
    }

    /// The headings shown, with the things under each: the category's, or
    /// all that the search finds.
    fn shown(&self) -> Vec<(String, Vec<&Entry>)> {
        let search = self.search.trim().to_lowercase();
        if search.is_empty() {
            let groups = self.tabs[self.tab].groups.iter();
            let shown = groups.map(|g| (g.name.clone(), g.entries.iter().collect()));
            return shown.collect();
        }
        let words: Vec<&str> = search.split_whitespace().collect();
        let has = |text: &str| {
            let text = text.to_lowercase();
            let starts = |word| {
                let mut all = text.split(|c: char| !c.is_alphanumeric());
                all.any(|w| w.starts_with(word))
            };
            words.iter().all(|&word| starts(word))
        };
        // By name first: what a thing says of others comes after it.
        let found = |by: &dyn Fn(&Tab, &Entry) -> bool| {
            let all = self
                .tabs
                .iter()
                .flat_map(|t| t.entries().map(move |e| (t, e)));
            all.filter(|(t, e)| by(t, e))
                .map(|(_, e)| e)
                .collect::<Vec<_>>()
        };
        let is_named = |e: &Entry| has(&e.name) || e.makes.iter().any(|m| has(&m.name));
        let named = found(&|_, e| is_named(e));
        let about = found(&|t, e| !is_named(e) && has(&format!("{} {}", t.name, e.about)));
        let mut room = MOST_FOUND;
        let mut out = Vec::new();
        for (name, mut entries) in [("Found", named), ("Has to do with it", about)] {
            entries.truncate(room);
            room -= entries.len();
            if !entries.is_empty() {
                out.push((name.to_string(), entries));
            }
        }
        out
    }

    /// The card pointed at.
    fn pointed(&self) -> Option<&Entry> {
        let mut all = self.shown().into_iter().flat_map(|(_, entries)| entries);
        all.nth(self.selected)
    }

    /// The thing pointed at: the make chosen on its card.
    fn picked(&self) -> Option<&Entry> {
        self.pointed().map(Entry::chosen)
    }

    /// Choose the `make`th make of what is pointed at, and remember it in
    /// `build`.
    fn choose_make(&mut self, make: usize, build: &mut BuildMode) {
        let Some(old) = self.pointed().filter(|e| make < e.makes.len()) else {
            return;
        };
        let known: Vec<_> = old.makes.iter().map(Entry::builds_or_lays).collect();
        build.makes.retain(|&a| !known.contains(&Some(a)));
        build.makes.extend(known[make]);
        let first = old.pick;
        let groups = self.tabs.iter_mut().flat_map(|t| &mut t.groups);
        for entry in groups.flat_map(|g| &mut g.entries) {
            if entry.pick == first {
                entry.make = make;
            }
        }
    }

    /// F: walls and windows in the next shape from now on.
    fn next_shape(&mut self, cx: &mut Cx) {
        let defs = cx.engine.defs();
        match self.picked().and_then(Entry::builds) {
            Some(action) if action.takes_shape(defs) => self.shape = next_shape(self.shape),
            _ => cx.ui.say("That comes in one shape"),
        }
    }

    /// What picking `entry` does, in the shape chosen if it has shapes.
    fn shaped(&self, defs: &Defs, pick: Pick) -> Pick {
        let shaped = |action: SiteAction| action.in_shape(defs, self.shape);
        match pick {
            Pick::Tool(BuildTool::Place(a)) => Pick::Tool(BuildTool::Place(shaped(a))),
            Pick::Do(PlayerCommand::PlaceSite { action }) => {
                let action = shaped(action);
                Pick::Do(PlayerCommand::PlaceSite { action })
            }
            other => other,
        }
    }

    fn show(&mut self, tab: usize) {
        self.tab = tab % self.tabs.len();
        self.search.clear();
        self.typing = false;
        self.selected = 0;
    }

    /// Paint in colour `i` from now on, and remember it in `build`.
    fn choose_color(&mut self, i: usize, defs: &Defs, build: &mut BuildMode) {
        let Some(color) = defs.paint.colors.get(i) else {
            return;
        };
        self.color = i;
        build.color = Some(color.id);
        for tab in self.tabs.iter_mut().filter(|t| t.paints) {
            tab.groups = contents::brushes(defs, color.id);
        }
    }

    fn view(&self, defs: &Defs) -> PaletteView {
        let shown = self.shown();
        let searching = !self.search.trim().is_empty();
        let tabs = self.tabs.iter();
        let paints = !searching && self.tabs[self.tab].paints;
        let entries = shown.iter().flat_map(|(_, entries)| entries);
        PaletteView {
            tabs: tabs
                .map(|t| (t.name.clone(), !t.groups.is_empty()))
                .collect(),
            tab: (!searching).then_some(self.tab),
            search: self.search.clone(),
            typing: self.typing,
            groups: shown.iter().map(|(n, e)| (n.clone(), e.len())).collect(),
            cards: entries.map(|e| self.card(defs, e)).collect(),
            nothing: match (searching, self.beside) {
                (true, _) => "Nothing by that name".into(),
                (false, true) => "Nothing here goes on the tile in front".into(),
                (false, false) => String::new(),
            },
            swatches: if paints {
                self.colors.clone()
            } else {
                Vec::new()
            },
            swatch: self.color,
            selected: self.selected,
            detail: self.picked().map(|e| self.detail(defs, e)),
            beside: self.beside,
            shape: {
                let picked = self.picked().and_then(Entry::builds);
                let shaped = picked.filter(|a| a.takes_shape(defs));
                shaped.map(|_| self.shape)
            },
        }
    }

    fn have(&self, item: u16) -> u32 {
        self.stock.get(&item).copied().unwrap_or(0)
    }

    /// Whether there is too little of an item for `need` of it.
    fn short(&self, &(item, need): &(u16, u16)) -> bool {
        self.have(item) < u32::from(need)
    }

    fn card(&self, defs: &Defs, entry: &Entry) -> Card {
        let makes = entry.makes.iter();
        let makes = makes.map(|m| m.color.unwrap_or((255, 255, 255))).collect();
        let (make, entry) = (entry.make, entry.chosen());
        let short = entry.cost.iter().any(|c| self.short(c));
        // One kind of item by name; more are only counted, for room.
        let words = match entry.cost.len() {
            0 => entry.line.clone(),
            1 => (entry.cost.iter())
                .map(|&(id, n)| format!("{n} {}", thing(defs, id)))
                .collect(),
            n => format!("{n} materials"),
        };
        Card {
            name: entry.name.clone(),
            line: match short {
                true => Rich::inked(words, Ink::Warn),
                false => words.into(),
            },
            icon: entry.icon,
            short,
            makes,
            make,
        }
    }

    fn detail(&self, defs: &Defs, entry: &Entry) -> Detail {
        let needs = entry.cost.iter();
        let needs = needs.map(|&(id, n)| (thing(defs, id).into(), self.have(id), u32::from(n)));
        let asks = entry.builds().is_some_and(|action| {
            let asks = defs.build_asks(action);
            asks.iter().any(|a| defs.slot_asks_which(&a.slot))
        });
        Detail {
            name: entry.name.clone(),
            icon: entry.icon,
            about: entry.about.clone(),
            needs: needs.collect(),
            facts: entry.facts.clone(),
            hint: match entry.pick {
                Pick::Tool(_) if asks => {
                    "Click, then place it with the mouse and choose what to make it of".into()
                }
                Pick::Do(_) if asks => "Click, or press Enter, to choose what to make it of".into(),
                Pick::Tool(_) => "Click, then place it with the mouse".into(),
                Pick::Do(_) => "Click, or press Enter, to have it done".into(),
            },
        }
    }

    /// Pick what is pointed at.
    fn pick(&self, cx: &mut Cx) -> Outcome {
        let Some(entry) = self.picked() else {
            return Outcome::Stay;
        };
        let command = match self.shaped(cx.engine.defs(), entry.pick) {
            Pick::Tool(tool) => {
                if matches!(tool, BuildTool::Stencil(Stencil::Words { .. }, _)) {
                    let screen = WordsScreen::new(tool, &cx.ui.build.words);
                    cx.ui.screens.push(screen);
                    return Outcome::Close;
                }
                cx.ui.build.take(tool);
                return Outcome::Close;
            }
            Pick::Do(command) => command,
        };
        let plan = self.plan(cx.engine);
        if plan.as_ref().is_some_and(|p| !p.stands) {
            cx.ui.say("Its back must be against a hull wall");
            return Outcome::Stay;
        }
        if let Some((action, plan)) = self.builds().zip(plan.as_ref()) {
            let turned = self.turned();
            let purpose = Purpose::ByHand { turned };
            let of = (plan.at, action);
            let asks = MaterialScreen::open(cx.engine, of, purpose, &cx.ui.last_built, None);
            if let Some(screen) = asks {
                cx.ui.screens.push(screen);
                return Outcome::Close;
            }
        }
        if let Some(cost) = entry.cost.iter().find(|c| self.short(c)) {
            let (need, have) = (cx.engine.defs().cost_string(&[*cost]), self.have(cost.0));
            cx.ui.say(format!("That takes {need}: they carry {have}"));
            return Outcome::Stay;
        }
        let command = match (command, self.turned()) {
            (PlayerCommand::PlaceSite { action }, Some(facing)) => {
                PlayerCommand::PlaceTurned { action, facing }
            }
            _ => command,
        };
        cx.engine.enqueue(command);
        if plan.is_some_and(|p| p.front_blocked) {
            cx.ui
                .say("Front is blocked: turn it (R) or clear the way to use it");
        } else if let Some(hint) = build_hint(&command) {
            cx.ui.say(hint);
        }
        Outcome::Close
    }

    /// What is pointed at, on the tile before the person, if it builds
    /// something there.
    fn plan(&self, engine: &GameEngine) -> Option<Plan> {
        let action = self.builds()?.in_shape(engine.defs(), self.shape);
        engine.faced_plan(action, self.turned())
    }

    /// The way R turned what is pointed at; `None` as it sits by itself.
    fn turned(&self) -> Option<Heading> {
        let of_it = self.turned.filter(|t| t.0 == self.selected);
        of_it.map(|t| t.1)
    }

    /// R beside someone: turn what is pointed at, if it has a front.
    fn turn(&mut self, cx: &mut Cx) {
        let engine: &GameEngine = cx.engine;
        let picked = self.picked().and_then(Entry::builds);
        if picked.is_some_and(|a| a.takes_shape(engine.defs())) {
            match self.shape {
                Some(shape) => self.shape = Some(shape.next_turn()),
                None => cx
                    .ui
                    .say("Pick a shape first (F): a whole one looks the same every way"),
            }
            return;
        }
        // In hand it turns by the mouse, where it is seen.
        if !self.beside {
            return;
        }
        let faces = |turned| engine.faced_plan(self.builds()?, turned)?.facing;
        match faces(self.turned()).zip(faces(None)) {
            Some((shown, by_itself)) => {
                let next = facing::next(shown, by_itself);
                self.turned = next.map(|heading| (self.selected, heading));
            }
            None => cx.ui.say("That has no front to turn"),
        }
    }

    /// What picking the thing pointed at builds before the person.
    fn builds(&self) -> Option<SiteAction> {
        match self.picked()?.pick {
            Pick::Do(PlayerCommand::PlaceSite { action }) if action.is_build() => Some(action),
            _ => None,
        }
    }

    /// Move the mark one thing `(dx, dy)`; past the last one, or before the
    /// first, sideways, to the next category with something in it.
    fn step(&mut self, by: (i32, i32), defs: &Defs, win: (u32, u32)) {
        if let Some(to) = palette_step(&self.view(defs), win, by) {
            self.selected = to;
            return;
        }
        if by.0 == 0 || !self.search.is_empty() {
            return;
        }
        let count = self.tabs.len();
        let ahead = |i: usize| if by.0 > 0 { i } else { count - i };
        let mut others = (1..=count).map(|i| (self.tab + ahead(i)) % count);
        if let Some(tab) = others.find(|&t| !self.tabs[t].groups.is_empty()) {
            self.show(tab);
        }
    }

    /// A key while the search box is typed into. Returns whether it was one
    /// for it.
    fn type_in(&mut self, input: StarstrataInput) -> bool {
        use StarstrataInput as I;
        match input {
            I::TextChar(c) if self.search.chars().count() < SEARCH_LEN => self.search.push(c),
            I::TextChar(_) => {}
            I::TextBackspace => {
                self.search.pop();
            }
            _ => return false,
        }
        self.selected = 0;
        true
    }

    /// Act on `input`, a click on `hit` if it is one.
    fn act(
        &mut self,
        input: StarstrataInput,
        hit: Option<PaletteHit>,
        win: (u32, u32),
        cx: &mut Cx,
    ) -> Outcome {
        use PaletteHit as H;
        use StarstrataInput as I;
        if self.typing && hit.is_none() && self.type_in(input) {
            return Outcome::Stay;
        }
        let defs = cx.engine.defs();
        match (hit, input) {
            (Some(H::Outside | H::Close), _) => return Outcome::Close,
            // Out of the search first, then out of the window.
            (None, I::Back) if self.typing || !self.search.is_empty() => {
                self.show(self.tab);
            }
            (None, I::Back | I::Build) => return Outcome::Close,
            (Some(H::Card(i)), _) => {
                self.selected = i;
                return self.pick(cx);
            }
            (Some(H::Make(card, make)), _) => {
                self.selected = card;
                self.choose_make(make, &mut cx.ui.build);
                return self.pick(cx);
            }
            (Some(H::Shape(i)), _) => self.shape = shape_picked(i, self.shape),
            (None, I::SlotKey(i)) => self.choose_make(usize::from(i), &mut cx.ui.build),
            (None, I::Reload) => self.next_shape(cx),
            (None, I::Confirm) => return self.pick(cx),
            (Some(H::Tab(tab)), _) => self.show(tab),
            (Some(H::Search), _) => self.typing = true,
            (Some(H::Clear), _) => self.show(self.tab),
            (Some(H::Swatch(i)), _) => self.choose_color(i, defs, &mut cx.ui.build),
            (None, I::Right | I::FaceRight) => self.step((1, 0), defs, win),
            (None, I::Left | I::FaceLeft) => self.step((-1, 0), defs, win),
            (None, I::Up) => self.step((0, -1), defs, win),
            (None, I::Down) => self.step((0, 1), defs, win),
            (None, I::Rest) => self.turn(cx),
            (Some(H::Panel), _) | (None, _) => {}
        }
        Outcome::Stay
    }
}

/// What a cost calls item kind `id`: plating can be of any metal that does.
fn thing(defs: &Defs, id: u16) -> &str {
    let building = &defs.crafting.building;
    match id == building.plate {
        true => &building.name,
        false => defs.item_name(id),
    }
}

/// `stock` with all metal that plating can be of counted as that.
fn with_plating(defs: &Defs, mut stock: HashMap<u16, u32>) -> HashMap<u16, u32> {
    let metals = defs.crafting.materials.iter().map(|m| m.item);
    let metals = metals.filter(|&m| defs.is_plating(m));
    let all = metals.filter_map(|m| stock.get(&m)).sum();
    stock.insert(defs.crafting.building.plate, all);
    stock
}

fn pixel((x, y): (f32, f32)) -> (i32, i32) {
    (x as i32, y as i32)
}

impl Screen for BuildPalette {
    /// What is pointed at, on the tile before the person, if it builds
    /// something there.
    fn plans(&self, engine: &GameEngine) -> Vec<Plan> {
        self.plan(engine).into_iter().collect()
    }

    fn beside_them(&self) -> bool {
        self.beside
    }

    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let win = (backend.width(), backend.height());
        let defs = engine.defs();
        let view = self.view(defs);
        palette_elements(&view, win, self.cursor)
    }

    fn selected(&mut self) -> Option<&mut usize> {
        Some(&mut self.selected)
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        let win = (backend.width(), backend.height());
        match palette_hit(&self.view(engine.defs()), win, pixel(at)) {
            PaletteHit::Outside => MenuHit::Outside,
            PaletteHit::Close => MenuHit::Close,
            PaletteHit::Card(i) | PaletteHit::Make(i, _) => MenuHit::Row(i),
            _ => MenuHit::Panel,
        }
    }

    fn point(&mut self, at: (f32, f32), _: &GameEngine, _: &mut RenderBackend) {
        self.cursor = Some(pixel(at));
    }

    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        let win = (cx.backend.width(), cx.backend.height());
        let view = self.view(cx.engine.defs());
        let hit = click.map(|at| palette_hit(&view, win, pixel(at)));
        self.act(input, hit, win, cx)
    }

    fn wants_text(&self) -> bool {
        self.typing
    }

    fn blocks_held_movement(&self) -> bool {
        self.typing
    }

    fn releases_held_on_close(&self) -> bool {
        self.beside
    }

    /// A and D pan the camera behind it.
    fn arrows_only(&self) -> bool {
        !self.beside
    }
}

#[cfg(test)]
mod tests;
