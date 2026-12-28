//! The top of the window: the speed buttons and the ship's clock, which take
//! clicks (the clock opens everyone's schedules), and what
//! is read there: the level, what the player is doing, and whether they
//! command people or are one.

use starstrata::game::GameEngine;
use starstrata::render::clock::{clock, clock_rect};
use starstrata::render::hud::{doing_badge, level_badge, mode_badge};
use starstrata::render::speed_buttons::{speed_at, speed_buttons};
use starstrata::render::ui::UiElement;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::window_to_fb;
use super::state::UiState;
use super::time_control::SimSpeed;
use crate::app::winit_input::WinitInputHandler;

/// Everything there, with the player's level `z` in view.
pub(super) fn elements(
    z: i16,
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Vec<UiElement> {
    let width = backend.width();
    let cursor = handler.cursor.filter(|_| !ui.screens.any_open());
    let cursor = cursor.map(|(x, y)| pixel(window_to_fb(handler, backend, x as i32, y as i32)));
    let mut out = speed_buttons(ui.speed().factor(), width, cursor);
    out.extend(clock(engine.ship_time(), width, cursor));
    // The helm's display says the rest.
    if engine.piloting().is_some() {
        return out;
    }
    out.push(level_badge(z, width));
    let player = engine.player();
    out.push(mode_badge(
        player.map(|p| engine.person_name(p)).as_deref(),
        width,
    ));
    if let Some(player) = player {
        let pulled = engine.pulled_by(player).map(|(_, name)| name);
        out.extend(doing_badge(
            engine.resting(player),
            engine.rest_of(player).map(|r| r.pct),
            engine.fun_of(player),
            pulled.as_deref(),
            width,
        ));
    }
    out
}

/// Whether framebuffer pixel `fb` is on a button: the world under it is
/// neither hovered nor aimed at.
pub(super) fn covers(fb: (f32, f32), backend: &RenderBackend) -> bool {
    speed_at(backend.width(), pixel(fb)).is_some() || on_clock(fb, backend)
}

fn on_clock(fb: (f32, f32), backend: &RenderBackend) -> bool {
    let (x, y) = pixel(fb);
    clock_rect(backend.width()).contains(x, y)
}

/// Take `input` if it is a click on a button; only the left button presses
/// it. Returns whether it was taken.
pub(super) fn click(
    input: StarstrataInput,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) -> bool {
    use StarstrataInput as I;
    let (I::MouseLeft { x, y } | I::MouseRight { x, y }) = input else {
        return false;
    };
    let fb = window_to_fb(handler, backend, x, y);
    let pressed = matches!(input, I::MouseLeft { .. });
    if on_clock(fb, backend) {
        if pressed {
            ui.skills.toggle_schedule();
        }
        return true;
    }
    let time = &mut ui.time;
    let Some(speed) = speed_at(backend.width(), pixel(fb)) else {
        return false;
    };
    if pressed {
        match speed {
            0 => time.toggle_pause(),
            1 => time.set(SimSpeed::Normal),
            2 => time.set(SimSpeed::Fast),
            _ => time.set(SimSpeed::SuperFast),
        }
    }
    true
}

fn pixel((x, y): (f32, f32)) -> (i32, i32) {
    (x as i32, y as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use starstrata::render::terminal::TerminalRenderer;

    #[test]
    fn clicking_the_buttons_sets_the_speed_and_takes_the_click() {
        let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
        backend.resize(800, 600).unwrap();
        let handler = WinitInputHandler {
            window_size: (800, 600),
            ..Default::default()
        };
        let mut ui = UiState::default();
        let button = |speed| (0..800).find(|&x| speed_at(800, (x, 20)) == Some(speed));
        let mut press = |speed, left| {
            let (x, y) = (button(speed).unwrap(), 20);
            let input = if left {
                StarstrataInput::MouseLeft { x, y }
            } else {
                StarstrataInput::MouseRight { x, y }
            };
            assert!(click(input, &mut backend, &handler, &mut ui));
            ui.speed()
        };
        assert_eq!(press(3, true), SimSpeed::SuperFast);
        assert_eq!(press(0, true), SimSpeed::Paused);
        assert_eq!(press(1, false), SimSpeed::Paused, "a right click does not");
        assert_eq!(press(0, true), SimSpeed::SuperFast);
        assert_eq!(press(2, true), SimSpeed::Fast);
        let world = StarstrataInput::MouseLeft { x: 400, y: 300 };
        assert!(!click(world, &mut backend, &handler, &mut ui));
        let (x, y) = clock_rect(800).centre();
        let time = StarstrataInput::MouseLeft { x, y };
        assert!(click(time, &mut backend, &handler, &mut ui));
        assert!(ui.skills.open, "the clock opens the schedules");
    }
}
