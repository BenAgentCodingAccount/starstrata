//! The question what to build something of, as a screen: asked once the place
//! is known, as how far everything is counts from there. Nothing is planned
//! before it is answered. What was chosen last for the same thing is chosen
//! already, so that Enter alone goes on.

use starstrata::game::blueprint::designate::Plan;
use starstrata::game::construction::SiteAction;
use starstrata::game::fabricator::{Order, Pick};
use starstrata::game::view::crafting::host_name;
use starstrata::game::view::Choices;
use starstrata::game::world::{Heading, PlayerCommand, Position};
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::sheet::Sheet;
use starstrata::render::ui::{
    build_hint, material_sheet, sorted, ItemIcons, MaterialHit, MaterialSlot, MaterialWindow,
    TableHit, TableState, UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, Outcome, Screen};

/// What was chosen last for each thing that is built.
#[derive(Default)]
pub(in crate::app::graphics) struct LastBuilt(Vec<(SiteAction, Vec<Pick>)>);

impl LastBuilt {
    fn of(&self, action: SiteAction) -> Option<&[Pick]> {
        let found = self.0.iter().find(|(a, _)| *a == action.plain());
        found.map(|(_, picks)| &picks[..])
    }

    fn remember(&mut self, action: SiteAction, picks: &[Pick]) {
        self.0.retain(|(a, _)| *a != action.plain());
        self.0.push((action.plain(), picks.to_vec()));
    }
}

/// What the answer is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app::graphics) enum Purpose {
    /// Plan it on every tile from the place to this one.
    Plan {
        to: Position,
        turned: Option<Heading>,
    },
    /// Have the possessed build it before them.
    ByHand { turned: Option<Heading> },
    /// Change what is planned already.
    Change,
}

fn is_refit(action: SiteAction) -> bool {
    matches!(action, SiteAction::Refit(_))
}

/// The window that asks.
pub(in crate::app::graphics) struct MaterialScreen {
    at: Position,
    action: SiteAction,
    purpose: Purpose,
    icons: ItemIcons,
    picks: Vec<Pick>,
    /// For each slot what to have made for it, in place of what is picked.
    orders: Vec<Option<Order>>,
    slot: usize,
    table: TableState,
    cursor: Option<(i32, i32)>,
    place: Option<(i32, i32)>,
}

impl MaterialScreen {
    /// Ask what to build `action` of at `at`, shown at `place` on the
    /// screen; `None` with nothing to choose.
    pub fn open(
        engine: &GameEngine,
        (at, action): (Position, SiteAction),
        purpose: Purpose,
        last: &LastBuilt,
        place: Option<(f32, f32)>,
    ) -> Option<Self> {
        if !engine.asks_materials(action) {
            return None;
        }
        let mut picks = engine.build_picks(at, action);
        let slots = engine.build_slots(action);
        // The last again, while there is some; a machine stays as it is.
        let last = last.of(action).filter(|_| !is_refit(action));
        for (now, &old) in picks.iter_mut().zip(last.unwrap_or(&[])) {
            if matches!(old, Pick::This(ware) if engine.owned_of(ware) > 0) {
                *now = old;
            }
        }
        Some(Self {
            at,
            action,
            purpose,
            icons: ItemIcons::of(engine.defs()),
            slot: slots.iter().position(|s| s.which)?,
            orders: vec![None; picks.len()],
            picks,
            table: TableState::default(),
            cursor: None,
            place: place.map(|(x, y)| (x as i32, y as i32)),
        })
    }

    /// Ask anew what the plan at `at` is to be made of.
    pub fn change(engine: &GameEngine, at: Position, place: Option<(f32, f32)>) -> Option<Self> {
        let (action, picks, orders) = engine.plan_picks(at)?;
        let none = LastBuilt::default();
        let mut screen = Self::open(engine, (at, action), Purpose::Change, &none, place)?;
        // What it is of now, where that was chosen.
        for (now, old) in screen.picks.iter_mut().zip(picks) {
            if matches!(old, Pick::This(_)) {
                *now = old;
            }
        }
        screen.orders = orders;
        Some(screen)
    }

