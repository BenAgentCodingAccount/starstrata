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
/// Tiles shown each way from the player, along the window's longer axis,
/// when a game starts.
pub const START_TILES_EACH_WAY: u32 = 12;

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

    /// The zoom (pixels per tile) that shows `tiles` tiles across the
    /// viewport's longer axis.
    pub fn zoom_for_tiles_across(viewport_width: u32, viewport_height: u32, tiles: u32) -> f32 {
        viewport_width.max(viewport_height) as f32 / tiles.max(1) as f32
    }

    /// The zoom a game starts at: [`START_TILES_EACH_WAY`] tiles each way
    /// from the player along the longer axis, plus the player's own tile.
    pub fn start_zoom(viewport_width: u32, viewport_height: u32) -> f32 {
        Self::zoom_for_tiles_across(
            viewport_width,
            viewport_height,
            2 * START_TILES_EACH_WAY + 1,
        )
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
    fn start_zoom_fits_25_tiles_along_the_longer_axis() {
        assert_eq!(Camera::start_zoom(1600, 900), 64.0);
        assert_eq!(Camera::start_zoom(900, 1600), 64.0);
        let mut cam = Camera::new(1600, 900);
        cam.set_zoom(Camera::start_zoom(1600, 900));
        let (left, _, right, _) = cam.view_rect();
        assert_eq!(right - left, 25.0);
    }

    #[test]
    fn zoom_for_zero_tiles_does_not_divide_by_zero() {
        assert_eq!(Camera::zoom_for_tiles_across(800, 600, 0), 800.0);
    }
}
