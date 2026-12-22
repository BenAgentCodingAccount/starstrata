//! A fabricator's window as a screen: its buttons change what it is to
//! make at once. The game goes on behind it, and it closes with the
//! fabricator gone.

use starstrata::game::world::Position;
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{
    fabricator_elements, fabricator_hit, FabHit, ItemIcons, MenuState, UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, Outcome, Screen};

/// The window of the fabricator at `at`.
pub(in crate::app::graphics) struct FabricatorScreen {
    at: Position,
    icons: ItemIcons,
    menu: MenuState,
    cursor: Option<(i32, i32)>,
}

impl FabricatorScreen {
    /// The window of the player's fabricator at `at`, if there is one.
    pub fn open(engine: &GameEngine, at: Position) -> Option<Self> {
        let view = engine.fabricator_view(at)?;
        Some(Self {
            at,
            icons: ItemIcons::of(engine.defs()),
            menu: MenuState::new(view.recipes.len()),
            cursor: None,
        })
    }

    fn hit_at(&self, at: (f32, f32), engine: &GameEngine, win: (u32, u32)) -> FabHit {
        match engine.fabricator_view(self.at) {
            Some(view) => fabricator_hit(&view, win, (at.0 as i32, at.1 as i32)),
            None => FabHit::Outside,
        }
    }

    /// What `input` does: Enter queues a run of the recipe chosen.
    fn key(&mut self, input: StarstrataInput, engine: &GameEngine) -> FabHit {
        use StarstrataInput as I;
        match input {
            I::Back | I::Interact => FabHit::Close,
            I::Confirm => {
                let recipe = engine.defs().fabricator.recipes.get(self.menu.selected);
                recipe.map_or(FabHit::Panel, |r| FabHit::Queue(r.id, 1))
            }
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
            let selected = self.menu.selected;
            fabricator_elements(&view, &self.icons, win(backend), selected, self.cursor)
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
            FabHit::Queue(recipe, runs) => cx.engine.queue_fabrication(self.at, recipe, runs),
            FabHit::Clear(recipe) => cx.engine.clear_fabrication(self.at, recipe),
            FabHit::Keep(recipe, count) => cx.engine.keep_fabricated(self.at, recipe, count),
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