    /// Ask what parts the machine at `at` is to have in place of those it
    /// has, or of those planned for it.
    pub fn refit(engine: &GameEngine, at: Position, place: Option<(f32, f32)>) -> Option<Self> {
        let action = engine.refit_at(at)?;
        if engine.plan_at(at).is_some() {
            return Self::change(engine, at, place);
        }
        let turned = None;
        let purpose = match engine.player() {
            Some(_) => Purpose::ByHand { turned },
            None => Purpose::Plan { to: at, turned },
        };
        let none = LastBuilt::default();
        Self::open(engine, (at, action), purpose, &none, place)
    }

    /// The tiles it is built on.
    fn tiles(&self, engine: &GameEngine) -> Vec<Plan> {
        match self.purpose {
            _ if is_refit(self.action) => Vec::new(),
            Purpose::Plan { to, turned } => engine.plan_line(self.at, to, self.action, turned),
            Purpose::ByHand { turned } => {
                let plan = engine.faced_plan(self.action, turned);
                plan.into_iter().collect()
            }
            Purpose::Change => Vec::new(),
        }
    }

    /// All it shows, with `under` in place of what is chosen: what the mouse
    /// is on.
    fn window(&self, engine: &GameEngine, under: Option<TableHit>) -> MaterialWindow {
        let defs = engine.defs();
        let tiles = self.tiles(engine);
        let count = tiles.iter().filter(|p| p.action.is_some()).count().max(1);
        let choices = engine.build_choices(self.at, self.action, self.slot);
        let name = match self.action {
            SiteAction::Refit(host) => format!("Change parts: {}", host_name(defs, host)),
            action => action.label(defs),
        };
        let (mut picks, mut orders) = (self.picks.clone(), self.orders.clone());
        match (under, &choices) {
            (Some(TableHit::Take(ware)), _) => {
                (picks[self.slot], orders[self.slot]) = (Pick::This(ware), None);
            }
            (Some(TableHit::Make(i)), Some(all)) => {
                orders[self.slot] = all.orders.get(i).cloned();
            }
            _ => {}
        }
        let made = orders.iter().map(|order| {
            let order = order.as_ref()?;
            engine.would_make(self.at, order)
        });
        let made: Vec<_> = made.collect();
        MaterialWindow {
            title: match count {
                1 => name,
                n => format!("{name} ×{n}"),
            },
            slots: self.slots(engine, count as u32),
            slot: self.slot,
            chosen: choices.as_ref().and_then(|all| self.chosen(all)),
            choices,
            table: self.table,
            outcomes: engine.build_outcomes(self.action, &picks, &made),
            button: match self.purpose {
                Purpose::Change => "Change",
                _ if is_refit(self.action) => "Change",
                _ => "Build",
            },
            place: self.place,
        }
    }

    /// What goes into each slot of `count` of it.
    fn slots(&self, engine: &GameEngine, count: u32) -> Vec<MaterialSlot> {
        let defs = engine.defs();
        let stock = engine.build_stock(self.at, self.action, &self.picks);
        let slots = engine.build_slots(self.action).into_iter().enumerate();
        let slots = slots.map(|(i, slot)| {
            let pick = self.picks[i];
            let order = self.orders[i].as_ref();
            // An empty socket that stays so.
            let left = matches!(pick, Pick::Any(_)) && order.is_none();
            let empty = is_refit(self.action) && left;
            MaterialSlot {
                need: if empty {
                    0
                } else {
                    u32::from(slot.count) * count
                },
                item: pick.item(),
                name: match (order, pick) {
                    (Some(order), _) => engine.would_be_made_of(order),
                    _ if empty => "Nothing yet".to_string(),
                    (_, Pick::This(ware)) if slot.part => engine.ware_made_of(ware),
                    (_, Pick::This(ware)) => engine.ware_name(ware),
                    (_, Pick::Any(item)) => defs.item_name(item).to_string(),
                },
                coming: order.is_some(),
                have: stock[i],
                slot,
            }
        });
        slots.collect()
    }

