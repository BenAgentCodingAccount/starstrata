//! What the camera does: follow the possessed person close up, or, with
//! nobody possessed, pan freely over the station and its ships.

use starstrata::game::grid::TRANSFORM_UNITS_PER_TILE;
use starstrata::game::GameEngine;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::snapshot::{afloat, Afloat};

/// Fewest tiles the zoom shows along the window's longer side.
const CLOSEST_TILES: f32 = 9.0;
/// Most tiles it shows while following someone.
const MOST_FOLLOWING: f32 = 81.0;
/// Most tiles it shows panning freely: the whole station and its ships.
const MOST_FREE: f32 = 241.0;
/// Free panning covers this much of the window's longer side a second.
const PAN_RATE: f32 = 0.8;

/// The camera's mode. Never stored: it follows from who is possessed
/// ([`CameraMode::of`]), so the two can't disagree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CameraMode {
    /// Nobody is possessed and no ship flown: the camera pans freely.
    GodPan,
    /// The camera stays on the possessed person, or on whom the player
    /// flies a ship through.
    LockedFollow,
}

impl CameraMode {
    pub fn of(engine: &GameEngine) -> Self {
        match engine.is_camera_free() {
            false => CameraMode::LockedFollow,
            true => CameraMode::GodPan,
        }
    }

    /// The least and most zoom (pixels per tile) on a `viewport`.
    pub(super) fn zoom_limits(self, viewport: (u32, u32)) -> (f32, f32) {
        let side = viewport.0.max(viewport.1) as f32;
        let most = match self {
            CameraMode::GodPan => MOST_FREE,
            CameraMode::LockedFollow => MOST_FOLLOWING,
        };
        (side / most, side / CLOSEST_TILES)
    }
}

/// Put the camera where its mode wants it: on the possessed person, or kept
/// over the grids; the zoom within the mode's limits.
pub(super) fn settle(cam: &mut Camera, engine: &GameEngine) {
    let mode = CameraMode::of(engine);
    let (least, most) = mode.zoom_limits(cam.viewport());
    cam.set_zoom(cam.zoom().clamp(least, most));
    match mode {
        CameraMode::LockedFollow => {
            if let Some(pos) = engine.followed_position() {
                // Tile centre, matching the tilemap and sprite renderers.
                cam.set_position(f32::from(pos.x) + 0.5, f32::from(pos.y) + 0.5);
            } else if let Some(afloat) = afloat(engine, 65536) {
                let (x, y) = afloat.camera();
                cam.set_position(x, y);
            }
        }
        CameraMode::GodPan => {
            let (left, top, right, bottom) = bounds(engine);
            let (x, y) = cam.position();
            cam.set_position(x.clamp(left, right), y.clamp(top, bottom));
        }
    }
}

/// Follow the possessed person from further left, so that they stand at the
/// right of the window, clear of a menu on its left. Adrift they are where
/// `afloat` has them this frame.
pub(super) fn make_room(cam: &mut Camera, engine: &GameEngine, afloat: Option<Afloat>) {
    settle(cam, engine);
    glide(cam, afloat);
    let across = cam.viewport().0 as f32 / cam.zoom();
    cam.pan_screen(-across * 0.3, 0.0);
}

/// Keep someone adrift in the middle as they glide between ticks.
pub(super) fn glide(cam: &mut Camera, afloat: Option<Afloat>) {
    if let Some((x, y)) = afloat.map(|a| a.camera()) {
        cam.set_position(x, y);
    }
}

/// Start the camera for a game just begun or loaded: on the possessed
/// person, or on the middle of the grid in view.
pub(super) fn start(cam: &mut Camera, engine: &GameEngine) {
    let map = &engine.view_level().tile_map;
    cam.set_position(f32::from(map.width()) / 2.0, f32::from(map.height()) / 2.0);
    settle(cam, engine);
}

