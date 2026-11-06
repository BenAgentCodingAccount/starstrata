// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Softbuffer renderer: placeholder framebuffer guardrails.
//!
//! Gated behind `#[cfg(feature = "graphics")]`. This is a placeholder until
//! Phase 2: it validates dimensions and byte budget **before** any
//! `softbuffer::Buffer` would be allocated, but does not construct one.
//!
//! Framebuffers are billed to the framebuffer pool
//! ([`MAX_FRAMEBUFFER_BYTES`]) only, never to the resource pool.

use crate::render::graphics::limits::*;

/// Placeholder softbuffer renderer.
///
/// Framebuffer dimensions and byte budget are validated on construction and
/// resize. No `softbuffer::Buffer` is allocated (that lands in Phase 2).
pub struct SoftbufferRenderer {
    width: u32,
    height: u32,
}

impl SoftbufferRenderer {
    /// Create a new renderer for `width` x `height` pixels.
    ///
    /// Rejects before any buffer allocation when:
    /// - either dimension exceeds [`MAX_FRAMEBUFFER_DIMENSION`]
    /// - `width * height * 4` (RGBA8) exceeds [`MAX_FRAMEBUFFER_BYTES`]
    pub fn new(width: u32, height: u32) -> Result<Self, AssetSizeError> {
        if width > MAX_FRAMEBUFFER_DIMENSION || height > MAX_FRAMEBUFFER_DIMENSION {
            return Err(AssetSizeError::FramebufferTooLarge {
                actual: width.max(height) as usize,
                limit: MAX_FRAMEBUFFER_DIMENSION as usize,
            });
        }

        let bytes = (width as usize) * (height as usize) * 4;
        if bytes > MAX_FRAMEBUFFER_BYTES {
            return Err(AssetSizeError::FramebufferTooLarge {
                actual: bytes,
                limit: MAX_FRAMEBUFFER_BYTES,
            });
        }

        Ok(SoftbufferRenderer { width, height })
    }

    /// Resize the framebuffer to `width` x `height` pixels.
    ///
    /// Same validation as [`SoftbufferRenderer::new`]; no buffer is
    /// reallocated in this placeholder.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), AssetSizeError> {
        if width > MAX_FRAMEBUFFER_DIMENSION || height > MAX_FRAMEBUFFER_DIMENSION {
            return Err(AssetSizeError::FramebufferTooLarge {
                actual: width.max(height) as usize,
                limit: MAX_FRAMEBUFFER_DIMENSION as usize,
            });
        }

        let bytes = (width as usize) * (height as usize) * 4;
        if bytes > MAX_FRAMEBUFFER_BYTES {
            return Err(AssetSizeError::FramebufferTooLarge {
                actual: bytes,
                limit: MAX_FRAMEBUFFER_BYTES,
            });
        }

        self.width = width;
        self.height = height;
        Ok(())
    }

    /// Returns the current width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the current height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_rejects_oversized_dimension() {
        let err = SoftbufferRenderer::new(MAX_FRAMEBUFFER_DIMENSION + 1, 100).unwrap_err();
        matches!(err, AssetSizeError::FramebufferTooLarge { .. });
    }

    #[test]
    fn new_rejects_oversized_bytes() {
        // 2048 x 2048 x 4 = 16 MiB == MAX_FRAMEBUFFER_BYTES (allowed).
        let _ = SoftbufferRenderer::new(2048, 2048).unwrap();
        // One pixel more in either dimension exceeds the byte cap.
        let err = SoftbufferRenderer::new(2049, 2048).unwrap_err();
        matches!(err, AssetSizeError::FramebufferTooLarge { .. });
    }

    #[test]
    fn resize_validates_before_allocation() {
        let mut r = SoftbufferRenderer::new(100, 100).unwrap();
        let err = r.resize(MAX_FRAMEBUFFER_DIMENSION + 1, 100).unwrap_err();
        matches!(err, AssetSizeError::FramebufferTooLarge { .. });
        // Dimensions unchanged after failed resize.
        assert_eq!(r.width(), 100);
        assert_eq!(r.height(), 100);
    }
}
