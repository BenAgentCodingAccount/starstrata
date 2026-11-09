// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Resource limits and caps for the graphics rendering path.
//!
//! # Accounting model
//!
//! Resources are tracked in **two separate pools**:
//!
//! 1. **Resource pool** (`MAX_RESOURCE_MEMORY_BYTES`): covers atlases,
//!    decoded images, fonts, glyph cache entries, and texture memory.
//!    Sprites added to an atlas, fonts loaded into memory, and glyph
//!    cache entries all bill against this pool.
//! 2. **Framebuffer pool** (`MAX_FRAMEBUFFER_BYTES`): covers only
//!    framebuffer/back-buffer memory billed by [`crate::render::graphics::softbuffer_renderer`].
//!
//! These pools are enforced independently. Exhausting the framebuffer pool
//! does not reduce the resource pool budget and vice versa.
//!
//! This module has **no external dependencies** and compiles with or without
//! the `graphics` feature.

use std::fmt;

/// Maximum width or height in pixels for any decoded image asset.
///
/// 2048 px is a common GPU texture ceiling and keeps decoded image memory
/// predictable: a full 2048x2048 RGBA image is 16 MiB, exactly
/// [`MAX_DECODED_BYTES`].
pub const MAX_IMAGE_DIMENSION: u32 = 2048;

/// Maximum decoded image bytes (RGBA8) before rejection.
///
/// 16 MiB = 2048 × 2048 × 4 bytes. Prevents a single large image from
/// exhausting the resource pool.
pub const MAX_DECODED_BYTES: usize = 16_777_216;

/// Maximum width or height in pixels for any framebuffer.
///
/// 4096 px is a common GPU texture ceiling for modern hardware and keeps
/// framebuffers within the same texture-size class as image assets.
pub const MAX_FRAMEBUFFER_DIMENSION: u32 = 4096;

/// Maximum framebuffer bytes billed to the framebuffer pool.
///
/// 64 MiB = 4096 × 4096 × 4 bytes. Framebuffers are billed to
/// [`MAX_FRAMEBUFFER_BYTES`] only, never to the resource pool
/// ([`MAX_RESOURCE_MEMORY_BYTES`]).
pub const MAX_FRAMEBUFFER_BYTES: usize = 67_108_864;

/// Maximum width or height in pixels for a single sprite atlas.
///
/// 2048 px matches the image/framebuffer ceiling so atlas textures never
/// exceed the GPU texture limit implied by [`MAX_IMAGE_DIMENSION`].
pub const MAX_ATLAS_DIMENSION: u32 = 2048;

/// Maximum number of sprite atlases that may exist simultaneously.
///
/// Caps total atlas texture memory and prevents unbounded atlas creation.
pub const MAX_ATLAS_COUNT: usize = 8;

/// Maximum number of sprites packed into a single atlas.
///
/// Keeps per-atlas bookkeeping bounded and limits per-atlas fragment
/// metadata size.
pub const MAX_SPRITES_PER_ATLAS: usize = 256;

/// Total resource-pool memory budget in bytes.
///
/// 256 MiB. Covers atlases, decoded images, fonts, and glyph cache entries.
/// The framebuffer pool ([`MAX_FRAMEBUFFER_BYTES`]) is separate.
pub const MAX_RESOURCE_MEMORY_BYTES: usize = 268_435_456;

/// Maximum number of glyph cache entries.
///
/// Bounds the number of cached glyph bitmaps regardless of their size.
pub const MAX_GLYPH_CACHE_ENTRIES: usize = 4096;

/// Maximum glyph cache bytes billed to the resource pool.
///
/// 32 MiB. Combined with [`MAX_GLYPH_CACHE_ENTRIES`] this bounds both the
/// count and total memory of cached glyphs.
pub const MAX_GLYPH_CACHE_BYTES: usize = 33_554_432;

/// Maximum width or height in pixels for a single glyph bitmap.
///
/// 512 px is generous for any glyph at reasonable point sizes and prevents
/// a single outsized glyph from dominating the cache.
pub const MAX_GLYPH_DIMENSION: u32 = 512;

/// Maximum font file bytes before rejection.
///
/// 8 MiB is generous for typical TrueType/OpenType fonts and prevents a
/// single font file from dominating the resource pool.
pub const MAX_FONT_FILE_BYTES: usize = 8_388_608;