    /// The line of `all` that is chosen.
    fn chosen(&self, all: &Choices) -> Option<TableHit> {
        if let Some(order) = self.orders.get(self.slot)?.as_ref() {
            let at = all.orders.iter().position(|o| o == order)?;
            return Some(TableHit::Make(at));
        }
        match self.picks.get(self.slot)? {
            Pick::This(ware) => Some(TableHit::Take(*ware)),
            Pick::Any(_) => None,
        }
    }

    fn sheet(&self, engine: &GameEngine, win: (u32, u32)) -> Sheet<MaterialHit> {
        let draw = |of: &MaterialWindow| material_sheet(of, &self.icons, win, self.cursor);
        let sheet = draw(&self.window(engine, None));
        match self.cursor.and_then(|at| sheet.at(at)) {
            Some(MaterialHit::Table(on @ (TableHit::Take(_) | TableHit::Make(_)))) => {
                draw(&self.window(engine, Some(on)))
            }
            _ => sheet,
        }
    }

    fn hit_at(&self, at: (f32, f32), engine: &GameEngine, win: (u32, u32)) -> MaterialHit {
        let hit = self.sheet(engine, win).at((at.0 as i32, at.1 as i32));
        hit.unwrap_or(MaterialHit::Outside)
    }

    /// Choose a line of the table.
    fn take(&mut self, line: TableHit, engine: &GameEngine) {
        let (pick, order) = (&mut self.picks[self.slot], &mut self.orders[self.slot]);
        match line {
            TableHit::Take(ware) => (*pick, *order) = (Pick::This(ware), None),
            TableHit::Make(i) => {
                let all = engine.build_choices(self.at, self.action, self.slot);
                *order = all.and_then(|all| all.orders.get(i).cloned());
            }
            TableHit::Sort(by) => self.table.sort_by(by),
        }
    }

    /// Choose the next line of the table, or the one before.
    fn step(&mut self, down: bool, engine: &GameEngine) {
        const ABOVE: usize = 4;
        let Some(all) = engine.build_choices(self.at, self.action, self.slot) else {
            return;
        };
        let rows = sorted(&all, self.table.sort).into_iter();
        let fits: Vec<TableHit> = rows
            .filter(|r| r.refused.is_none())
            .map(TableHit::of)
            .collect();
        let chosen = self.chosen(&all);
        let now = fits.iter().position(|&w| Some(w) == chosen);
        let to = match (now, down) {
            (None, _) => 0,
            (Some(i), true) => (i + 1).min(fits.len().saturating_sub(1)),
            (Some(i), false) => i.saturating_sub(1),
        };
        if let Some(&line) = fits.get(to) {
            self.take(line, engine);
            self.table.first = to.saturating_sub(ABOVE);
        }
    }

    /// The next slot there is something to choose for, or the one before.
    fn next_slot(&mut self, forward: bool, engine: &GameEngine) {
        let slots = engine.build_slots(self.action);
        let asked: Vec<usize> = (0..slots.len()).filter(|&i| slots[i].which).collect();
        let now = asked.iter().position(|&i| i == self.slot).unwrap_or(0);
        let by = if forward { 1 } else { asked.len() - 1 };
        self.show(asked[(now + by) % asked.len()]);
    }

    fn show(&mut self, slot: usize) {
        self.slot = slot;
        self.table = TableState::default();
    }

    /// Build it of what is chosen.
    fn build(&self, cx: &mut Cx) {
        if !is_refit(self.action) {
            // Of what is to be made there is none to choose again.
            let picks = self.picks.iter().zip(&self.orders);
            let picks = picks.map(|(&pick, order)| match order {
                Some(_) => Pick::Any(pick.item()),
                None => pick,
            });
            let picks: Vec<Pick> = picks.collect();
            cx.ui.last_built.remember(self.action, &picks);
        }
        let to_make = self.orders.iter().any(Option::is_some);
        match self.purpose {
            Purpose::ByHand { turned } if !to_make => self.build_by_hand(turned, cx),
            Purpose::Plan { to, turned } => self.plan(to, turned, cx),
            Purpose::ByHand { turned } => self.plan(self.at, turned, cx),
            Purpose::Change => {
                (cx.engine).choose_materials(self.at, &self.picks, &self.orders);
            }
        }
        // The button came up, which no press marks.
        cx.ui.world.forget();
    }

