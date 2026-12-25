//! How large the menus are: as Windows shows everything on the monitor,
//! times the menu size setting, and smaller when the window has no room.
//!
//! All of the UI is laid out in *UI pixels*, `Camera::scale` of the
//! screen's to each; so are the mouse and the camera, and only the renderer
//! knows of the screen's own. No layout needs to think of the scale.

use starstrata::render::RenderBackend;

use super::glue::{camera, graphics_renderer};
use super::state::UiState;

/// The least room, in UI pixels, every window has been laid out for: with
/// less, the menus shrink instead.
const LEAST_ROOM: (f32, f32) = (1280.0, 720.0);
/// They never get smaller than this for want of room.
const LEAST_SCALE: f32 = 0.5;

/// The scale for a window of `window` screen pixels, on a monitor Windows
/// scales by `windows`, with the menu size set to `percent`.
fn scale(window: (u32, u32), windows: f32, percent: u32) -> f32 {
    let wanted = windows * percent as f32 / 100.0;
    let room = (window.0 as f32 / LEAST_ROOM.0).min(window.1 as f32 / LEAST_ROOM.1);
    wanted.min(room.max(LEAST_SCALE))
}

/// Draw the menus at the size they should be by now, on a monitor Windows
/// scales by `windows`. The world stays as large as it is, unless Windows'
/// own scaling changed.
pub(super) fn follow(
    window: (u32, u32),
    windows: f32,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) {
    let was = std::mem::replace(&mut ui.windows_scale, windows);
    let Some(renderer) = graphics_renderer(backend) else {
        return;
    };
    let scale = scale(window, windows, ui.settings.menu_size);
    if scale != renderer.camera_mut().scale() {
        renderer.set_ui_scale(scale);
    }
    if windows != was {
        let cam = renderer.camera_mut();
        cam.set_zoom(cam.zoom() * windows / was);
    }
}

/// Zoom to the start zoom setting.
pub(super) fn start_zoom(backend: &mut RenderBackend, ui: &UiState) {
    if let Some(cam) = camera(backend) {
        let zoom = starstrata::render::graphics::native::zoom_at(ui.settings.start_zoom);
        cam.set_zoom(zoom * ui.windows_scale / cam.scale());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menus_follow_windows_and_the_setting() {
        assert_eq!(scale((2560, 1369), 1.0, 100), 1.0);
        assert_eq!(scale((3840, 2089), 1.5, 100), 1.5);
        assert_eq!(scale((2560, 1369), 1.0, 125), 1.25);
        assert_eq!(scale((2560, 1369), 1.0, 75), 0.75);
    }

    #[test]
    fn the_mouse_finds_the_same_tile_whatever_the_menus_size() {
        use super::super::glue::tile_at_cursor;
        use super::super::pictures::Shown;
        let mut s = Shown::new((2560, 1369), false);
        s.free();
        let under = |s: &mut Shown, percent| {
            s.ui.settings.menu_size = percent;
            follow((2560, 1369), 1.0, &mut s.backend, &mut s.ui);
            let at = [(1300.0, 700.0), (1000.0, 500.0), (1500.0, 900.0)];
            at.map(|at| tile_at_cursor(&s.handler, &mut s.backend, at).unwrap())
        };
        let plain = under(&mut s, 100);
        assert_eq!(under(&mut s, 150), plain);
        assert_eq!(under(&mut s, 75), plain);
    }

    #[test]
    fn menus_shrink_to_a_window_without_room() {
        // A 1080p laptop that Windows scales by 150%.
        let s = scale((1920, 1010), 1.5, 100);
        assert!(1920.0 / s >= LEAST_ROOM.0 && 1010.0 / s >= LEAST_ROOM.1 - 0.01);
        assert_eq!(scale((300, 200), 1.0, 100), LEAST_SCALE);
    }
}
