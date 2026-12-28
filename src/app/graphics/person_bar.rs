//! The buttons beside the inventory's with someone possessed
//! ([`starstrata::render::ui::PersonButton`]): the pages of the crew panel
//! about them, building and the system map. None at a helm, whose display is
//! there.

use starstrata::game::GameEngine;
use starstrata::render::ui::{
    person_bar_elements, person_button_at, Page, PersonButton, UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::window_to_fb;
use super::state::UiState;
use super::system_map::SystemMapScreen;
use crate::app::winit_input::WinitInputHandler;

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

fn shows(engine: &GameEngine) -> bool {
    engine.player().is_some() && engine.piloting().is_none()
}

pub(super) fn elements(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Vec<UiElement> {
    if !shows(engine) {
        return Vec::new();
    }
    let cursor = handler.cursor.filter(|_| !ui.screens.any_open());
    let cursor = cursor.map(|(x, y)| {
        let (fx, fy) = window_to_fb(handler, backend, x as i32, y as i32);
        (fx as i32, fy as i32)
    });
    let open = ui.skills.open_page().and_then(|page| match page {
        Page::Health => Some(PersonButton::Health),
        Page::Skills => Some(PersonButton::Skills),
        Page::Mood => Some(PersonButton::Mood),
        Page::Surgery | Page::Schedule => None,
    });
    person_bar_elements(win(backend), open, cursor)
}

fn under(fb: (f32, f32), engine: &GameEngine, backend: &RenderBackend) -> Option<PersonButton> {
    let at = (fb.0 as i32, fb.1 as i32);
    person_button_at(win(backend), at).filter(|_| shows(engine))
}

/// Whether framebuffer pixel `fb` is on a button.
pub(super) fn covers(fb: (f32, f32), engine: &GameEngine, backend: &RenderBackend) -> bool {
    under(fb, engine, backend).is_some()
}

/// A click at framebuffer pixel `fb`, on a button.
pub(super) fn click(
    input: StarstrataInput,
    fb: (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &mut UiState,
) -> bool {
    let left = matches!(input, StarstrataInput::MouseLeft { .. });
    match under(fb, engine, backend).filter(|_| left) {
        None => {}
        Some(PersonButton::Health) => ui.skills.toggle_page(Page::Health),
        Some(PersonButton::Skills) => ui.skills.toggle_page(Page::Skills),
        Some(PersonButton::Mood) => ui.skills.toggle_page(Page::Mood),
        Some(PersonButton::Build) => super::game_input::build_facing(engine, ui),
        Some(PersonButton::Map) => ui.screens.push(SystemMapScreen::open(engine, false)),
    }
    true
}

#[cfg(test)]
mod tests {
    use crate::app::graphics::pictures::Shown;
    use starstrata::render::ui::{person_buttons, Page, PersonButton};
    use starstrata::render::StarstrataInput as I;

    #[test]
    fn each_button_opens_what_it_says_and_closes_it_again() {
        let mut s = Shown::new((1280, 720), false);
        let win = (s.backend.width(), s.backend.height());
        let at = |b| {
            let all = person_buttons(win);
            all.iter().find(|x| x.0 == b).unwrap().1.centre()
        };
        for (b, page) in [
            (PersonButton::Health, Page::Health),
            (PersonButton::Mood, Page::Mood),
            (PersonButton::Skills, Page::Skills),
        ] {
            s.click(at(b), false);
            assert_eq!(s.ui.skills.open_page(), Some(page));
        }
        s.click(at(PersonButton::Skills), false);
        assert_eq!(s.ui.skills.open_page(), None);
        s.click(at(PersonButton::Map), false);
        assert!(s.ui.screens.any_open());
        s.send(&[I::Back]);
        // The station's own things keep their keys.
        s.send(&[I::ToggleProduction]);
        assert!(s.ui.screens.any_open());
    }
}
