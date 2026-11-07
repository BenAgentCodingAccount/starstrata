// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Sprite atlas: packs sprites into texture atlases under resource caps.
//!
//! Gated behind `#[cfg(feature = "graphics")]` because it imports no graphics
//! crates directly but is part of the graphics resource pipeline.
//!
//! # Budget accounting
//!
//! Each atlas reserves `width * height * 4` (RGBA8) bytes from the global
//! resource pool ([`crate::render::graphics::limits::MAX_RESOURCE_MEMORY_BYTES`]).
//! The framebuffer pool ([`MAX_FRAMEBUFFER_BYTES`]) is separate and not used
//! by atlases.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::render::graphics::limits::*;

/// Global count of allocated atlases, used to enforce [`MAX_ATLAS_COUNT`].
static ATLAS_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Global resource-pool bytes reserved by atlases, used to enforce
/// [`MAX_RESOURCE_MEMORY_BYTES`].
static ATLAS_RESERVED_BYTES: AtomicUsize = AtomicUsize::new(0);

/// A sprite atlas with fixed dimensions.
#[derive(Debug)]
pub struct SpriteAtlas {
    width: u32,
    height: u32,
    sprite_count: usize,
    reserved_bytes: usize,
}

impl SpriteAtlas {
    /// Create a new `width` x `height` atlas.
    ///
    /// Rejects when:
    /// - either dimension exceeds [`MAX_ATLAS_DIMENSION`] ([`AtlasTooLarge`])
    /// - the atlas count would exceed [`MAX_ATLAS_COUNT`] ([`AtlasFull`])
    /// - reserving `width * height * 4` bytes would exceed the resource pool
    ///   ([`MAX_RESOURCE_MEMORY_BYTES`]) ([`TextureBudgetExceeded`])
    pub fn new(width: u32, height: u32) -> Result<Self, AssetSizeError> {
        if width > MAX_ATLAS_DIMENSION || height > MAX_ATLAS_DIMENSION {
            return Err(AssetSizeError::AtlasTooLarge {
                actual: width.max(height) as usize,
                limit: MAX_ATLAS_DIMENSION as usize,
            });
        }

        let current_count = ATLAS_COUNT.load(Ordering::SeqCst);
        if current_count >= MAX_ATLAS_COUNT {
            return Err(AssetSizeError::AtlasFull {
                actual: current_count,
                limit: MAX_ATLAS_COUNT,
            });
        }

        let reserved = (width as usize) * (height as usize) * 4;
        let current_reserved = ATLAS_RESERVED_BYTES.load(Ordering::SeqCst);
        if current_reserved.saturating_add(reserved) > MAX_RESOURCE_MEMORY_BYTES {
            return Err(AssetSizeError::TextureBudgetExceeded {
                actual: current_reserved.saturating_add(reserved),
                limit: MAX_RESOURCE_MEMORY_BYTES,
            });
        }

        ATLAS_COUNT.fetch_add(1, Ordering::SeqCst);
        ATLAS_RESERVED_BYTES.fetch_add(reserved, Ordering::SeqCst);

        Ok(SpriteAtlas {
            width,
            height,
            sprite_count: 0,
            reserved_bytes: reserved,
        })
    }

    /// Add a sprite to the atlas.
    ///
    /// Rejects when:
    /// - the atlas already holds [`MAX_SPRITES_PER_ATLAS`] sprites ([`AtlasFull`])
    /// - `sprite_width` or `sprite_height` exceeds [`MAX_ATLAS_DIMENSION`]
    ///   ([`AtlasTooLarge`])
    /// - reserving the sprite's bytes would exceed the resource pool
    ///   ([`TextureBudgetExceeded`])
    pub fn add_sprite(
        &mut self,
        sprite_width: u32,
        sprite_height: u32,
    ) -> Result<(), AssetSizeError> {
        if self.sprite_count >= MAX_SPRITES_PER_ATLAS {
            return Err(AssetSizeError::AtlasFull {
                actual: self.sprite_count,
                limit: MAX_SPRITES_PER_ATLAS,
            });
        }

        if sprite_width > MAX_ATLAS_DIMENSION || sprite_height > MAX_ATLAS_DIMENSION {
            return Err(AssetSizeError::AtlasTooLarge {
                actual: sprite_width.max(sprite_height) as usize,
                limit: MAX_ATLAS_DIMENSION as usize,
            });
        }

        let sprite_bytes = (sprite_width as usize) * (sprite_height as usize) * 4;
        let current_reserved = ATLAS_RESERVED_BYTES.load(Ordering::SeqCst);
        if current_reserved.saturating_add(sprite_bytes) > MAX_RESOURCE_MEMORY_BYTES {
            return Err(AssetSizeError::TextureBudgetExceeded {
                actual: current_reserved.saturating_add(sprite_bytes),
                limit: MAX_RESOURCE_MEMORY_BYTES,
            });
        }

        ATLAS_RESERVED_BYTES.fetch_add(sprite_bytes, Ordering::SeqCst);
        self.reserved_bytes = self.reserved_bytes.saturating_add(sprite_bytes);
        self.sprite_count += 1;
        Ok(())
    }

    /// Returns the atlas width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the atlas height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Returns the number of sprites packed into this atlas.
    pub fn sprite_count(&self) -> usize {
        self.sprite_count
    }
}

impl Drop for SpriteAtlas {
    fn drop(&mut self) {
        let _ = ATLAS_COUNT.fetch_sub(1, Ordering::SeqCst);
        let _ = ATLAS_RESERVED_BYTES.fetch_sub(self.reserved_bytes, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_rejects_oversized_dimension() {
        let err = SpriteAtlas::new(MAX_ATLAS_DIMENSION + 1, 100).unwrap_err();
        matches!(err, AssetSizeError::AtlasTooLarge { .. });
    }

    #[test]
    fn new_reserves_budget() {
        let a = SpriteAtlas::new(100, 100).unwrap();
        assert_eq!(a.reserved_bytes, 100 * 100 * 4);
        drop(a);
    }

    #[test]
    fn add_sprite_rejects_when_full() {
        let mut atlas = SpriteAtlas::new(2048, 2048).unwrap();
        for _ in 0..MAX_SPRITES_PER_ATLAS {
            atlas.add_sprite(1, 1).unwrap();
        }
        let err = atlas.add_sprite(1, 1).unwrap_err();
        matches!(err, AssetSizeError::AtlasFull { .. });
    }
}