    fn plan(&self, to: Position, turned: Option<Heading>, cx: &mut Cx) {
        let of = (&self.picks[..], &self.orders[..]);
        let planned = (cx.engine).plan_made((self.at, to), self.action, turned, of);
        if planned == 0 {
            cx.ui.say(match is_refit(self.action) {
                true => "It has those parts already",
                false => "Nothing can be planned there",
            });
        }
    }

    fn build_by_hand(&self, turned: Option<Heading>, cx: &mut Cx) {
        let command = PlayerCommand::PlaceMade {
            action: self.action,
            facing: turned,
            picks: self.picks.iter().copied().collect(),
        };
        let blocked = self.tiles(cx.engine).iter().any(|p| p.front_blocked);
        let changes =
            !is_refit(self.action) || self.picks != cx.engine.build_picks(self.at, self.action);
        let ready = (cx.engine).carries_picks(self.at, self.action, &self.picks);
        cx.engine.enqueue(command);
        if !changes {
            cx.ui.say("It has those parts already");
        } else if !ready {
            cx.ui
                .say("Planned: bring what it takes, or leave it to the crew");
        } else if blocked {
            cx.ui
                .say("Front is blocked: turn it (R) or clear the way to use it");
        } else if let Some(hint) = build_hint(&command) {
            cx.ui.say(hint);
        }
    }

    fn act(&mut self, hit: MaterialHit, cx: &mut Cx) -> Outcome {
        match hit {
            MaterialHit::Outside | MaterialHit::Close => return Outcome::Close,
            MaterialHit::Panel => {}
            MaterialHit::Slot(slot) => self.show(slot),
            MaterialHit::Table(line) => self.take(line, cx.engine),
            MaterialHit::Build => {
                self.build(cx);
                return Outcome::Close;
            }
        }
        Outcome::Stay
    }

    /// What a key does: Enter builds, up and down go through the table, left
    /// and right through the slots.
    fn key(&mut self, input: StarstrataInput, cx: &mut Cx) -> MaterialHit {
        use StarstrataInput as I;
        match input {
            I::Back => return MaterialHit::Close,
            I::Confirm | I::Interact => return MaterialHit::Build,
            I::Up | I::FaceUp => self.step(false, cx.engine),
            I::Down | I::FaceDown => self.step(true, cx.engine),
            I::Right | I::FaceRight => self.next_slot(true, cx.engine),
            I::Left | I::FaceLeft => self.next_slot(false, cx.engine),
            _ => {}
        }
        MaterialHit::Panel
    }
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

impl Screen for MaterialScreen {
    fn plans(&self, engine: &GameEngine) -> Vec<Plan> {
        self.tiles(engine)
    }

    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        self.sheet(engine, win(backend)).ui
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        match self.hit_at(at, engine, win(backend)) {
            MaterialHit::Outside => MenuHit::Outside,
            MaterialHit::Close => MenuHit::Close,
            _ => MenuHit::Panel,
        }
    }

    fn point(&mut self, at: (f32, f32), _: &GameEngine, _: &mut RenderBackend) {
        self.cursor = Some((at.0 as i32, at.1 as i32));
    }

    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        let hit = match click {
            Some(at) => self.hit_at(at, cx.engine, win(cx.backend)),
            None => self.key(input, cx),
        };
        self.act(hit, cx)
    }

    fn releases_held_on_close(&self) -> bool {
        matches!(self.purpose, Purpose::ByHand { .. })
    }

    /// Someone else is about, or what it was planned for is gone.
    fn stale(&self, engine: &GameEngine) -> bool {
        match self.purpose {
            Purpose::Plan { .. } => engine.player().is_some(),
            Purpose::ByHand { .. } => engine.player().is_none(),
            Purpose::Change => engine.plan_at(self.at).is_none(),
        }
    }
}

#[cfg(test)]
mod tests;
