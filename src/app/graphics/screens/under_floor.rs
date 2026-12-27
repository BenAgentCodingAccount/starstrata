//! The window of what lies under a tile's floor, as a screen. The game
//! goes on behind it, and it closes with nothing left to see there.

use starstrata::game::construction::SiteAction;
use starstrata::game::world::Position;
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{under_floor_elements, under_floor_hit, UiElement, UnderHit};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, Outcome, Screen};

/// What lies under the floor of `at`.
pub(in crate::app::graphics) struct UnderFloorScreen {
    at: Position,
    /// It was opened with the subfloor view on, through the floor.
    through: bool,
    cursor: Option<(i32, i32)>,
}

impl UnderFloorScreen {
    /// The window for `at`, with something to see there.
    pub fn open(engine: &GameEngine, at: Position, through: bool) -> Option<Self> {
        engine.can_look_under(at, through).then_some(Self {
            at,
            through,
            cursor: None,
        })
    }

    fn hit_at(&self, at: (f32, f32), engine: &GameEngine, win: (u32, u32)) -> UnderHit {
        let things = engine.under_floor(self.at);
        under_floor_hit(&things, takes(engine), win, (at.0 as i32, at.1 as i32))
    }
}

/// Whether things are taken up from the window: planned, by the free
/// camera. Someone possessed has the right-click menu for it.
fn takes(engine: &GameEngine) -> bool {
    engine.player().is_none()
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

impl Screen for UnderFloorScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let things = engine.under_floor(self.at);
        under_floor_elements(&things, takes(engine), win(backend), self.cursor)
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        match self.hit_at(at, engine, win(backend)) {
            UnderHit::Outside => MenuHit::Outside,
            UnderHit::Close => MenuHit::Close,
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
        use StarstrataInput as I;
        let hit = match (click, input) {
            (Some(at), _) => self.hit_at(at, cx.engine, win(cx.backend)),
            (None, I::Back | I::Interact | I::Confirm) => UnderHit::Close,
            _ => UnderHit::Panel,
        };
        match hit {
            UnderHit::Outside | UnderHit::Close => return Outcome::Close,
            UnderHit::Panel => {}
            UnderHit::TakeUp(kind) => {
                let action = SiteAction::TakeUp(kind);
                let planned = cx.engine.place_line(self.at, self.at, action, None, &[]);
                cx.ui.say(match planned {
                    0 => "Something is planned there already",
                    _ => "Planned: the crew will take it up",
                });
            }
        }
        Outcome::Stay
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }

    fn stale(&self, engine: &GameEngine) -> bool {
        !engine.can_look_under(self.at, self.through)
    }
}
