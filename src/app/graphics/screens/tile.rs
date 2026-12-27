//! The window of what lies on a tile and in its containers, as a screen.
//! The game goes on behind it, and it closes when nobody can see there any
//! more, or nothing is left.

use starstrata::game::view::TileThings;
use starstrata::game::world::Position;
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{tile_elements, tile_hit, ItemIcons, TileHit, UiElement};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, ItemScreen, Outcome, Screen};

/// What is on tile `at`.
pub(in crate::app::graphics) struct TileScreen {
    at: Position,
    page: usize,
    icons: ItemIcons,
    cursor: Option<(i32, i32)>,
}

impl TileScreen {
    pub fn open(engine: &GameEngine, at: Position) -> Option<Self> {
        engine.tile_things(at).map(|_| Self {
            at,
            page: 0,
            icons: ItemIcons::of(engine.defs()),
            cursor: None,
        })
    }

    fn hit_at(&self, at: (f32, f32), things: Option<&TileThings>, win: (u32, u32)) -> TileHit {
        let at = (at.0 as i32, at.1 as i32);
        things.map_or(TileHit::Outside, |t| tile_hit(t, self.page, win, at))
    }
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

impl Screen for TileScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let things = engine.tile_things(self.at);
        things.map_or(Vec::new(), |t| {
            tile_elements(&t, self.page, &self.icons, win(backend), self.cursor)
        })
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        let things = engine.tile_things(self.at);
        match self.hit_at(at, things.as_ref(), win(backend)) {
            TileHit::Outside => MenuHit::Outside,
            TileHit::Close => MenuHit::Close,
            TileHit::Panel | TileHit::Item(_) | TileHit::NextPage => MenuHit::Panel,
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
        use StarstrataInput as I;
        let things = cx.engine.tile_things(self.at);
        let hit = match (click, input) {
            (Some(at), _) => self.hit_at(at, things.as_ref(), win(cx.backend)),
            (None, I::Back | I::Interact | I::Confirm) => TileHit::Close,
            _ => TileHit::Panel,
        };
        match hit {
            TileHit::Outside | TileHit::Close => return Outcome::Close,
            TileHit::Panel => {}
            TileHit::NextPage => self.page += 1,
            TileHit::Item(id) => {
                let who = cx.ui.selection.ids().first().copied();
                cx.ui.screens.open(ItemScreen::open(cx.engine, id, who));
            }
        }
        Outcome::Stay
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }

    fn stale(&self, engine: &GameEngine) -> bool {
        engine.tile_things(self.at).is_none()
    }
}
