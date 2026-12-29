//! Zooming: the zoom keys and the wheel, and the catch. Zoom is free, but
//! the art is only drawn dot for dot at a few sizes ([`native::crisp_near`]),
//! so a zoom that comes to rest near one glides onto it.

use starstrata::game::GameEngine;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::native;
use starstrata::render::RenderBackend;

use super::camera_mode::{self, CameraMode};
use super::glue::{camera, window_to_fb};
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// What a press of a zoom key, or a notch of the wheel, zooms by.
pub(super) const STEP: f32 = 1.1;
/// How long nothing zooms before the catch, in seconds.
const REST: f32 = 0.12;
/// How fast it glides: what is left shrinks by this factor of `e` a second.
const GLIDE: f32 = 18.0;

/// Zooming that goes on, or that has not come to rest yet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Zooming {
    /// The zoom it began at: it is not caught where it came from.
    from: f32,
    /// The framebuffer pixel that keeps what is under it.
    about: Option<(f32, f32)>,
    /// Seconds since it last changed.
    rested: f32,
}

/// Zoom by `factor`, about the framebuffer pixel `about` when the camera is
/// free to move (else about the middle of the window).
pub(super) fn by(
    factor: f32,
    about: Option<(f32, f32)>,
    engine: &GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) {
    let Some(cam) = camera(backend) else {
        return;
    };
    let from = ui.zooming.map_or(cam.zoom(), |z| z.from);
    // Whom it follows stays in the middle.
    let free = CameraMode::of(engine) == CameraMode::GodPan && ui.following.is_none();
    let about = about.filter(|_| free);
    set(cam, cam.zoom() * factor, about, engine);
    ui.zooming = Some(Zooming {
        from,
        about,
        rested: 0.0,
    });
}

/// Zoom by the wheel's notches since the last look, about the cursor.
pub(super) fn wheel(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) {
    let notches = std::mem::take(&mut handler.wheel);
    if notches == 0 || ui.screens.blocks_held_zoom() {
        return;
    }
    let cursor = handler.cursor;
    let about = cursor.map(|(x, y)| window_to_fb(handler, backend, x as i32, y as i32));
    by(STEP.powi(notches), about, engine, backend, ui);
}

/// Let zooming come to rest: `dt` seconds after the last frame, with no zoom
/// key held. Returns whether it still moves (or is about to).
pub(super) fn settle(
    dt: f32,
    engine: &GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) -> bool {
    let (Some(zooming), Some(cam)) = (&mut ui.zooming, camera(backend)) else {
        return false;
    };
    zooming.rested += dt;
    if zooming.rested < REST {
        return true;
    }
    let to = crisp_near(cam).filter(|&to| !is(to, zooming.from));
    let Some(to) = to.filter(|&to| !is(to, cam.zoom())) else {
        ui.zooming = None;
        return false;
    };
    let left = (cam.zoom() / to).powf((-GLIDE * dt).exp());
    let next = if (left - 1.0).abs() < 0.002 {
        to
    } else {
        to * left
    };
    set(cam, next, zooming.about, engine);
    true
}

/// The zoom the camera's is near at which art is even on the screen.
fn crisp_near(cam: &Camera) -> Option<f32> {
    let on_screen = native::crisp_near(cam.zoom() * cam.scale())?;
    Some(on_screen / cam.scale())
}

fn is(a: f32, b: f32) -> bool {
    (a / b - 1.0).abs() < 1e-4
}

/// Set the zoom, as far as the camera's mode lets it, keeping what is under
/// `about` there.
fn set(cam: &mut Camera, zoom: f32, about: Option<(f32, f32)>, engine: &GameEngine) {
    let under = about.map(|(x, y)| cam.screen_to_world(x, y));
    let (least, most) = CameraMode::of(engine).zoom_limits(cam.viewport());
    cam.set_zoom(zoom.clamp(least, most));
    if let (Some((x, y)), Some(was)) = (about, under) {
        let now = cam.screen_to_world(x, y);
        let (at_x, at_y) = cam.position();
        cam.set_position(at_x + was.0 - now.0, at_y + was.1 - now.1);
    }
    camera_mode::settle(cam, engine);
}

#[cfg(test)]
mod tests {
    use super::super::pictures::Shown;
    use super::*;

    fn shown(zoom: f32) -> Shown {
        let mut s = Shown::new((1920, 1080), false);
        s.free();
        camera(&mut s.backend).unwrap().set_zoom(zoom);
        s
    }

    fn zoom(s: &mut Shown) -> f32 {
        camera(&mut s.backend).unwrap().zoom()
    }

    fn rest(s: &mut Shown) {
        for _ in 0..200 {
            settle(0.016, &s.engine, &mut s.backend, &mut s.ui);
        }
        assert_eq!(s.ui.zooming, None, "it comes to rest");
    }

    #[test]
    fn stopping_near_a_crisp_size_ends_on_it() {
        let mut s = shown(53.0);
        by(STEP, None, &s.engine, &mut s.backend, &mut s.ui);
        rest(&mut s);
        assert_eq!(zoom(&mut s), 64.0);
    }

    #[test]
    fn one_step_off_a_crisp_size_stays_off() {
        let mut s = shown(64.0);
        by(STEP, None, &s.engine, &mut s.backend, &mut s.ui);
        rest(&mut s);
        assert!((zoom(&mut s) - 64.0 * STEP).abs() < 1e-3);
    }

    #[test]
    fn halfway_between_nothing_is_caught() {
        let mut s = shown(40.0);
        by(STEP, None, &s.engine, &mut s.backend, &mut s.ui);
        rest(&mut s);
        assert!((zoom(&mut s) - 44.0).abs() < 1e-3);
    }

    #[test]
    fn the_wheel_keeps_what_is_under_the_cursor() {
        let mut s = shown(50.0);
        s.handler.cursor = Some((1300.0, 400.0));
        s.handler.wheel = 2;
        let cam = camera(&mut s.backend).unwrap();
        let before = cam.screen_to_world(1300.0, 400.0);
        wheel(&s.engine, &mut s.backend, &mut s.handler, &mut s.ui);
        rest(&mut s);
        let cam = camera(&mut s.backend).unwrap();
        let after = cam.screen_to_world(1300.0, 400.0);
        assert_eq!(cam.zoom(), 64.0);
        assert!((before.0 - after.0).abs() < 0.01 && (before.1 - after.1).abs() < 0.01);
    }
}
