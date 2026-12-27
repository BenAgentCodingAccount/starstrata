//! A fabricator's window as a screen: its buttons change what it is to
//! make at once. The game goes on behind it, and it closes with the
//! fabricator gone.

use starstrata::game::defs::FabTab;
use starstrata::game::world::Position;
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::widgets::Tooltip;
use starstrata::render::ui::{
    craft_tip, fabricator_elements, fabricator_hit, recipes_in, FabHit, ItemIcons, MenuState,
    UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, ItemScreen, Outcome, Screen};

/// The window of the fabricator at `at`.
pub(in crate::app::graphics) struct FabricatorScreen {
    at: Position,
    icons: ItemIcons,
    tab: FabTab,
    menu: MenuState,
    cursor: Option<(i32, i32)>,
}

impl FabricatorScreen {
    /// The window of the player's fabricator at `at`, if there is one.
    pub fn open(engine: &GameEngine, at: Position) -> Option<Self> {
        let first = FabTab::of(engine.players_maker(at)?).next()?;
        let mut screen = Self {
            at,
            icons: ItemIcons::of(engine.defs()),
            tab: first,
            menu: MenuState::new(0),
            cursor: None,
        };
        screen.show(first, engine);
        Some(screen)
    }

    /// Show `tab`, its first recipe chosen.
    pub fn show(&mut self, tab: FabTab, engine: &GameEngine) {
        self.tab = tab;
        let view = engine.fabricator_view(self.at);
        let count = view.map_or(0, |v| recipes_in(&v, tab).count());
        self.menu = MenuState::new(count);
    }

    /// The tab after the one shown, or before it, round again at the ends.
    fn tab_after(&self, forward: bool) -> FabHit {
        let all: Vec<FabTab> = FabTab::of(self.tab.maker()).collect();
        let now = all.iter().position(|&t| t == self.tab).unwrap_or(0);
        let by = if forward { 1 } else { all.len() - 1 };
        FabHit::Tab(all[(now + by) % all.len()])
    }

    /// How good ones of what is under the mouse come about.
    fn tip(&self, engine: &GameEngine, hit: FabHit) -> Option<Tooltip> {
        let defs = engine.defs();
        match hit {
            FabHit::About(kind) => craft_tip(defs, kind, None, "Click for all about it"),
            FabHit::Choose(recipe, kind) => {
                let makes = defs.fabricator.recipe(recipe)?.output.0;
                let effects = defs.crafting.gear(makes).map(|g| &g.effects[..]);
                let into = effects.map(|e| (defs.item_name(makes), e));
                let note = "Click to change: the best there is, or only of one material";
                craft_tip(defs, kind, into, note)
            }
            _ => None,
        }
    }

    fn hit_at(&self, at: (f32, f32), engine: &GameEngine, win: (u32, u32)) -> FabHit {
        match engine.fabricator_view(self.at) {
            Some(view) => fabricator_hit(&view, self.tab, win, (at.0 as i32, at.1 as i32)),
            None => FabHit::Outside,
        }
    }

    /// What `input` does: Enter queues a run of the recipe chosen, left and
    /// right step through the tabs.
    fn key(&mut self, input: StarstrataInput, engine: &GameEngine) -> FabHit {
        use StarstrataInput as I;
        match input {
            I::Back | I::Interact => FabHit::Close,
            I::Confirm => {
                let view = engine.fabricator_view(self.at);
                let recipe =
                    view.and_then(|v| Some(recipes_in(&v, self.tab).nth(self.menu.selected)?.id));
                recipe.map_or(FabHit::Panel, |id| FabHit::Queue(id, 1))
            }
            I::Right | I::FaceRight => self.tab_after(true),
            I::Left | I::FaceLeft => self.tab_after(false),
            _ => {
                self.menu.handle(input);
                FabHit::Panel
            }
        }
    }
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

impl Screen for FabricatorScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let view = engine.fabricator_view(self.at);
        view.map_or(Vec::new(), |view| {
            let shown = (self.tab, self.menu.selected);
            let win = win(backend);
            let mut out = fabricator_elements(&view, &self.icons, win, shown, self.cursor);
            if let Some(at) = self.cursor {
                let tip = self.tip(engine, fabricator_hit(&view, self.tab, win, at));
                out.extend(tip.map_or(Vec::new(), |t| t.at_pointer(at, win)));
            }
            out
        })
    }

    fn selected(&mut self) -> Option<&mut usize> {
        Some(&mut self.menu.selected)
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

    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        let hit = match click {
            Some(at) => self.hit_at(at, cx.engine, win(cx.backend)),
            None => self.key(input, cx.engine),
        };
        match hit {
            FabHit::Outside | FabHit::Close => return Outcome::Close,
            FabHit::Panel => {}
            FabHit::Tab(tab) => self.show(tab, cx.engine),
            FabHit::Queue(recipe, runs) => cx.engine.queue_fabrication(self.at, recipe, runs),
            FabHit::Clear(recipe) => cx.engine.clear_fabrication(self.at, recipe),
            FabHit::Keep(recipe, count) => cx.engine.keep_fabricated(self.at, recipe, count),
            FabHit::About(kind) => {
                let screen = ItemScreen::of_kind(cx.engine, kind);
                cx.ui.screens.push(screen);
            }
            FabHit::Choose(recipe, item) => cx.engine.choose_component(self.at, recipe, item),
        }
        Outcome::Stay
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }

    fn stale(&self, engine: &GameEngine) -> bool {
        !engine.is_players_fabricator(self.at)
    }
}
