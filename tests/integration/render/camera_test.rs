//! Camera public API integration tests.
//!
//! Moved from `src/render/graphics/camera.rs` inline `#[cfg(test)]` module.
//! Uses only the public `Camera` API.

use starstrata::render::graphics::camera::Camera;

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

fn approx_eps(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() < eps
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

/// zoom_step test: zoom_step(10.0, 1, 0.1) ≈ 11.0 (in)
/// and zoom_step(10.0, -1, 0.1) ≈ 9.09 (out).
/// Zooming in then out by the same dt returns the start value (±0.001).
#[test]
fn camera_zoom_step() {
    let zoom = 10.0;
    let dt = 0.1;

    // Zoom in
    let zoom_in = Camera::zoom_step(zoom, 1, dt);
    assert!(
        approx_eps(zoom_in, 11.0, 0.01),
        "zoom_step(10.0, 1, 0.1) = {}, expected ~11.0",
        zoom_in
    );

    // Zoom out
    let zoom_out = Camera::zoom_step(zoom, -1, dt);
    assert!(
        approx_eps(zoom_out, 9.09, 0.01),
        "zoom_step(10.0, -1, 0.1) = {}, expected ~9.09",
        zoom_out
    );

    // Zoom in then out by same dt should return to start (±0.001)
    let round_trip = Camera::zoom_step(zoom_in, -1, dt);
    assert!(
        approx_eps(round_trip, zoom, 0.001),
        "zoom in then out: {} != {}",
        round_trip,
        zoom
    );

    // Zoom out then in
    let round_trip2 = Camera::zoom_step(zoom_out, 1, dt);
    assert!(
        approx_eps(round_trip2, zoom, 0.001),
        "zoom out then in: {} != {}",
        round_trip2,
        zoom
    );
}

/// fit_framebuffer tests
#[test]
fn fit_framebuffer_normal_sizes() {
    // Normal HD size - no clamping
    let (w, h, ox, oy) = Camera::fit_framebuffer(1920, 1080);
    assert_eq!((w, h, ox, oy), (1920, 1080, 0, 0));

    // 4K size - no clamping
    let (w, h, ox, oy) = Camera::fit_framebuffer(3840, 2160);
    assert_eq!((w, h, ox, oy), (3840, 2160, 0, 0));
}

#[test]
fn fit_framebuffer_clamped() {
    // 8K - should be clamped to 4096 width
    let (w, h, ox, oy) = Camera::fit_framebuffer(7680, 4320);
    // 7680/4320 = 16/9 aspect ratio
    // Max dimension 4096, so fb_w = 4096, fb_h = 4096 * 9/16 = 2304
    assert_eq!((w, h), (4096, 2304));
    // Offsets: (7680-4096)/2 = 1792, (4320-2304)/2 = 1008
    assert_eq!((ox, oy), (1792, 1008));
}

#[test]
fn fit_framebuffer_portrait() {
    // Portrait orientation
    let (w, h, ox, oy) = Camera::fit_framebuffer(1080, 1920);
    assert_eq!((w, h), (1080, 1920));
    assert_eq!((ox, oy), (0, 0));
}

#[test]
fn fit_framebuffer_zero_size() {
    // Edge case: zero dimensions shouldn't panic
    let (w, h, ox, oy) = Camera::fit_framebuffer(0, 1080);
    assert_eq!((w, h, ox, oy), (0, 0, 0, 0));

    let (w, h, ox, oy) = Camera::fit_framebuffer(1920, 0);
    assert_eq!((w, h, ox, oy), (0, 0, 0, 0));

    let (w, h, ox, oy) = Camera::fit_framebuffer(0, 0);
    assert_eq!((w, h, ox, oy), (0, 0, 0, 0));
}

#[test]
fn fit_framebuffer_very_tall() {
    // Very tall window - height should be clamped to 4096
    let (w, h, ox, oy) = Camera::fit_framebuffer(100, 10000);
    assert_eq!(h, 4096);
    // Aspect ratio: 100/10000 = 0.01, so w = 4096 * 0.01 = 40.96 -> 41
    assert_eq!(w, 41);
    assert_eq!(ox, 29); // (100-41)/2 = 29.5 -> 29
    assert_eq!(oy, 2952); // (10000-4096)/2 = 2952
}

#[test]
fn fit_framebuffer_very_wide() {
    // Very wide window - width should be clamped to 4096
    let (w, h, ox, oy) = Camera::fit_framebuffer(10000, 100);
    assert_eq!(w, 4096);
    // Aspect ratio: 10000/100 = 100, so h = 4096 / 100 = 40.96 -> 41
    assert_eq!(h, 41);
    assert_eq!(ox, 2952); // (10000-4096)/2 = 2952
    assert_eq!(oy, 29); // (100-41)/2 = 29.5 -> 29
}
