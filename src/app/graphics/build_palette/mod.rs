//! The build window as a screen ([`starstrata::render::ui::PaletteView`] is
//! how it looks, [`contents`] what is in it). With nobody possessed, picking
//! a thing takes it in hand ([`super::build_mode`]); beside someone possessed,
//! it lists what can be done with the tile before them, and picking has them
//! do it.
//!
//! The mouse and the arrow keys move one mark, which the details at the right
//! are of. A click or Enter picks.

mod contents;

use std::collections::{BTreeMap, HashMap};

use starstrata::game::blueprint::designate::Plan;
use starstrata::game::crafting::PartWish;
use starstrata::game::defs::{Defs, PaintColorId};
use starstrata::game::facing;
use starstrata::game::world::{Heading, PlayerCommand};
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::snapshot::SiteMenuRow;
use starstrata::render::ui::widgets::{Ink, Rich, Tooltip};
use starstrata::render::ui::{build_hint, craft_tip, palette_elements, palette_hit, palette_step};
use starstrata::render::ui::{Card, Detail, PaletteHit, PaletteView, PartRow, UiElement};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::build_mode::{wish_name, BuildMode};
use super::screens::{Cx, Outcome, Screen};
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
    /// Of the components among them, how many of each material.
    made: HashMap<(u16, u16), u32>,
    /// The components asked to be built in, by the thing's name and kind.
    wishes: BTreeMap<(String, u16), PartWish>,
    /// The mouse is on its way across the cards, to the right, where the
    /// details are: what they are of stays.
    crossing: bool,
    /// The paint colours, and which is chosen.
    colors: Vec<(String, (u8, u8, u8))>,
    color: usize,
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
            made: engine.owned_by_material(),
            ..Self::with(contents::all(defs, id), stock)
        }
    }

    /// For the possessed person, who can do `rows` to a tile with what they
    /// carry. On the first category with something in it.
    pub fn beside(engine: &GameEngine, rows: &[SiteMenuRow]) -> Self {
        let (mut stock, mut made) = (HashMap::new(), HashMap::new());
        for item in engine.player().iter().flat_map(|&p| engine.carried_list(p)) {
            *stock.entry(item.kind).or_default() += u32::from(item.count);
            let of = engine.item_view(item.id).and_then(|v| v.made?.material);
            if let Some(of) = of {
                *made.entry((item.kind, of)).or_default() += u32::from(item.count);
            }
        }
        let tabs = contents::at_tile(engine.defs(), rows);
        let first = tabs.iter().position(|t| !t.groups.is_empty());
        Self {
            tab: first.unwrap_or(0),
            beside: true,
            made,
            ..Self::with(tabs, stock)
        }
    }

    /// [`Self::open`] on the thing called `name`, its components in `clicks`
    /// each clicked: for a picture.
    #[cfg(test)]
    pub fn showing(engine: &GameEngine, name: &str, clicks: &[usize]) -> Self {
        let mut open = Self::open(engine, None);
        let has = |t: &Tab| t.entries().position(|e| e.name == name);
        let found = (open.tabs.iter().enumerate()).find_map(|(i, t)| Some((i, has(t)?)));
        (open.tab, open.selected) = found.expect("there is one");
        for &part in clicks {
            open.next_part(part, engine.defs());
        }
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
            made: HashMap::new(),
            wishes: BTreeMap::new(),
            crossing: false,
            colors: Vec::new(),
            color: 0,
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
        let named = found(&|_, e| has(&e.name));
        let about = found(&|t, e| !has(&e.name) && has(&format!("{} {}", t.name, e.about)));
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

    fn picked(&self) -> Option<&Entry> {
        let mut all = self.shown().into_iter().flat_map(|(_, entries)| entries);
        all.nth(self.selected)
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
        }
    }

    fn have(&self, item: u16) -> u32 {
        self.stock.get(&item).copied().unwrap_or(0)
    }

    /// How many components there are that will do for a wish.
    fn have_part(&self, (kind, wish): (u16, PartWish)) -> u32 {
        match wish {
            PartWish::Best => self.have(kind),
            PartWish::Of(of) => self.made.get(&(kind, of)).copied().unwrap_or(0),
        }
    }

    /// Which component of `kind` to build into `entry`, if any.
    fn wish(&self, entry: &Entry, kind: u16) -> Option<PartWish> {
        self.wishes.get(&(entry.name.clone(), kind)).copied()
    }

    /// All the components to build into `entry`.
    fn wished(&self, defs: &Defs, entry: &Entry) -> Vec<(u16, PartWish)> {
        let sockets = entry.machine(defs).map_or(&[][..], |m| &m.parts);
        let wish = |&kind: &u16| Some((kind, self.wish(entry, kind)?));
        sockets.iter().filter_map(wish).collect()
    }

    /// The next choice for component `i` of what is pointed at: none, the
    /// best there is, then only of one material after the other.
    fn next_part(&mut self, i: usize, defs: &Defs) {
        let Some(entry) = self.picked() else { return };
        let machine = entry.machine(defs);
        let Some(&kind) = machine.and_then(|m| m.parts.get(i)) else {
            return;
        };
        let of = defs.component_materials(kind).into_iter().map(PartWish::Of);
        let all: Vec<PartWish> = [PartWish::Best].into_iter().chain(of).collect();
        let next = match self.wish(entry, kind) {
            None => all.first(),
            Some(now) => all.iter().skip_while(|w| **w != now).nth(1),
        };
        let key = (entry.name.clone(), kind);
        match next {
            Some(&wish) => self.wishes.insert(key, wish),
            None => self.wishes.remove(&key),
        };
    }

    /// Whether there is too little of an item for `need` of it.
    fn short(&self, &(item, need): &(u16, u16)) -> bool {
        self.have(item) < u32::from(need)
    }

    fn card(&self, defs: &Defs, entry: &Entry) -> Card {
        let short = entry.cost.iter().any(|c| self.short(c));
        // One kind of item by name; more are only counted, for room.
        let words = match entry.cost.len() {
            0 => entry.line.clone(),
            1 => defs.cost_string(&entry.cost),
            n => format!("{n} materials"),
        };
        Card {
            name: entry.name.clone(),
            line: match short {
                true => Rich::inked(words, Ink::Warn),
                false => words.into(),
            },
            icon: entry.icon,
        }
    }

    fn detail(&self, defs: &Defs, entry: &Entry) -> Detail {
        let item = |id| defs.item(id).map_or(String::new(), |d| d.name.clone());
        let needs = entry.cost.iter();
        let needs = needs.map(|&(id, n)| (item(id), self.have(id), u32::from(n)));
        let sockets = entry.machine(defs).map_or(&[][..], |m| &m.parts);
        let part = |&kind: &u16| {
            let wish = self.wish(entry, kind);
            let have = wish.map_or(0, |wish| self.have_part((kind, wish)));
            PartRow {
                item: kind,
                name: item(kind),
                choice: match wish {
                    None => "none".into(),
                    Some(PartWish::Best) => format!("best ({have})"),
                    Some(PartWish::Of(of)) => {
                        let of = defs.crafting.material(of).map_or("", |m| &m.name);
                        format!("{of} ({have})")
                    }
                },
                asked: wish.is_some(),
                short: have == 0,
            }
        };
        Detail {
            name: entry.name.clone(),
            icon: entry.icon,
            about: entry.about.clone(),
            needs: needs.collect(),
            parts: sockets.iter().map(part).collect(),
            facts: entry.facts.clone(),
            hint: match entry.pick {
                Pick::Tool(_) => "Click, then place it with the mouse".into(),
                Pick::Do(_) => "Click, or press Enter, to have it done".into(),
            },
        }
    }

    /// How good a component comes out and what it does here, for the mouse on
    /// one in the details.
    fn tip(&self, defs: &Defs, view: &PaletteView, hit: PaletteHit) -> Option<Tooltip> {
        let PaletteHit::Part(i) = hit else {
            return None;
        };
        let entry = self.picked()?;
        let kind = view.detail.as_ref()?.parts.get(i)?.item;
        let into = (entry.name.as_str(), &entry.machine(defs)?.effects[..]);
        let note = "Click to change: none, the best there is, or only of one material";
        craft_tip(defs, kind, Some(into), note)
    }

    /// Pick what is pointed at.
    fn pick(&self, cx: &mut Cx) -> Outcome {
        let Some(entry) = self.picked() else {
            return Outcome::Stay;
        };
        let command = match entry.pick {
            Pick::Tool(tool) => {
                cx.ui.build.take(tool);
                cx.ui.build.parts = self.wished(cx.engine.defs(), entry);
                return Outcome::Close;
            }
            Pick::Do(command) => command,
        };
        if let Some(cost) = entry.cost.iter().find(|c| self.short(c)) {
            let (need, have) = (cx.engine.defs().cost_string(&[*cost]), self.have(cost.0));
            cx.ui.say(format!("That takes {need}: they carry {have}"));
            return Outcome::Stay;
        }
        let mut fits = Vec::new();
        let who = cx.engine.player();
        for part in self.wished(cx.engine.defs(), entry) {
            let has = (who.zip(entry.builds()))
                .and_then(|(who, action)| cx.engine.carried_part(who, action, part));
            let Some(item) = has else {
                let name = wish_name(cx.engine.defs(), part);
                cx.ui.say(format!("They carry no {name}"));
                return Outcome::Stay;
            };
            fits.push(PlayerCommand::Fit { item });
        }
        let plan = self.plan(cx.engine);
        if plan.as_ref().is_some_and(|p| !p.stands) {
            cx.ui.say("Its back must be against a hull wall");
            return Outcome::Stay;
        }
        let command = match (command, self.turned()) {
            (PlayerCommand::PlaceSite { action }, Some(facing)) => {
                PlayerCommand::PlaceTurned { action, facing }
            }
            _ => command,
        };
        cx.engine.enqueue(command);
        // Straight into the site it makes.
        for fit in fits {
            cx.engine.enqueue(fit);
        }
        if plan.is_some_and(|p| p.front_blocked) {
            cx.ui
                .say("Front is blocked: turn it (R) or clear the way to use it");
        } else if let Some(hint) = build_hint(&command) {
            cx.ui.say(hint);
        }
        Outcome::Close
    }

    /// The way R turned what is pointed at; `None` as it sits by itself.
    fn turned(&self) -> Option<Heading> {
        let of_it = self.turned.filter(|t| t.0 == self.selected);
        of_it.map(|t| t.1)
    }

    /// R beside someone: turn what is pointed at, if it has a front.
    fn turn(&mut self, cx: &mut Cx) {
        let engine: &GameEngine = cx.engine;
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
    fn builds(&self) -> Option<starstrata::game::construction::SiteAction> {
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
            (None, I::Confirm) => return self.pick(cx),
            (Some(H::Tab(tab)), _) => self.show(tab),
            (Some(H::Search), _) => self.typing = true,
            (Some(H::Clear), _) => self.show(self.tab),
            (Some(H::Part(i)), _) => self.next_part(i, defs),
            (Some(H::Swatch(i)), _) => self.choose_color(i, defs, &mut cx.ui.build),
            (None, I::Right | I::FaceRight) => self.step((1, 0), defs, win),
            (None, I::Left | I::FaceLeft) => self.step((-1, 0), defs, win),
            (None, I::Up) => self.step((0, -1), defs, win),
            (None, I::Down) => self.step((0, 1), defs, win),
            (None, I::Rest) if self.beside => self.turn(cx),
            (Some(H::Panel), _) | (None, _) => {}
        }
        Outcome::Stay
    }
}

