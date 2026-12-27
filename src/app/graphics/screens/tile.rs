//! The window of what lies on a tile and in its containers, as a screen.
//! The game goes on behind it, and it closes when nobody can see there any
//! more, or nothing is left.

use starstrata::game::world::Position;
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{tile_elements, tile_hit, ItemIcons, TileHit, TileSheet, UiElement};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, ItemScreen, Outcome, Screen};
use crate::app::graphics::picks;

/// What is on tile `at`.
pub(in crate::app::graphics) struct TileScreen {
    at: Position,
    page: usize,
    /// What is picked: [`UiState`](crate::app::graphics::state::UiState)
    /// keeps it, this is a copy to draw.
    picked: Vec<u64>,
    icons: ItemIcons,
    cursor: Option<(i32, i32)>,
}

impl TileScreen {
    /// The window for `at`, with the things `picked` lit.
    pub fn open(engine: &GameEngine, at: Position, picked: &[u64]) -> Option<Self> {
        engine.tile_things(at).map(|_| Self {
            at,
            page: 0,
            picked: picked.to_vec(),
            icons: ItemIcons::of(engine.defs()),
            cursor: None,
        })
    }

    /// Have `f` look at what the window shows; `None` with nothing there.
    fn with_sheet<T>(&self, engine: &GameEngine, f: impl FnOnce(&TileSheet) -> T) -> Option<T> {
        let things = engine.tile_things(self.at)?;
        let acts = match self.picked[..] {
            [] => Vec::new(),
            _ => picks::acts(engine, &self.picked),
        };
        Some(f(&TileSheet {
            things: &things,
            page: self.page,
            picked: &self.picked,
            buttons: &picks::buttons(&acts),
            hint: match engine.player() {
                None => "Click a thing to see what it is, Shift-click to pick several",
                Some(_) => "Click a thing to see what it is",
            },
        }))
    }

    fn hit_at(&self, at: (f32, f32), engine: &GameEngine, win: (u32, u32)) -> TileHit {
        let at = (at.0 as i32, at.1 as i32);
        let hit = self.with_sheet(engine, |s| tile_hit(s, win, at));
        hit.unwrap_or(TileHit::Outside)
    }
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

impl Screen for TileScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let win = win(backend);
        let drawn = self.with_sheet(engine, |s| tile_elements(s, &self.icons, win, self.cursor));
        drawn.unwrap_or_default()
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        match self.hit_at(at, engine, win(backend)) {
            TileHit::Outside => MenuHit::Outside,
            TileHit::Close => MenuHit::Close,
            TileHit::Panel | TileHit::Item(_) | TileHit::NextPage | TileHit::Button(_) => {
                MenuHit::Panel
            }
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
        let hit = match (click, input) {
            (Some(at), _) => self.hit_at(at, cx.engine, win(cx.backend)),
            (None, I::Back | I::Interact | I::Confirm) => TileHit::Close,
            _ => TileHit::Panel,
        };
        match hit {
            TileHit::Outside | TileHit::Close => return Outcome::Close,
            TileHit::Panel => {}
            TileHit::NextPage => self.page += 1,
            TileHit::Button(n) => {
                let acts = picks::acts(cx.engine, &self.picked);
                let append = cx.handler.modifiers.shift_key();
                if let Some(&(act, ..)) = acts.get(n) {
                    picks::act(act, &self.picked, append, cx.engine, cx.ui);
                    if cx.ui.picks.is_carrying() {
                        return Outcome::Close;
                    }
                }
            }
            TileHit::Item(id)
                if cx.handler.modifiers.shift_key() && cx.engine.player().is_none() =>
            {
                cx.ui.picks.toggle(id);
            }
            TileHit::Item(id) => {
                let who = cx.ui.selection.ids().first().copied();
                cx.ui.screens.open(ItemScreen::open(cx.engine, id, who));
            }
        }
        self.picked = cx.ui.picks.ids().to_vec();
        Outcome::Stay
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }

    fn stale(&self, engine: &GameEngine) -> bool {
        engine.tile_things(self.at).is_none()
    }
}