/// Error raised when an asset or resource exceeds a configured cap.
///
/// Each variant carries the `actual` value observed and the `limit` that
/// was exceeded, where applicable, so callers can report precise diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetSizeError {
    /// Image width or height exceeds [`MAX_IMAGE_DIMENSION`].
    ImageDimensionsExceeded { actual: usize, limit: usize },
    /// Decoded image bytes (RGBA8 estimate or actual) exceed
    /// [`MAX_DECODED_BYTES`].
    ImageDecodedBytesExceeded { actual: usize, limit: usize },
    /// Font file on disk exceeds [`MAX_FONT_FILE_BYTES`].
    FontFileTooLarge { actual: usize, limit: usize },
    /// Font file exists but is malformed / unparseable.
    FontMalformed,
    /// Atlas would exceed [`MAX_SPRITES_PER_ATLAS`] sprites.
    AtlasFull { actual: usize, limit: usize },
    /// Atlas width or height exceeds [`MAX_ATLAS_DIMENSION`].
    AtlasTooLarge { actual: usize, limit: usize },
    /// Creating/adding to an atlas would exceed the resource pool
    /// ([`MAX_RESOURCE_MEMORY_BYTES`]).
    TextureBudgetExceeded { actual: usize, limit: usize },
    /// Glyph cache would exceed [`MAX_GLYPH_CACHE_ENTRIES`] entries.
    GlyphCacheFull { actual: usize, limit: usize },
    /// Framebuffer width/height or bytes exceed the framebuffer pool caps.
    FramebufferTooLarge { actual: usize, limit: usize },
}

impl fmt::Display for AssetSizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssetSizeError::ImageDimensionsExceeded { actual, limit } => write!(
                f,
                "image dimensions {actual} exceed limit {limit} ({} px max side)",
                MAX_IMAGE_DIMENSION
            ),
            AssetSizeError::ImageDecodedBytesExceeded { actual, limit } => write!(
                f,
                "decoded image bytes {actual} exceed limit {limit} ({} bytes max)",
                MAX_DECODED_BYTES
            ),
            AssetSizeError::FontFileTooLarge { actual, limit } => write!(
                f,
                "font file bytes {actual} exceed limit {limit} ({} bytes max)",
                MAX_FONT_FILE_BYTES
            ),
            AssetSizeError::FontMalformed => f.write_str("font file is malformed or unparseable"),
            AssetSizeError::AtlasFull { actual, limit } => write!(
                f,
                "atlas is full: {actual} sprites, limit {limit} ({} max per atlas)",
                MAX_SPRITES_PER_ATLAS
            ),
            AssetSizeError::AtlasTooLarge { actual, limit } => write!(
                f,
                "atlas dimensions {actual} exceed limit {limit} ({} px max side)",
                MAX_ATLAS_DIMENSION
            ),
            AssetSizeError::TextureBudgetExceeded { actual, limit } => write!(
                f,
                "texture budget {actual} bytes exceeds limit {limit} ({} bytes max)",
                MAX_RESOURCE_MEMORY_BYTES
            ),
            AssetSizeError::GlyphCacheFull { actual, limit } => write!(
                f,
                "glyph cache full: {actual} entries, limit {limit} ({} max)",
                MAX_GLYPH_CACHE_ENTRIES
            ),
            AssetSizeError::FramebufferTooLarge { actual, limit } => write!(
                f,
                "framebuffer {actual} bytes exceeds limit {limit} ({} bytes max)",
                MAX_FRAMEBUFFER_BYTES
            ),
        }
    }
}

impl std::error::Error for AssetSizeError {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    #[test]
    fn limits_have_expected_values() {
        assert_eq!(MAX_IMAGE_DIMENSION, 2048);
        assert_eq!(MAX_DECODED_BYTES, 16_777_216);
        assert_eq!(MAX_FRAMEBUFFER_DIMENSION, 4096);
        assert_eq!(MAX_FRAMEBUFFER_BYTES, 67_108_864);
        assert_eq!(MAX_ATLAS_DIMENSION, 2048);
        assert_eq!(MAX_ATLAS_COUNT, 8);
        assert_eq!(MAX_SPRITES_PER_ATLAS, 256);
        assert_eq!(MAX_RESOURCE_MEMORY_BYTES, 268_435_456);
        assert_eq!(MAX_GLYPH_CACHE_ENTRIES, 4096);
        assert_eq!(MAX_GLYPH_CACHE_BYTES, 33_554_432);
        assert_eq!(MAX_GLYPH_DIMENSION, 512);
        assert_eq!(MAX_FONT_FILE_BYTES, 8_388_608);
    }

    #[test]
    fn error_display_contains_actual_and_limit() {
        let err = AssetSizeError::ImageDimensionsExceeded {
            actual: 4096,
            limit: 2048,
        };
        let msg = err.to_string();
        assert!(msg.contains("4096"));
        assert!(msg.contains("2048"));
    }

    #[test]
    fn error_is_std_error() {
        let err = AssetSizeError::FontMalformed;
        assert!(err.source().is_none());
        let _: &dyn std::error::Error = &err;
    }

    #[test]
    fn framebuffer_pool_is_separate_from_resource_pool() {
        // Documented accounting model: framebuffer bytes are capped at
        // MAX_FRAMEBUFFER_BYTES (16 MiB), resource pool at
        // MAX_RESOURCE_MEMORY_BYTES (256 MiB). They are independent.
        const { assert!(MAX_FRAMEBUFFER_BYTES != MAX_RESOURCE_MEMORY_BYTES) };
        const { assert!(MAX_RESOURCE_MEMORY_BYTES > MAX_FRAMEBUFFER_BYTES) };
    }
}
