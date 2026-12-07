//! FrameBuffer public API integration tests.
//!
//! Moved from `src/render/graphics/framebuffer.rs` inline `#[cfg(test)]`
//! module. Uses only the public `FrameBuffer` and `Color` API.

use starstrata::render::graphics::framebuffer::{Color, FrameBuffer};
use starstrata::render::graphics::limits::MAX_FRAMEBUFFER_DIMENSION;

#[test]
fn framebuffer_new_creates_zeroed_buffer() {
    let fb = FrameBuffer::new(4, 2).unwrap();
    assert_eq!(fb.width(), 4);
    assert_eq!(fb.height(), 2);
    assert_eq!(fb.stride(), 16);
    assert_eq!(fb.as_bytes().len(), 32);
    assert!(fb.as_bytes().iter().all(|&b| b == 0));
}

#[test]
fn framebuffer_new_rejects_zero_dimensions() {
    assert!(FrameBuffer::new(0, 10).is_err());
    assert!(FrameBuffer::new(10, 0).is_err());
    assert!(FrameBuffer::new(0, 0).is_err());
}

#[test]
fn framebuffer_new_rejects_oversized_dimension() {
    let err = FrameBuffer::new(MAX_FRAMEBUFFER_DIMENSION + 1, 10).unwrap_err();
    assert!(!err.to_string().is_empty());
}

#[test]
fn framebuffer_new_rejects_oversized_bytes() {
    // 2048 x 2048 x 4 == MAX_FRAMEBUFFER_BYTES (allowed).
    let _ = FrameBuffer::new(MAX_FRAMEBUFFER_DIMENSION, MAX_FRAMEBUFFER_DIMENSION).unwrap();
    // One pixel more exceeds the byte cap.
    let err =
        FrameBuffer::new(MAX_FRAMEBUFFER_DIMENSION + 1, MAX_FRAMEBUFFER_DIMENSION).unwrap_err();
    assert!(!err.to_string().is_empty());
}

#[test]
fn framebuffer_fill_rect_and_pixel_readback() {
    let mut fb = FrameBuffer::new(4, 4).unwrap();
    let red = Color {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    fb.fill_rect(1, 1, 2, 2, red).unwrap();

    assert_eq!(
        fb.pixel(0, 0),
        Some(Color {
            r: 0,
            g: 0,
            b: 0,
            a: 0
        })
    );
    assert_eq!(fb.pixel(1, 1), Some(red));
    assert_eq!(fb.pixel(2, 2), Some(red));
    assert_eq!(
        fb.pixel(3, 3),
        Some(Color {
            r: 0,
            g: 0,
            b: 0,
            a: 0
        })
    );
}

#[test]
fn framebuffer_fill_rect_rejects_out_of_bounds() {
    let mut fb = FrameBuffer::new(4, 4).unwrap();
    let red = Color {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    // Origin outside the buffer.
    assert!(fb.fill_rect(4, 0, 1, 1, red).is_err());
    assert!(fb.fill_rect(0, 4, 1, 1, red).is_err());
    // Rectangle extending past the right/bottom edge.
    assert!(fb.fill_rect(3, 0, 2, 1, red).is_err());
    assert!(fb.fill_rect(0, 3, 1, 2, red).is_err());
}

#[test]
fn framebuffer_pixel_out_of_bounds_returns_none() {
    let fb = FrameBuffer::new(4, 4).unwrap();
    assert_eq!(fb.pixel(4, 0), None);
    assert_eq!(fb.pixel(0, 4), None);
    assert_eq!(fb.pixel(99, 99), None);
}

#[test]
fn framebuffer_stride_calculation() {
    let fb = FrameBuffer::new(7, 3).unwrap();
    assert_eq!(fb.stride(), 7 * 4);
    assert_eq!(fb.as_bytes().len(), 7 * 3 * 4);
}
