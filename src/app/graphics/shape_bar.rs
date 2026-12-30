//! The row of shapes under the badge of a wall or window in hand: a click
//! picks one, F goes on to the next ([`next`]).

use starstrata::game::construction::SiteAction;
use starstrata::game::world::TileShape;
use starstrata::game::GameEngine;
use starstrata::render::hud::under_tool_badge;
use starstrata::render::ui::{
    next_shape, shape_picked, shape_row, shape_row_hit, UiElement, SHAPE_ROW_W, SHAPE_SIDE,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::build_mode::BuildTool;
use super::glue::window_to_fb;
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// What is in hand, if it comes in shapes.
fn shapeable(engine: &GameEngine, ui: &UiState) -> Option<SiteAction> {
    match ui.build.tool {
        BuildTool::Place(action) if action.takes_shape(engine.defs()) => Some(action),
        _ => None,
    }
}

/// The row's left top.
fn place(engine: &GameEngine, backend: &RenderBackend, ui: &UiState) -> (i32, i32) {
    let below = super::rts_bar::places_bottom(engine, backend, ui);
    let x = (backend.width() as i32 - SHAPE_ROW_W) / 2;
    (x, under_tool_badge(below))
}

/// How far down the row reaches; `None` with nothing shaped in hand.
pub(super) fn bottom(engine: &GameEngine, backend: &RenderBackend, ui: &UiState) -> Option<i32> {
    shapeable(engine, ui)?;
    Some(place(engine, backend, ui).1 + SHAPE_SIDE)
}

pub(super) fn elements(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Vec<UiElement> {
    let Some(action) = shapeable(engine, ui) else {
        return Vec::new();
    };
    let cursor = handler.cursor.filter(|_| !ui.screens.any_open());
    let cursor = cursor.map(|(x, y)| window_to_fb(handler, backend, x as i32, y as i32));
    let cursor = cursor.map(|(x, y)| (x as i32, y as i32));
    shape_row(place(engine, backend, ui), action.shape(), cursor)
}

fn hit(
    fb: (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> Option<usize> {
    shapeable(engine, ui)?;
    shape_row_hit(place(engine, backend, ui), (fb.0 as i32, fb.1 as i32))
}

pub(super) fn covers(
    fb: (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> bool {
    hit(fb, engine, backend, ui).is_some()
}

/// Take a left click on the row; a right click puts the tool away, as on the
/// world.
pub(super) fn click(
    input: StarstrataInput,
    fb: (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &mut UiState,
) -> bool {
    let (StarstrataInput::MouseLeft { .. }, Some(i)) = (input, hit(fb, engine, backend, ui)) else {
        return false;
    };
    reshape(engine, ui, |now| shape_picked(i, now));
    true
}

/// F: the next shape. Whether what is in hand has any.
pub(super) fn next(engine: &GameEngine, ui: &mut UiState) -> bool {
    reshape(engine, ui, next_shape)
}

fn reshape(
    engine: &GameEngine,
    ui: &mut UiState,
    to: impl Fn(Option<TileShape>) -> Option<TileShape>,
) -> bool {
    let Some(action) = shapeable(engine, ui) else {
        return false;
    };
    let shaped = action.in_shape(engine.defs(), to(action.shape()));
    ui.build.tool = BuildTool::Place(shaped);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::graphics::pictures::Shown;
    use starstrata::game::construction::Structure;
    use starstrata::game::world::ShapeForm;
    use StarstrataInput as I;

    #[test]
    fn a_wall_in_hand_takes_shapes_by_key_and_by_click() {
        let mut s = Shown::new((1280, 720), false);
        s.free();
        let wall = SiteAction::Build(Structure::Wall);
        s.ui.build.take(BuildTool::Place(wall));
        let shape = |s: &Shown| match s.ui.build.tool {
            BuildTool::Place(action) => action.shape(),
            _ => panic!("the wall is in hand"),
        };
        s.send(&[I::Reload]);
        let slant = TileShape::new(ShapeForm::Slant, 0, false);
        assert_eq!(shape(&s), Some(slant));
        s.send(&[I::Rest]);
        assert_eq!(shape(&s), Some(slant.next_turn()), "R turns it");
        let (x, y) = place(&s.engine, &s.backend, &s.ui);
        s.click((x + 5, y + 5), false);
        assert_eq!(shape(&s), None, "the first is the whole tile");
        s.click((x + SHAPE_ROW_W - 5, y + 5), false);
        assert_eq!(shape(&s).map(|s| s.form()), Some(ShapeForm::Notch));
        s.ui.build
            .take(BuildTool::Place(SiteAction::Build(Structure::Bunk)));
        s.send(&[I::Reload]);
        assert_eq!(shape(&s), None);
        assert!(!covers((x as f32, y as f32), &s.engine, &s.backend, &s.ui));
    }
}
