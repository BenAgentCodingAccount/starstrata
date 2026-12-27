//! The question what to build something of, as a screen: asked once the place
//! is known, as how far everything is counts from there. Nothing is planned
//! before it is answered. What was chosen last for the same thing is chosen
//! already, so that Enter alone goes on.

use starstrata::game::blueprint::designate::Plan;
use starstrata::game::construction::SiteAction;
use starstrata::game::crafting::Ware;
use starstrata::game::fabricator::Pick;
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
        let found = self.0.iter().find(|(a, _)| *a == action);
        found.map(|(_, picks)| &picks[..])
    }

    fn remember(&mut self, action: SiteAction, picks: &[Pick]) {
        self.0.retain(|(a, _)| *a != action);
        self.0.push((action, picks.to_vec()));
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

/// The window that asks.
pub(in crate::app::graphics) struct MaterialScreen {
    at: Position,
    action: SiteAction,
    purpose: Purpose,
    icons: ItemIcons,
    picks: Vec<Pick>,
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
        let mut picks = engine.build_picks(action);
        let slots = engine.build_slots(action);
        // The last again, while there is some.
        for (now, &old) in picks.iter_mut().zip(last.of(action).unwrap_or(&[])) {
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
            picks,
            table: TableState::default(),
            cursor: None,
            place: place.map(|(x, y)| (x as i32, y as i32)),
        })
    }

    /// Ask anew what the plan at `at` is to be made of.
    pub fn change(engine: &GameEngine, at: Position, place: Option<(f32, f32)>) -> Option<Self> {
        let (action, picks) = engine.plan_picks(at)?;
        let none = LastBuilt::default();
        let mut screen = Self::open(engine, (at, action), Purpose::Change, &none, place)?;
        // What it is of now, where that was chosen.
        for (now, old) in screen.picks.iter_mut().zip(picks) {
            if matches!(old, Pick::This(_)) {
                *now = old;
            }
        }
        Some(screen)
    }

    /// The tiles it is built on.
    fn tiles(&self, engine: &GameEngine) -> Vec<Plan> {
        match self.purpose {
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
    fn window(&self, engine: &GameEngine, under: Option<Ware>) -> MaterialWindow {
        let defs = engine.defs();
        let tiles = self.tiles(engine);
        let count = tiles.iter().filter(|p| p.action.is_some()).count().max(1);
        let stock = engine.build_stock(self.at, &self.picks);
        let slots = engine.build_slots(self.action).into_iter();
        let slots = slots.zip(&self.picks).zip(stock);
        let slots = slots.map(|((slot, pick), have)| MaterialSlot {
            need: u32::from(slot.count) * count as u32,
            item: pick.item(),
            name: match *pick {
                Pick::This(ware) if slot.part => engine.ware_made_of(ware),
                Pick::This(ware) => engine.ware_name(ware),
                Pick::Any(item) => defs.item_name(item).to_string(),
            },
            slot,
            have,
        });
        let name = self.action.label(defs);
        let mut picks = self.picks.clone();
        if let Some((pick, ware)) = picks.get_mut(self.slot).zip(under) {
            *pick = Pick::This(ware);
        }
        MaterialWindow {
            title: match count {
                1 => name,
                n => format!("{name} ×{n}"),
            },
            slots: slots.collect(),
            slot: self.slot,
            choices: engine.build_choices(self.at, self.action, self.slot),
            chosen: self.chosen(),
            table: self.table,
            outcomes: engine.build_outcomes(self.action, &picks),
            button: match self.purpose {
                Purpose::Change => "Change",
                _ => "Build",
            },
            place: self.place,
        }
    }

    fn chosen(&self) -> Option<Ware> {
        match self.picks.get(self.slot)? {
            Pick::This(ware) => Some(*ware),
            Pick::Any(_) => None,
        }
    }

    fn sheet(&self, engine: &GameEngine, win: (u32, u32)) -> Sheet<MaterialHit> {
        let draw = |of: &MaterialWindow| material_sheet(of, &self.icons, win, self.cursor);
        let sheet = draw(&self.window(engine, None));
        match self.cursor.and_then(|at| sheet.at(at)) {
            Some(MaterialHit::Table(TableHit::Take(ware))) => {
                draw(&self.window(engine, Some(ware)))
            }
            _ => sheet,
        }
    }

    fn hit_at(&self, at: (f32, f32), engine: &GameEngine, win: (u32, u32)) -> MaterialHit {
        let hit = self.sheet(engine, win).at((at.0 as i32, at.1 as i32));
        hit.unwrap_or(MaterialHit::Outside)
    }

    fn take(&mut self, ware: Ware) {
        if let Some(pick) = self.picks.get_mut(self.slot) {
            *pick = Pick::This(ware);
        }
    }

    /// Choose the next line of the table, or the one before.
    fn step(&mut self, down: bool, engine: &GameEngine) {
        const ABOVE: usize = 4;
        let Some(all) = engine.build_choices(self.at, self.action, self.slot) else {
            return;
        };
        let rows = sorted(&all, self.table.sort).into_iter();
        let fits: Vec<Ware> = rows
            .filter(|r| r.refused.is_none())
            .map(|r| r.ware)
            .collect();
        let now = fits.iter().position(|&w| Some(w) == self.chosen());
        let to = match (now, down) {
            (None, _) => 0,
            (Some(i), true) => (i + 1).min(fits.len().saturating_sub(1)),
            (Some(i), false) => i.saturating_sub(1),
        };
        if let Some(&ware) = fits.get(to) {
            self.take(ware);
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
        cx.ui.last_built.remember(self.action, &self.picks);
        match self.purpose {
            Purpose::Plan { to, turned } => {
                let planned = (cx.engine).place_line(self.at, to, self.action, turned, &self.picks);
                if planned == 0 {
                    cx.ui.say("Nothing can be planned there");
                }
            }
            Purpose::ByHand { turned } => {
                let command = PlayerCommand::PlaceMade {
                    action: self.action,
                    facing: turned,
                    picks: self.picks.iter().copied().collect(),
                };
                let blocked = self.tiles(cx.engine).iter().any(|p| p.front_blocked);
                let ready = cx.engine.carries_picks(self.action, &self.picks);
                cx.engine.enqueue(command);
                if !ready {
                    cx.ui
                        .say("Planned: bring what it takes, or leave it to the crew");
                } else if blocked {
                    cx.ui
                        .say("Front is blocked: turn it (R) or clear the way to use it");
                } else if let Some(hint) = build_hint(&command) {
                    cx.ui.say(hint);
                }
            }
            Purpose::Change => {
                cx.engine.choose_materials(self.at, &self.picks);
            }
        }
        // The button came up, which no press marks.
        cx.ui.world.forget();
    }

    fn act(&mut self, hit: MaterialHit, cx: &mut Cx) -> Outcome {
        match hit {
            MaterialHit::Outside | MaterialHit::Close => return Outcome::Close,
            MaterialHit::Panel => {}
            MaterialHit::Slot(slot) => self.show(slot),
            MaterialHit::Table(TableHit::Sort(by)) => self.table.sort_by(by),
            MaterialHit::Table(TableHit::Take(ware)) => self.take(ware),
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