/// Pan freely for `dt` seconds towards `(dx, dy)` (each -1 to 1, along the
/// screen), as fast on screen at any zoom. Returns whether it moved.
pub(super) fn steer(cam: &mut Camera, (dx, dy): (i8, i8), dt: f32) -> bool {
    if (dx, dy) == (0, 0) {
        return false;
    }
    let (w, h) = cam.viewport();
    let mut step = w.max(h) as f32 / cam.zoom() * PAN_RATE * dt;
    if dx != 0 && dy != 0 {
        step *= std::f32::consts::FRAC_1_SQRT_2;
    }
    cam.pan_screen(f32::from(dx) * step, f32::from(dy) * step);
    true
}

/// The rectangle around every grid of the sector in view, in the view grid's tiles:
/// `(left, top, right, bottom)`. The view grid itself is always in it.
fn bounds(engine: &GameEngine) -> (f32, f32, f32, f32) {
    let view = engine.view_grid().transform;
    let mut out = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for grid in engine.grids().in_sector(engine.view_grid().sector) {
        let Some(level) = grid.level(grid.levels.lowest()) else {
            continue;
        };
        let pose = grid.transform.relative_to(&view);
        let units = |tiles: u16| i64::from(tiles) * TRANSFORM_UNITS_PER_TILE;
        let (w, h) = (
            units(level.tile_map.width()),
            units(level.tile_map.height()),
        );
        for (x, y) in [(0, 0), (w, 0), (0, h), (w, h)] {
            let (x, y) = pose.to_parent(x, y);
            let tiles = |v: i64| v as f32 / TRANSFORM_UNITS_PER_TILE as f32;
            out.0 = out.0.min(tiles(x));
            out.1 = out.1.min(tiles(y));
            out.2 = out.2.max(tiles(x));
            out.3 = out.3.max(tiles(y));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn across(cam: &Camera) -> f32 {
        let (left, _, right, _) = cam.view_rect();
        right - left
    }

    #[test]
    fn following_locks_on_and_keeps_the_zoom_close() {
        let engine = GameEngine::new_demo_scene();
        let mut cam = Camera::new(1600, 900);
        cam.set_position(3.0, 4.0);
        cam.set_zoom(0.5);
        settle(&mut cam, &engine);
        let at = engine.player_position().unwrap();
        assert_eq!(cam.position(), (at.x as f32 + 0.5, at.y as f32 + 0.5));
        assert!((across(&cam) - MOST_FOLLOWING).abs() < 0.01);
        cam.set_zoom(250.0);
        settle(&mut cam, &engine);
        assert!((across(&cam) - CLOSEST_TILES).abs() < 0.01);
    }

    #[test]
    fn free_the_camera_stays_where_it_was_and_zooms_out_further() {
        let mut engine = GameEngine::new_demo_scene();
        let mut cam = Camera::new(1600, 900);
        settle(&mut cam, &engine);
        let at = cam.position();
        engine.release_player();
        settle(&mut cam, &engine);
        assert_eq!(cam.position(), at);
        cam.set_zoom(0.5);
        settle(&mut cam, &engine);
        assert!((across(&cam) - MOST_FREE).abs() < 0.01);
        // It can't be lost in empty space.
        cam.set_position(-9000.0, 9000.0);
        settle(&mut cam, &engine);
        let (left, _, _, bottom) = bounds(&engine);
        assert_eq!(cam.position(), (left, bottom));
    }

    #[test]
    fn panning_is_as_fast_on_screen_at_any_zoom() {
        let mut cam = Camera::new(1000, 500);
        for zoom in [10.0, 40.0] {
            cam.set_zoom(zoom);
            cam.set_position(50.0, 50.0);
            assert!(steer(&mut cam, (1, 0), 0.5));
            let moved = (cam.position().0 - 50.0) * zoom;
            assert!((moved - 1000.0 * PAN_RATE * 0.5).abs() < 0.1, "{moved}");
        }
        assert!(!steer(&mut cam, (0, 0), 0.5));
    }

    #[test]
    fn following_allows_every_start_zoom() {
        use starstrata::render::graphics::native::zoom_at;
        for percent in starstrata::render::ui::START_ZOOMS {
            let (least, most) = CameraMode::LockedFollow.zoom_limits((1920, 1080));
            assert!((least..=most).contains(&zoom_at(percent)), "{percent}%");
        }
    }
}
