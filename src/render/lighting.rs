// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! CPU lighting: brightness lookup, colour darkening, and the per-sprite
//! darkened cache used to draw light without per-pixel work.
//!
//! All logic here is pure and headless-testable; the only graphics type it
//! touches is [`Sprite`], which it darkens into precomputed copies.
//!
//! Gated behind `#[cfg(feature = "graphics")]`.

use crate::render::graphics::framebuffer::Color;
use crate::render::graphics::sprite_loader::Sprite;

/// Number of light levels: `0..=15`.
pub const LIGHT_LEVELS: usize = 16;

/// Maximum light level (full brightness).
pub const MAX_LEVEL: u8 = 15;

/// Brightness multiplier (0-255) for a light level.
///
/// Level 0 is 16 (very dark but not pure black); level 15 is 255 (full
/// brightness). Linear in between.
///
/// Levels above 15 are clamped to 15.
pub fn brightness(level: u8) -> u8 {
    let level = level.min(MAX_LEVEL) as u32;
    16u8.saturating_add((level * 239u32 / 15) as u8)
}

/// Darken a colour by a light level, applying the brightness multiplier to
/// each RGB channel and leaving alpha unchanged.
pub fn darken(color: Color, level: u8) -> Color {
    let m = brightness(level) as u32;
    Color {
        r: ((color.r as u32) * m / 255) as u8,
        g: ((color.g as u32) * m / 255) as u8,
        b: ((color.b as u32) * m / 255) as u8,
        a: color.a,
    }
}

/// The effective light level used for drawing a tile.
///
/// When lighting is disabled (F6 off), every tile is drawn at level 15
/// (full brightness), so the output matches an all-level-15 frame.
pub fn effective_level(lighting_enabled: bool, level: u8) -> u8 {
    if lighting_enabled {
        level.min(MAX_LEVEL)
    } else {
        MAX_LEVEL
    }
}

/// Darken a sprite into a new sprite at a given light level, at the sprite's
/// native size. Transparent pixels stay transparent (alpha is unchanged).
pub fn darken_sprite(sprite: &Sprite, level: u8) -> Sprite {
    let m = brightness(level) as u32;
    let mut out = sprite.clone();
    let pixels = out.pixels_mut();
    for chunk in pixels.chunks_mut(4) {
        chunk[0] = ((chunk[0] as u32) * m / 255) as u8;
        chunk[1] = ((chunk[1] as u32) * m / 255) as u8;
        chunk[2] = ((chunk[2] as u32) * m / 255) as u8;
        // Alpha channel is left unchanged.
    }
    out
}

/// A cache of pre-darkened sprite copies, one per light level (0-15), per
/// sprite slot.
///
/// Build it once when sprites load (about 16x the sprite count, which is
/// small). It is not tied to zoom: the existing scaling copy samples from
/// these native-size copies.
///
/// Slots grow dynamically: call [`DarkenedCache::register`] for each slot
/// before drawing, then [`DarkenedCache::get`] to pick the copy for a level.
#[derive(Debug, Clone)]
pub struct DarkenedCache {
    /// `slots[slot][level]` = darkened copy of the sprite registered for
    /// `slot` at `level`. Level 15 is the original sprite unchanged.
    slots: Vec<[Option<Sprite>; LIGHT_LEVELS]>,
}

impl Default for DarkenedCache {
    fn default() -> Self {
        Self::new()
    }
}

impl DarkenedCache {
    /// Create an empty cache.
    pub fn new() -> Self {
        Self { slots: Vec::new() }
    }

    /// Register a base sprite for `slot` and precompute all 16 darkened
    /// levels. Calling again for the same slot replaces the entry.
    pub fn register(&mut self, slot: usize, sprite: Sprite) {
        if slot >= self.slots.len() {
            self.slots
                .resize_with(slot + 1, || std::array::from_fn(|_| None));
        }
        let entry = &mut self.slots[slot];
        entry[usize::from(MAX_LEVEL)] = Some(sprite.clone());
        for level in 0..MAX_LEVEL {
            entry[usize::from(level)] = Some(darken_sprite(&sprite, level));
        }
    }

    /// Return the darkened copy for `slot` at `level`, or `None` if no sprite
    /// has been registered for `slot`.
    pub fn get(&self, slot: usize, level: u8) -> Option<&Sprite> {
        self.slots
            .get(slot)
            .and_then(|entry| entry[usize::from(level.min(MAX_LEVEL))].as_ref())
    }

    /// Number of registered slots.
    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }
}
