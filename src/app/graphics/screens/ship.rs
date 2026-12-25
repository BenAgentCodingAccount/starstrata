//! The ship window as a screen: what a ship being built still needs, and its
//! launch. The game goes on behind it; it closes once the ship is launched
//! or the view turns to another grid.

use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{ship_elements, ship_hit, ShipHit, UiElement};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, Outcome, Screen};

#[derive(Default)]
pub(in crate::app::graphics) struct ShipScreen {
    cursor: Option<(i32, i32)>,
}

fn hit_at(at: (f32, f32), engine: &GameEngine, backend: &RenderBackend) -> ShipHit {
    let win = (backend.width(), backend.height());
    let at = (at.0 as i32, at.1 as i32);
    let view = engine.ship_view();
    view.map_or(ShipHit::Outside, |view| ship_hit(&view, win, at))
}

fn key(input: StarstrataInput) -> ShipHit {
    use StarstrataInput as I;
    match input {
        I::Back | I::Interact => ShipHit::Close,
        I::Confirm => ShipHit::Launch,
        _ => ShipHit::Panel,
    }
}

impl Screen for ShipScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let win = (backend.width(), backend.height());
        let view = engine.ship_view();
        view.map_or(Vec::new(), |view| ship_elements(&view, win, self.cursor))
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        match hit_at(at, engine, backend) {
            ShipHit::Outside => MenuHit::Outside,
            ShipHit::Close => MenuHit::Close,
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
            Some(at) => hit_at(at, cx.engine, cx.backend),
            None => key(input),
        };
        let ship = cx.engine.view_grid().id;
        let done = match hit {
            ShipHit::Outside | ShipHit::Close => return Outcome::Close,
            ShipHit::Panel => Ok(()),
            ShipHit::Airlocks => cx.engine.open_ship(ship),
            ShipHit::Launch => cx.engine.launch_ship(ship),
        };
        if let Err(why) = done {
            cx.ui.say(why);
        }
        Outcome::Stay
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }

    fn stale(&self, engine: &GameEngine) -> bool {
        engine.ship_view().is_none()
    }
}
