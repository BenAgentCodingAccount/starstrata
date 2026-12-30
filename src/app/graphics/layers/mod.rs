//! Which panel is under the mouse, the one drawn on top first. Clicks,
//! hovering and the crosshair all ask here, so what looks clicked is what
//! gets the click. A new panel goes into [`FROM_TOP`] where
//! `frame::compose_frame` draws it.

use starstrata::game::GameEngine;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::window_to_fb;
use super::state::UiState;
use super::{
    activity_panel, alerts_panel, debug_menu, helm_panel, inventory_panel, person_bar, picks,
    resource_panel, rts_bar, shape_bar, skills_panel, suit_panel, top_hud,
};
use crate::app::winit_input::WinitInputHandler;

/// A panel that lies over the world while the game goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Layer {
    Debug,
    Alerts,
    Shapes,
    Person,
    Skills,
    Picks,
    Bar,
    Inventory,
    Log,
    Resources,
    Speed,
    Helm,
    Suit,
}

/// Every layer, the last drawn first.
const FROM_TOP: [Layer; 13] = [
    Layer::Debug,
    Layer::Alerts,
    Layer::Shapes,
    Layer::Person,
    Layer::Skills,
    Layer::Picks,
    Layer::Bar,
    Layer::Inventory,
    Layer::Log,
    Layer::Resources,
    Layer::Speed,
    Layer::Helm,
    Layer::Suit,
];

impl Layer {
    fn covers(
        self,
        fb: (f32, f32),
        engine: &GameEngine,
        backend: &RenderBackend,
        ui: &UiState,
    ) -> bool {
        match self {
            Self::Debug => debug_menu::covers(fb, backend, ui),
            Self::Alerts => alerts_panel::covers(fb, engine, backend, ui),
            Self::Shapes => shape_bar::covers(fb, engine, backend, ui),
            Self::Person => person_bar::covers(fb, engine, backend),
            Self::Skills => skills_panel::covers(fb, backend, ui),
            Self::Picks => picks::covers(fb, engine, backend, ui),
            Self::Bar => rts_bar::covers(fb, engine, backend, ui),
            Self::Inventory => ui.inventory.covers(fb, engine, backend),
            Self::Log => activity_panel::covers(fb, engine, backend, ui),
            Self::Resources => resource_panel::covers(fb, engine, backend, ui),
            Self::Speed => top_hud::covers(fb, backend),
            Self::Helm => helm_panel::covers(fb, engine, backend),
            Self::Suit => suit_panel::covers(fb, backend, ui),
        }
    }
}

/// The panel seen at framebuffer pixel `fb`; `None` on the world.
pub(super) fn at(
    fb: (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> Option<Layer> {
    let mut layers = FROM_TOP.into_iter();
    layers.find(|l| l.covers(fb, engine, backend, ui))
}

/// Give a click to the panel it is on. Returns whether one took it.
pub(super) fn click(
    input: StarstrataInput,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) -> bool {
    use StarstrataInput as I;
    let (I::MouseLeft { x, y } | I::MouseRight { x, y }) = input else {
        return false;
    };
    let fb = window_to_fb(handler, backend, x, y);
    if ui.inventory.on_popup(fb, engine, backend) {
        return inventory_panel::click(input, fb, engine, backend, handler, ui);
    }
    let Some(layer) = at(fb, engine, backend, ui) else {
        return false;
    };
    match layer {
        Layer::Debug => debug_menu::click(input, engine, backend, handler, ui),
        Layer::Alerts => alerts_panel::click(input, fb, engine, backend, ui),
        Layer::Shapes => shape_bar::click(input, fb, engine, backend, ui),
        Layer::Person => person_bar::click(input, fb, engine, backend, ui),
        Layer::Skills => skills_panel::click(input, engine, backend, handler, ui),
        Layer::Picks => picks::click(input, engine, backend, handler, ui),
        Layer::Bar => rts_bar::click(input, engine, backend, handler, ui),
        Layer::Inventory => inventory_panel::click(input, fb, engine, backend, handler, ui),
        Layer::Log => activity_panel::click(input, engine, backend, handler, ui),
        Layer::Resources => resource_panel::click(input, engine, backend, handler, ui),
        Layer::Speed => top_hud::click(input, backend, handler, ui),
        Layer::Helm => helm_panel::press(input, engine, backend, handler, ui),
        Layer::Suit => suit_panel::click(input, fb, engine, backend, ui),
    }
}

#[cfg(test)]
mod tests;
