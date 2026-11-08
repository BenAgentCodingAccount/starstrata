//! Camera public API integration tests.
//!
//! Moved from `src/render/graphics/camera.rs` inline `#[cfg(test)]` module.
//! Uses only the public `Camera` API.

use starstrata::render::graphics::camera::Camera;

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

#[test]
fn camera_new_defaults() {
    let cam = Camera::new(800, 600);
    let (x, y) = cam.position();
    assert!(approx(x, 0.0));
    assert!(approx(y, 0.0));
    assert!(approx(cam.zoom(), 1.0));
}

#[test]
fn camera_set_position_changes_position() {
    let mut cam = Camera::new(800, 600);
    cam.set_position(100.0, -50.0);
    let (x, y) = cam.position();
    assert!(approx(x, 100.0));
    assert!(approx(y, -50.0));
}

#[test]
fn camera_set_zoom_clamps_to_range() {
    let mut cam = Camera::new(800, 600);
    cam.set_zoom(0.01);
    assert!(approx(cam.zoom(), 0.1));
    cam.set_zoom(1000.0);
    assert!(approx(cam.zoom(), 256.0));
    cam.set_zoom(2.5);
    assert!(approx(cam.zoom(), 2.5));
}

#[test]
fn camera_world_to_screen_round_trip() {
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
fn camera_screen_to_world_round_trip() {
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
fn camera_view_rect_covers_viewport() {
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
