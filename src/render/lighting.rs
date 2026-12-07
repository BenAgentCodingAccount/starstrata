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

use crate::render::atmos_colors::{band_color, AtmosOverlayMode, BAND_SLOTS, OVERLAY_ALPHA};
use crate::render::graphics::framebuffer::Color;
use crate::render::graphics::sprite_loader::Sprite;
use crate::render::snapshot::{RenderSnapshot, DEPTH_DIM};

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

/// The light level tile `idx` (row-major) of a snapshot layer is drawn at:
/// its [`effective_level`], [`DEPTH_DIM`] levels darker for each level the
/// layer is below the drawn one. Tiles and entities both use it.
pub fn drawn_level(snapshot: &RenderSnapshot, idx: usize) -> u8 {
    let level = effective_level(
        snapshot.lighting_enabled,
        snapshot.light.get(idx).copied().unwrap_or(MAX_LEVEL),
    );
    level.saturating_sub(snapshot.depth.saturating_mul(DEPTH_DIM))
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

/// Blend a sprite with an overlay colour at `alpha`, into a new sprite at the
/// sprite's native size. Each pixel's RGB becomes
/// [`blend_over_opaque`](crate::render::atmos_colors::blend_over_opaque) of
/// the pixel and `color`; alpha is unchanged.
pub fn tint_sprite(sprite: &Sprite, color: (u8, u8, u8), alpha: u8) -> Sprite {
    let mut out = sprite.clone();
    for chunk in out.pixels_mut().chunks_mut(4) {
        let (r, g, b) = crate::render::atmos_colors::blend_over_opaque(
            (chunk[0], chunk[1], chunk[2]),
            color,
            alpha,
        );
        chunk[0] = r;
        chunk[1] = g;
        chunk[2] = b;
    }
    out
}

/// A cache of overlay-tinted sprite copies: for each sprite slot, one copy
/// per F5 overlay mode (pressure, temperature) and band (the 16 scale bands
/// plus the vacuum band).
///
/// Copies start from the original sprite, not a darkened one: overlay tiles
/// are drawn unlit so the reading is clear in a dark room. Like
/// [`DarkenedCache`], it is built once when sprites load, at native size.
#[derive(Debug, Clone, Default)]
pub struct TintedCache {
    /// `slots[slot][mode * BAND_SLOTS + band]`; `mode` 0 is pressure, 1 is
    /// temperature.
    slots: Vec<Option<Vec<Sprite>>>,
}

impl TintedCache {
    /// Create an empty cache.
    pub fn new() -> Self {
        Self::default()
    }

    fn mode_index(mode: AtmosOverlayMode) -> Option<usize> {
        match mode {
            AtmosOverlayMode::Off => None,
            AtmosOverlayMode::Pressure => Some(0),
            AtmosOverlayMode::Temperature => Some(1),
        }
    }

    /// Register a base sprite for `slot` and precompute its tinted copies for
    /// both overlay modes and every band. Calling again replaces the entry.
    pub fn register(&mut self, slot: usize, sprite: &Sprite) {
        if slot >= self.slots.len() {
            self.slots.resize_with(slot + 1, || None);
        }
        let mut copies = Vec::with_capacity(2 * BAND_SLOTS);
        for mode in [AtmosOverlayMode::Pressure, AtmosOverlayMode::Temperature] {
            for band in 0..BAND_SLOTS as u8 {
                copies.push(tint_sprite(sprite, band_color(mode, band), OVERLAY_ALPHA));
            }
        }
        self.slots[slot] = Some(copies);
    }

    /// The tinted copy for `slot` in `mode` at `band`, or `None` when the
    /// slot has no sprite, the mode is Off, or the band is out of range.
    pub fn get(&self, slot: usize, mode: AtmosOverlayMode, band: u8) -> Option<&Sprite> {
        let mode = Self::mode_index(mode)?;
        if usize::from(band) >= BAND_SLOTS {
            return None;
        }
        self.slots
            .get(slot)?
            .as_ref()?
            .get(mode * BAND_SLOTS + usize::from(band))
    }

    /// Number of slots (registered or not).
    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn red_sprite() -> Sprite {
        Sprite::new_test(16, 16, 255, 0, 0, 255)
    }

    fn pixel(sprite: &Sprite, col: u32, row: u32) -> [u8; 4] {
        let bytes = sprite.as_bytes();
        let base = ((row as usize) * (sprite.width() as usize) + (col as usize)) * 4;
        [
            bytes[base],
            bytes[base + 1],
            bytes[base + 2],
            bytes[base + 3],
        ]
    }

    #[test]
    fn brightness_endpoints_and_monotonic() {
        assert_eq!(brightness(0), 16);
        assert_eq!(brightness(15), 255);
        let mut prev = brightness(0);
        for level in 1..=15 {
            let cur = brightness(level);
            assert!(cur >= prev, "brightness must be monotonic: level {level}");
            prev = cur;
        }
    }

    #[test]
    fn darken_leaves_alpha_unchanged() {
        let color = Color {
            r: 200,
            g: 100,
            b: 50,
            a: 128,
        };
        let darkened = darken(color, 7);
        assert_eq!(darkened.a, 128, "alpha must be unchanged");
        // Level 7 multiplier is 16 + 7*239/15 = 16 + 111 = 127.
        assert_eq!(darkened.r, (200u32 * 127 / 255) as u8);
        assert_eq!(darkened.g, (100u32 * 127 / 255) as u8);
        assert_eq!(darkened.b, (50u32 * 127 / 255) as u8);
    }

    #[test]
    fn darken_full_brightness_is_unchanged() {
        let color = Color {
            r: 200,
            g: 100,
            b: 50,
            a: 255,
        };
        assert_eq!(darken(color, 15), color);
    }

    #[test]
    fn darkened_cache_level_15_is_original() {
        let mut cache = DarkenedCache::new();
        let sprite = red_sprite();
        cache.register(0, sprite.clone());
        let level15 = cache.get(0, 15).expect("level 15 copy");
        assert_eq!(
            level15.as_bytes(),
            sprite.as_bytes(),
            "level 15 is byte-identical"
        );
    }

    #[test]
    fn darkened_cache_level_7_matches_darken() {
        let mut cache = DarkenedCache::new();
        let sprite = red_sprite();
        cache.register(0, sprite.clone());
        let level7 = cache.get(0, 7).expect("level 7 copy");
        for row in 0..sprite.height() {
            for col in 0..sprite.width() {
                let p = pixel(&sprite, col, row);
                let expected = darken(
                    Color {
                        r: p[0],
                        g: p[1],
                        b: p[2],
                        a: p[3],
                    },
                    7,
                );
                let actual = pixel(level7, col, row);
                assert_eq!(
                    actual,
                    [expected.r, expected.g, expected.b, expected.a],
                    "pixel at ({col}, {row})"
                );
            }
        }
    }

    #[test]
    fn darkened_cache_builds_for_all_levels() {
        let mut cache = DarkenedCache::new();
        cache.register(3, red_sprite());
        for level in 0..=15 {
            assert!(
                cache.get(3, level).is_some(),
                "level {level} copy must exist"
            );
        }
        assert_eq!(
            cache.get(3, 15).unwrap().as_bytes(),
            red_sprite().as_bytes()
        );
    }

    #[test]
    fn effective_level_off_is_full_brightness() {
        assert_eq!(effective_level(false, 0), 15);
        assert_eq!(effective_level(false, 7), 15);
        assert_eq!(effective_level(false, 15), 15);
    }

    #[test]
    fn effective_level_on_keeps_level() {
        assert_eq!(effective_level(true, 0), 0);
        assert_eq!(effective_level(true, 7), 7);
        assert_eq!(effective_level(true, 15), 15);
    }

    #[test]
    fn effective_level_clamps_above_max() {
        assert_eq!(effective_level(true, 200), 15);
    }

    #[test]
    fn tint_sprite_blends_every_pixel_keeps_alpha() {
        let sprite = Sprite::new_test(16, 16, 200, 100, 50, 128);
        let tinted = tint_sprite(&sprite, (0, 0, 255), OVERLAY_ALPHA);
        let expected = crate::render::atmos_colors::blend_over_opaque(
            (200, 100, 50),
            (0, 0, 255),
            OVERLAY_ALPHA,
        );
        for (col, row) in [(0, 0), (8, 8), (15, 15)] {
            let p = pixel(&tinted, col, row);
            assert_eq!((p[0], p[1], p[2]), expected);
            assert_eq!(p[3], 128, "alpha unchanged");
        }
    }

    #[test]
    fn tinted_cache_holds_every_mode_and_band() {
        let mut cache = TintedCache::new();
        cache.register(2, &red_sprite());
        assert_eq!(cache.slot_count(), 3);
        assert!(
            cache.get(0, AtmosOverlayMode::Pressure, 0).is_none(),
            "unregistered slot"
        );
        assert!(
            cache.get(2, AtmosOverlayMode::Off, 0).is_none(),
            "Off has no copies"
        );
        assert!(cache
            .get(2, AtmosOverlayMode::Pressure, BAND_SLOTS as u8)
            .is_none());
        for mode in [AtmosOverlayMode::Pressure, AtmosOverlayMode::Temperature] {
            for band in 0..BAND_SLOTS as u8 {
                let copy = cache.get(2, mode, band).expect("tinted copy");
                let expected = crate::render::atmos_colors::blend_over_opaque(
                    (255, 0, 0),
                    band_color(mode, band),
                    OVERLAY_ALPHA,
                );
                let p = pixel(copy, 3, 3);
                assert_eq!((p[0], p[1], p[2]), expected, "{mode:?} band {band}");
            }
        }
    }
}