fn pixel((x, y): (f32, f32)) -> (i32, i32) {
    (x as i32, y as i32)
}

impl Screen for BuildPalette {
    /// What is pointed at, on the tile before the person, if it builds
    /// something there.
    fn plan(&self, engine: &GameEngine) -> Option<Plan> {
        engine.faced_plan(self.builds()?, self.turned())
    }

    fn beside_them(&self) -> bool {
        self.beside
    }

    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let win = (backend.width(), backend.height());
        let defs = engine.defs();
        let view = self.view(defs);
        let mut out = palette_elements(&view, win, self.cursor);
        if let Some(at) = self.cursor {
            let tip = self.tip(defs, &view, palette_hit(&view, win, at));
            out.extend(tip.map_or(Vec::new(), |t| t.at_pointer(at, win)));
        }
        out
    }

    fn selected(&mut self) -> Option<&mut usize> {
        Some(&mut self.selected)
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        let win = (backend.width(), backend.height());
        match palette_hit(&self.view(engine.defs()), win, pixel(at)) {
            PaletteHit::Outside => MenuHit::Outside,
            PaletteHit::Close => MenuHit::Close,
            PaletteHit::Card(i) if i != self.selected && self.crossing => MenuHit::Panel,
            PaletteHit::Card(i) => MenuHit::Row(i),
            _ => MenuHit::Panel,
        }
    }

    fn point(&mut self, at: (f32, f32), engine: &GameEngine, _: &mut RenderBackend) {
        let to = pixel(at);
        let rightward = |from: (i32, i32)| to.0 > from.0 && to.0 - from.0 >= (to.1 - from.1).abs();
        let has_parts = (self.picked()).is_some_and(|e| e.machine(engine.defs()).is_some());
        self.crossing = has_parts && self.cursor.is_some_and(rightward);
        self.cursor = Some(to);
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
