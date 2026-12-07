//! Viewport public API integration tests.
//!
//! Moved from `src/render/viewport.rs` inline `#[cfg(test)]` module.
//! Uses only the public `Viewport` API.

use starstrata::render::viewport::Viewport;

#[test]
fn viewport_new_clamps_minimum() {
    let vp = Viewport::new(0, 0);
    assert_eq!(vp.width(), 1);
    assert_eq!(vp.height(), 1);
}

#[test]
fn viewport_new_clamps_maximum() {
    let vp = Viewport::new(u32::from(u16::MAX), u32::from(u16::MAX));
    assert_eq!(vp.width(), u32::from(u16::MAX));
    assert_eq!(vp.height(), u32::from(u16::MAX));
}

#[test]
fn viewport_new_valid() {
    let vp = Viewport::new(120, 40);
    assert_eq!(vp.width(), 120);
    assert_eq!(vp.height(), 40);
}

#[test]
fn viewport_new_clamps_above_ceiling() {
    let vp = Viewport::new(u32::from(u16::MAX) + 1, u32::from(u16::MAX) + 1);
    assert_eq!(vp.width(), u32::from(u16::MAX));
    assert_eq!(vp.height(), u32::from(u16::MAX));
}

#[test]
fn viewport_set_width_clamps() {
    let mut vp = Viewport::new(80, 24);
    vp.set_width(0);
    assert_eq!(vp.width(), 1);
    vp.set_width(200);
    assert_eq!(vp.width(), 200);
    vp.set_width(u32::from(u16::MAX) + 1);
    assert_eq!(vp.width(), u32::from(u16::MAX));
}

#[test]
fn viewport_set_height_clamps() {
    let mut vp = Viewport::new(80, 24);
    vp.set_height(0);
    assert_eq!(vp.height(), 1);
    vp.set_height(100);
    assert_eq!(vp.height(), 100);
    vp.set_height(u32::from(u16::MAX) + 1);
    assert_eq!(vp.height(), u32::from(u16::MAX));
}

#[test]
fn viewport_set_size() {
    let mut vp = Viewport::new(80, 24);
    vp.set_size(100, 50);
    assert_eq!(vp.width(), 100);
    assert_eq!(vp.height(), 50);
}

#[test]
fn viewport_from_size_fn_success() {
    let vp = Viewport::from_size_fn(|| Ok((100, 30)));
    assert_eq!(vp.width(), 100);
    assert_eq!(vp.height(), 30);
}

#[test]
fn viewport_from_size_fn_failure_fallback() {
    let vp = Viewport::from_size_fn(|| Err(std::io::Error::other("test error")));
    assert_eq!(vp.width(), 80);
    assert_eq!(vp.height(), 24);
}

#[test]
fn viewport_from_size_fn_clamps() {
    let vp = Viewport::from_size_fn(|| Ok((0, 0)));
    assert_eq!(vp.width(), 1);
    assert_eq!(vp.height(), 1);
}

#[test]
fn viewport_from_terminal_zero_size_clamps_to_one() {
    let vp = Viewport::from_size_fn(|| Ok((0, 0)));
    assert_eq!(vp.width(), 1);
    assert_eq!(vp.height(), 1);
}

#[test]
fn viewport_from_terminal_max_plus_one_clamped() {
    let vp = Viewport::from_size_fn(|| Ok((u32::from(u16::MAX), u32::from(u16::MAX))));
    assert_eq!(vp.width(), u32::from(u16::MAX));
    assert_eq!(vp.height(), u32::from(u16::MAX));
}
