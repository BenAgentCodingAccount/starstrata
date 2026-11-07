// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Camera: world↔screen transform with pan/zoom for the 2D renderer.
//!
//! Gated behind `#[cfg(feature = "graphics")]`.

/// A 2D camera that maps world coordinates to screen coordinates.
///
/// The camera has a position `(x, y)` in world space and a `zoom` factor.
/// World coordinates are transformed to screen coordinates by translating
/// so the camera sits at the center of the viewport, then scaling by zoom.
///
/// # Formulas
///
/// - `screen_x = (world_x - camera_x) * zoom + viewport_width / 2`
/// - `screen_y = (world_y - camera_y) * zoom + viewport_height / 2`
///
/// `screen_to_world` is the inverse transform.
#[derive(Debug)]
#[cfg(feature = "graphics")]
pub struct Camera {
    x: f32,
    y: f32,
    zoom: f32,
    viewport_width: u32,
    viewport_height: u32,
}

#[cfg(feature = "graphics")]
impl Camera {
    /// Create a new `Camera` centered at world `(0, 0)` with zoom `1.0`.
    pub fn new(viewport_width: u32, viewport_height: u32) -> Self {
        Camera {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
            viewport_width,
            viewport_height,
        }
    }

    /// Set the camera position in world coordinates.
    pub fn set_position(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y;
    }

    /// Set the zoom factor, clamped to `[0.1, 10.0]`.
    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(0.1, 10.0);
    }

    /// Returns the camera position in world coordinates as `(x, y)`.
    pub fn position(&self) -> (f32, f32) {
        (self.x, self.y)
    }

    /// Returns the current zoom factor.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Update the viewport dimensions (e.g. after a window resize).
    pub fn set_viewport(&mut self, width: u32, height: u32) {
        self.viewport_width = width;
        self.viewport_height = height;
    }

    /// Convert world coordinates to screen coordinates.
    pub fn world_to_screen(&self, world_x: f32, world_y: f32) -> (f32, f32) {
        let screen_x = (world_x - self.x) * self.zoom + (self.viewport_width as f32) / 2.0;
        let screen_y = (world_y - self.y) * self.zoom + (self.viewport_height as f32) / 2.0;
        (screen_x, screen_y)
    }

    /// Convert screen coordinates to world coordinates (inverse of
    /// [`world_to_screen`](Camera::world_to_screen)).
    pub fn screen_to_world(&self, screen_x: f32, screen_y: f32) -> (f32, f32) {
        let world_x = (screen_x - (self.viewport_width as f32) / 2.0) / self.zoom + self.x;
        let world_y = (screen_y - (self.viewport_height as f32) / 2.0) / self.zoom + self.y;
        (world_x, world_y)
    }

    /// Returns the axis-aligned rectangle of world coordinates currently
    /// visible in the viewport, as `(left, top, right, bottom)`.
    pub fn view_rect(&self) -> (f32, f32, f32, f32) {
        let half_w = (self.viewport_width as f32) / 2.0 / self.zoom;
        let half_h = (self.viewport_height as f32) / 2.0 / self.zoom;
        (
            self.x - half_w,
            self.y - half_h,
            self.x + half_w,
            self.y + half_h,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn new_defaults() {
        let cam = Camera::new(800, 600);
        let (x, y) = cam.position();
        assert!(approx(x, 0.0));
        assert!(approx(y, 0.0));
        assert!(approx(cam.zoom(), 1.0));
    }

    #[test]
    fn set_position_changes_position() {
        let mut cam = Camera::new(800, 600);
        cam.set_position(100.0, -50.0);
        let (x, y) = cam.position();
        assert!(approx(x, 100.0));
        assert!(approx(y, -50.0));
    }

    #[test]
    fn set_zoom_clamps_to_range() {
        let mut cam = Camera::new(800, 600);
        cam.set_zoom(0.01);
        assert!(approx(cam.zoom(), 0.1));
        cam.set_zoom(100.0);
        assert!(approx(cam.zoom(), 10.0));
        cam.set_zoom(2.5);
        assert!(approx(cam.zoom(), 2.5));
    }

    #[test]
    fn world_to_screen_round_trip() {
        let mut cam = Camera::new(800, 600);
        cam.set_position(50.0, 25.0);
        cam.set_zoom(2.0);
        let wx = 123.0;
        let wy = -47.0;
        let (sx, sy) = cam.world_to_screen(wx, wy);
        let (rx, ry) = cam.screen_to_world(sx, sy);
        assert!(approx(rx, wx));
        assert!(approx(ry, wy));
    }

    #[test]
    fn screen_to_world_round_trip() {
        let mut cam = Camera::new(800, 600);
        cam.set_position(-10.0, 10.0);
        cam.set_zoom(0.5);
        let sx = 300.0;
        let sy = 400.0;
        let (wx, wy) = cam.screen_to_world(sx, sy);
        let (rx, ry) = cam.world_to_screen(wx, wy);
        assert!(approx(rx, sx));
        assert!(approx(ry, sy));
    }

    #[test]
    fn view_rect_covers_viewport() {
        let cam = Camera::new(800, 600);
        let (l, t, r, b) = cam.view_rect();
        assert!(approx(l, -400.0));
        assert!(approx(t, -300.0));
        assert!(approx(r, 400.0));
        assert!(approx(b, 300.0));

        let mut cam = Camera::new(800, 600);
        cam.set_position(100.0, 50.0);
        cam.set_zoom(2.0);
        let (l, t, r, b) = cam.view_rect();
        assert!(approx(l, -100.0));
        assert!(approx(t, -100.0));
        assert!(approx(r, 300.0));
        assert!(approx(b, 200.0));
    }
}
