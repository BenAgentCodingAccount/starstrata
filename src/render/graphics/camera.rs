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
/// with the offset from the camera first turned by the camera's **turn**
/// (clockwise, y down; none by default). The turn keeps the "up" of the
/// player's dock tree at the top of the screen when the player stands on a
/// grid docked a quarter turn round (see `docs/design/grids.md`).
///
/// `screen_to_world` is the inverse transform.
#[derive(Debug, Clone, PartialEq)]
#[cfg(feature = "graphics")]
pub struct Camera {
    x: f32,
    y: f32,
    zoom: f32,
    viewport_width: u32,
    viewport_height: u32,
    /// Screen pixels to one of the camera's (see [`Self::scale`]).
    scale: f32,
    /// See [`Self::set_travel`].
    travel: f32,
    /// Cosine and sine of the turn (clockwise, y down).
    cos: f32,
    sin: f32,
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
            scale: 1.0,
            travel: 0.0,
            cos: 1.0,
            sin: 0.0,
        }
    }

    /// Screen pixels to each pixel of the viewport, in which the UI and the
    /// mouse are given too: 1 unless the menus are drawn larger or smaller.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// See a `width` x `height` pixel screen at `scale` ([`Self::scale`]),
    /// the world as large on it as before.
    pub fn set_screen(&mut self, (width, height): (u32, u32), scale: f32) {
        let room = |v: u32| ((v as f32 / scale) as u32).max(1);
        self.set_viewport(room(width), room(height));
        self.set_zoom(self.zoom * self.scale / scale);
        self.scale = scale;
    }

    /// How far a ship under way has gone past the far stars, in tiles.
    pub fn set_travel(&mut self, tiles: f32) {
        self.travel = tiles;
    }

    pub fn travel(&self) -> f32 {
        self.travel
    }

    /// Turn the view by binary angle `angle` (65536 a whole turn,
    /// clockwise on screen) about the camera position. Quarter turns are
    /// exact.
    pub fn set_turn(&mut self, angle: u16) {
        use crate::game::trig::{cos_q30, sin_q30, ONE_Q30};
        let one = ONE_Q30 as f32;
        self.cos = cos_q30(angle) as f32 / one;
        self.sin = sin_q30(angle) as f32 / one;
    }

    /// The turn's cosine and sine (`(1, 0)` unturned).
    pub fn turn(&self) -> (f32, f32) {
        (self.cos, self.sin)
    }

    /// Whether the view is turned at all.
    pub fn is_turned(&self) -> bool {
        !(self.sin == 0.0 && self.cos == 1.0)
    }

    /// Move the camera by `(dx, dy)` screen-aligned tiles: "up" is always
    /// the top of the screen, however the view is turned.
    pub fn pan_screen(&mut self, dx: f32, dy: f32) {
        let (wx, wy) = (
            self.cos * dx + self.sin * dy,
            -self.sin * dx + self.cos * dy,
        );
        self.x += wx;
        self.y += wy;
    }

    /// Set the camera position in world coordinates.
    pub fn set_position(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y;
    }

    /// Set the zoom factor, clamped to `[0.1, 256.0]`.
    ///
    /// The upper bound allows tile sizes up to 256px (matching
    /// [`MAX_FRAMEBUFFER_DIMENSION`]/8 for reasonable multi-tile viewports).
    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(0.1, 256.0);
    }

    /// Returns the camera position in world coordinates as `(x, y)`.
    pub fn position(&self) -> (f32, f32) {
        (self.x, self.y)
    }

    /// Returns the current zoom factor.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Viewport size in pixels, `(width, height)`.
    pub fn viewport(&self) -> (u32, u32) {
        (self.viewport_width, self.viewport_height)
    }

    /// Update the viewport dimensions (e.g. after a window resize).
    pub fn set_viewport(&mut self, width: u32, height: u32) {
        self.viewport_width = width;
        self.viewport_height = height;
    }

    /// Convert world coordinates to screen coordinates.
    pub fn world_to_screen(&self, world_x: f32, world_y: f32) -> (f32, f32) {
        let (dx, dy) = (world_x - self.x, world_y - self.y);
        let (tx, ty) = (self.cos * dx - self.sin * dy, self.sin * dx + self.cos * dy);
        let screen_x = tx * self.zoom + (self.viewport_width as f32) / 2.0;
        let screen_y = ty * self.zoom + (self.viewport_height as f32) / 2.0;
        (screen_x, screen_y)
    }

    /// Convert screen coordinates to world coordinates (inverse of
    /// [`world_to_screen`](Camera::world_to_screen)).
    pub fn screen_to_world(&self, screen_x: f32, screen_y: f32) -> (f32, f32) {
        let tx = (screen_x - (self.viewport_width as f32) / 2.0) / self.zoom;
        let ty = (screen_y - (self.viewport_height as f32) / 2.0) / self.zoom;
        let world_x = self.cos * tx + self.sin * ty + self.x;
        let world_y = -self.sin * tx + self.cos * ty + self.y;
        (world_x, world_y)
    }

    /// Returns the axis-aligned rectangle of world coordinates currently
    /// visible in the viewport, as `(left, top, right, bottom)`: with a
    /// turn, the smallest one holding the turned viewport.
    pub fn view_rect(&self) -> (f32, f32, f32, f32) {
        let w = (self.viewport_width as f32) / 2.0 / self.zoom;
        let h = (self.viewport_height as f32) / 2.0 / self.zoom;
        let (c, s) = (self.cos.abs(), self.sin.abs());
        let (half_w, half_h) = (c * w + s * h, s * w + c * h);
        (
            self.x - half_w,
            self.y - half_h,
            self.x + half_w,
            self.y + half_h,
        )
    }

    /// Returns `true` if the world point `(wx, wy)` lies within the camera's
    /// view rect. Used by renderers to cull entities outside the viewport.
    pub fn world_point_visible(&self, wx: f32, wy: f32) -> bool {
        let (left, top, right, bottom) = self.view_rect();
        wx >= left && wx <= right && wy >= top && wy <= bottom
    }

    /// Returns `true` if the screen-space rect `[left, right) x [top, bottom)`
    /// overlaps the framebuffer `[0, viewport_width) x [0, viewport_height)`.
    /// Used by renderers to cull tiles or sprites whose screen rect lies
    /// entirely outside the visible area.
    pub fn screen_rect_visible(&self, left: f32, top: f32, right: f32, bottom: f32) -> bool {
        right > 0.0
            && bottom > 0.0
            && left < self.viewport_width as f32
            && top < self.viewport_height as f32
    }

    /// Compute the zoom factor so that a rectangle of `tiles_w` x `tiles_h`
    /// tiles fills `fill` fraction of the viewport on the tighter axis.
    ///
    /// The zoom is computed as `min(viewport_width / tiles_w, viewport_height / tiles_h) * fill`.
    /// This is a pure function of the viewport and tile dimensions; it does not
    /// modify the camera.
    pub fn fit_zoom(
        viewport_width: u32,
        viewport_height: u32,
        tiles_w: u32,
        tiles_h: u32,
        fill: f32,
    ) -> f32 {
        let zoom_x = viewport_width as f32 / tiles_w as f32;
        let zoom_y = viewport_height as f32 / tiles_h as f32;
        zoom_x.min(zoom_y) * fill
    }

    /// Compute the zoom factor after a zoom step in direction `dir` (-1 for out, 1 for in)
    /// over time `dt`, using multiplicative steps scaled by dt.
    ///
    /// The zoom factor changes by `ZOOM_FACTOR^(dir * dt * 10.0)`, where `ZOOM_FACTOR = 1.1`.
    /// This matches the held-zoom logic in main.rs, making zoom speed frame-rate independent.
    ///
    /// # Example
    /// ```
    /// use starstrata::render::graphics::camera::Camera;
    /// let zoom = Camera::zoom_step(10.0, 1, 0.1); // ≈ 11.0
    /// let zoom = Camera::zoom_step(10.0, -1, 0.1); // ≈ 9.09
    /// ```
    pub fn zoom_step(zoom: f32, dir: i8, dt: f32) -> f32 {
        const ZOOM_FACTOR: f32 = 1.1;
        let exponent = dir as f32 * dt * 10.0;
        zoom * ZOOM_FACTOR.powf(exponent)
    }

    /// Calculate the framebuffer size and centering offset for a given window size.
    ///
    /// Returns `(fb_w, fb_h, offset_x, offset_y)` where:
    /// - `fb_w`, `fb_h` are the framebuffer dimensions (clamped to `MAX_FRAMEBUFFER_DIMENSION`)
    /// - `offset_x`, `offset_y` are the top-left position of the framebuffer within the window
    ///   (centering the framebuffer with letterboxing if needed)
    ///
    /// The framebuffer maintains the window's aspect ratio and is clamped to
    /// `MAX_FRAMEBUFFER_DIMENSION` on the larger axis.
    pub fn fit_framebuffer(win_w: u32, win_h: u32) -> (u32, u32, u32, u32) {
        use crate::render::graphics::limits::MAX_FRAMEBUFFER_DIMENSION;

        if win_w == 0 || win_h == 0 {
            return (0, 0, 0, 0);
        }

        // Calculate aspect ratio and fit to max dimension
        let aspect = win_w as f32 / win_h as f32;

        let (fb_w, fb_h) = if win_w > win_h {
            // Landscape or square: width is the limiting factor
            let fb_w = win_w.min(MAX_FRAMEBUFFER_DIMENSION);
            let fb_h = ((fb_w as f32 / aspect).round() as u32).min(MAX_FRAMEBUFFER_DIMENSION);
            (fb_w, fb_h)
        } else {
            // Portrait: height is the limiting factor
            let fb_h = win_h.min(MAX_FRAMEBUFFER_DIMENSION);
            let fb_w = ((fb_h as f32 * aspect).round() as u32).min(MAX_FRAMEBUFFER_DIMENSION);
            (fb_w, fb_h)
        };

        // Calculate centering offsets
        let offset_x = (win_w.saturating_sub(fb_w)) / 2;
        let offset_y = (win_h.saturating_sub(fb_h)) / 2;

        (fb_w, fb_h, offset_x, offset_y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scaled_screen_shows_the_world_as_large() {
        let mut cam = Camera::new(1920, 1080);
        cam.set_zoom(64.0);
        cam.set_screen((1920, 1080), 1.25);
        assert_eq!(cam.viewport(), (1536, 864));
        assert_eq!(cam.zoom() * cam.scale(), 64.0);
        cam.set_screen((1920, 1080), 1.0);
        assert_eq!((cam.viewport(), cam.zoom()), ((1920, 1080), 64.0));
    }

    #[test]
    fn a_turned_view_maps_both_ways_and_pans_along_the_screen() {
        let mut cam = Camera::new(400, 200);
        cam.set_zoom(10.0);
        cam.set_position(5.0, 5.0);
        cam.set_turn(0x8000); // half a turn
        assert!(cam.is_turned());
        // A point right of the camera shows left of the screen centre.
        let (sx, sy) = cam.world_to_screen(6.0, 5.0);
        assert!((sx - 190.0).abs() < 1e-4 && (sy - 100.0).abs() < 1e-4);
        let (wx, wy) = cam.screen_to_world(sx, sy);
        assert!((wx - 6.0).abs() < 1e-4 && (wy - 5.0).abs() < 1e-4);
        // Panning "up" the screen moves the camera down the world.
        cam.pan_screen(0.0, -1.0);
        assert_eq!(cam.position(), (5.0, 6.0));
        // A quarter turn swaps the visible rectangle's sides.
        cam.set_turn(0x4000);
        let (l, t, r, b) = cam.view_rect();
        assert!((r - l - 20.0).abs() < 1e-4 && (b - t - 40.0).abs() < 1e-4);
        cam.set_turn(0);
        assert!(!cam.is_turned());
    }
}
