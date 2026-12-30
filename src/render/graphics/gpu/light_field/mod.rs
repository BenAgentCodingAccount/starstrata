// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Smooth lighting: each drawn layer's per-tile light as a small texture,
//! blended per pixel in the shader so light fades across a room instead of
//! stepping at tile edges, and never blends across a wall.
//!
//! The light itself is the simulation's (`LightMap`, through
//! [`drawn_level`]): only how it is drawn changes, so a pixel is never
//! lighter or darker than the tiles around it are in the game.
//!
//! All drawn layers share one texture, the [`LightAtlas`]: each layer has a
//! [`LightRegion`], its tiles one texel each, ringed by one texel copied
//! from its edge so a blend at the map's edge reads the edge tile. A texel
//! holds the tile's brightness in RGB (the same multiplier the per-tile
//! renderer uses, in its light's colour, [`RenderSnapshot::light_hue`])
//! and, in alpha, whether the tile blocks light (its top bit, 128) and how
//! hard its light flickers (the low seven bits, [`flicker`]).
//!
//! [`LightAtlas::sample`] is the shader's blend done on the CPU, for tests
//! and anything drawn as one quad; `quad.wgsl` must match it.

pub mod flicker;
#[cfg(test)]
mod tests;

use crate::render::lighting::{brightness, drawn_level};
use crate::render::snapshot::RenderSnapshot;

/// The light texel's alpha bit for a tile that blocks light; the bits
/// below it are how hard its light flickers.
pub const BLOCKS: u8 = 128;

/// The air texel of still, comfortable air at normal pressure.
pub const STILL_AIR: [u8; 4] = [128, 128, 0, 128];

/// Tile `idx`'s air texel: its flow and heat, biased to 128, and how thin
/// it is.
fn air_texel(layer: &RenderSnapshot, idx: usize) -> [u8; 4] {
    // The air is under the roof, out of sight.
    if layer.roof_at(idx) {
        return STILL_AIR;
    }
    let [fx, fy] = layer.atmos.flow.get(idx).copied().unwrap_or([0, 0]);
    let thin = layer.atmos.thin.get(idx).copied().unwrap_or(0);
    let heat = layer.atmos.heat.get(idx).copied().unwrap_or(0);
    let bias = |v: i8| (i16::from(v) + 128) as u8;
    [bias(fx), bias(fy), thin, bias(heat)]
}

/// The largest the atlas grows on a side: the smallest texture size every
/// adapter supports. A layer that does not fit is drawn per tile.
pub const MAX_SIDE: u32 = 2048;

/// Where one layer's field is in the atlas: the texel of its tile (0, 0),
/// and its size in tiles. The ring of edge copies lies just outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightRegion {
    /// Texel column of tile x = 0.
    pub x: u16,
    /// Texel row of tile y = 0.
    pub y: u16,
    /// Width in tiles.
    pub w: u16,
    /// Height in tiles.
    pub h: u16,
}

/// Every drawn layer's light, one texel per tile (see the module docs).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LightAtlas {
    /// Width in texels.
    pub width: u32,
    /// Height in texels.
    pub height: u32,
    /// Row-major texels: RGB brightness, A 255 where the tile blocks light.
    pub texels: Vec<[u8; 4]>,
    /// The air at each texel, laid out as `texels`: R and G its flow
    /// (`x`, `y`, 128 for still), B how thin it is, A how hot (above 128)
    /// or cold (below) ([`crate::render::snapshot::AtmosView`]).
    pub air: Vec<[u8; 4]>,
    /// Whether air moves anywhere (its wisps animate).
    pub air_moving: bool,
    /// Whether any light flickers (see [`flicker`]).
    pub flickering: bool,
}

impl LightAtlas {
    /// Draw the air as still and at normal pressure everywhere, and no
    /// light flickering (effects off).
    pub fn still_air(&mut self) {
        self.air.fill(STILL_AIR);
        self.air_moving = false;
        if self.flickering {
            for t in &mut self.texels {
                t[3] &= BLOCKS;
            }
            self.flickering = false;
        }
    }

    /// Whether texel `t` blocks light.
    pub fn blocks(t: [u8; 4]) -> bool {
        t[3] & BLOCKS != 0
    }

    /// The fields of `layers`, packed in rows, and each layer's region
    /// (`None` for a layer with no tiles or one that does not fit).
    /// `blocks(layer, idx)` says whether a tile blocks light.
    pub fn build(
        layers: &[&RenderSnapshot],
        blocks: impl Fn(&RenderSnapshot, usize) -> bool,
    ) -> (LightAtlas, Vec<Option<LightRegion>>) {
        let places = pack(layers.iter().map(|l| (l.width, l.height)));
        let width = places
            .iter()
            .flatten()
            .map(|p| p.0 + p.2)
            .max()
            .unwrap_or(1);
        let height = places
            .iter()
            .flatten()
            .map(|p| p.1 + p.3)
            .max()
            .unwrap_or(1);
        let mut atlas = LightAtlas {
            width,
            height,
            texels: vec![[0; 4]; (width * height) as usize],
            air: vec![STILL_AIR; (width * height) as usize],
            air_moving: false,
            flickering: false,
        };
        let regions = layers
            .iter()
            .zip(&places)
            .map(|(layer, place)| {
                let (x, y, _, _) = (*place)?;
                let flicker = flicker::flicker(layer);
                atlas.flickering |= flicker.iter().any(|&f| f > 0);
                let region = LightRegion {
                    x: (x + 1) as u16,
                    y: (y + 1) as u16,
                    w: layer.width as u16,
                    h: layer.height as u16,
                };
                atlas.fill(region, layer, &flicker, &blocks);
                // Moving air drifts and hot air shimmers; frost is still.
                atlas.air_moving |=
                    !layer.atmos.flow.is_empty() || layer.atmos.heat.iter().any(|&h| h > 0);
                Some(region)
            })
            .collect();
        (atlas, regions)
    }

    /// Write one layer's tiles, and the ring of edge copies around them.
    fn fill(
        &mut self,
        r: LightRegion,
        layer: &RenderSnapshot,
        flicker: &[u8],
        blocks: &impl Fn(&RenderSnapshot, usize) -> bool,
    ) {
        let (w, h) = (i32::from(r.w), i32::from(r.h));
        for ty in -1..=h {
            for tx in -1..=w {
                let idx = (ty.clamp(0, h - 1) * w + tx.clamp(0, w - 1)) as usize;
                let m = u16::from(brightness(drawn_level(layer, idx)));
                let hue = match layer.light_hue.get(idx) {
                    Some(hue) if layer.lighting_enabled => *hue,
                    _ => [255; 3],
                };
                let [red, green, blue] = hue.map(|c| (m * u16::from(c) / 255) as u8);
                let shakes = flicker.get(idx).copied().unwrap_or(0);
                let a = if blocks(layer, idx) { BLOCKS } else { 0 } | shakes;
                let at = self.index(r, tx, ty);
                self.texels[at] = [red, green, blue, a];
                self.air[at] = air_texel(layer, idx);
            }
        }
    }

    /// The texel index of tile `(tx, ty)` of region `r` (-1 and the size
    /// itself reach the ring).
    fn index(&self, r: LightRegion, tx: i32, ty: i32) -> usize {
        let x = (i32::from(r.x) + tx) as u32;
        let y = (i32::from(r.y) + ty) as u32;
        (y * self.width + x) as usize
    }

    /// The light multiplier (0 to 1 per channel) at point `(gx, gy)` of the
    /// layer in region `r`, in its tile coordinates: the four tiles whose
    /// centres surround the point, blended by distance, keeping only those
    /// on the same side of a wall as the tile the point is on (see
    /// [`blend_weights`]). `quad.wgsl`'s `smooth_light` is the same.
    pub fn sample(&self, r: LightRegion, gx: f32, gy: f32) -> [f32; 3] {
        let (w, h) = (i32::from(r.w), i32::from(r.h));
        let own = (
            (gx.floor() as i32).clamp(0, w - 1),
            (gy.floor() as i32).clamp(0, h - 1),
        );
        let (sx, sy) = (gx - 0.5, gy - 0.5);
        let i0 = (sx.floor() as i32, sy.floor() as i32);
        let f = (sx - sx.floor(), sy - sy.floor());
        let tap = |dx: i32, dy: i32| {
            let t = ((i0.0 + dx).clamp(-1, w), (i0.1 + dy).clamp(-1, h));
            self.texels[self.index(r, t.0, t.1)]
        };
        let taps = [tap(0, 0), tap(1, 0), tap(0, 1), tap(1, 1)];
        let own_tap = ((own.0 - i0.0).clamp(0, 1) + 2 * (own.1 - i0.1).clamp(0, 1)) as usize;
        let weights = blend_weights(f, taps.map(Self::blocks), own_tap);
        let mut out = [0.0; 3];
        for (t, wgt) in taps.iter().zip(weights) {
            for c in 0..3 {
                out[c] += wgt * f32::from(t[c]) / 255.0;
            }
        }
        out
    }
}

/// The blend weights of the four taps around a point (in order: (0, 0),
/// (1, 0), (0, 1), (1, 1)), summing to 1. `f` is the point's place between
/// the tap centres, `blocking` whether each tap's tile blocks light, and
/// `own` the tap of the tile the point is on.
///
/// A tap counts only when it blocks light exactly as the point's own tile
/// does: a floor pixel never takes light from a wall's tile and a wall
/// pixel never from the room's, so light does not cross a wall. The tap
/// diagonal to the own one counts only when one of the two between them
/// does too, so light does not leak round a wall's corner.
pub fn blend_weights(f: (f32, f32), blocking: [bool; 4], own: usize) -> [f32; 4] {
    let base = [
        (1.0 - f.0) * (1.0 - f.1),
        f.0 * (1.0 - f.1),
        (1.0 - f.0) * f.1,
        f.0 * f.1,
    ];
    let same = blocking.map(|b| b == blocking[own]);
    // The taps beside `own` (one step in x, one in y) and across from it.
    let (side_x, side_y, diagonal) = (own ^ 1, own ^ 2, own ^ 3);
    let mut keep = same;
    keep[diagonal] &= same[side_x] || same[side_y];
    let mut weights = [0.0; 4];
    let mut total = 0.0;
    for i in 0..4 {
        if keep[i] {
            weights[i] = base[i];
            total += base[i];
        }
    }
    // The own tap always counts and weighs at least a quarter.
    weights.map(|w| w / total)
}

/// Where each `(width, height)` layer goes, padded by one texel on every
/// side: `(x, y, padded width, padded height)`, in rows left to right, or
/// `None` for an empty layer or one past [`MAX_SIDE`].
fn pack(sizes: impl Iterator<Item = (u32, u32)>) -> Vec<Option<(u32, u32, u32, u32)>> {
    let (mut x, mut y, mut row_h) = (0, 0, 0);
    sizes
        .map(|(w, h)| {
            if w == 0 || h == 0 {
                return None;
            }
            let (pw, ph) = (w + 2, h + 2);
            if pw > MAX_SIDE {
                return None;
            }
            if x + pw > MAX_SIDE {
                (x, y, row_h) = (0, y + row_h, 0);
            }
            if y + ph > MAX_SIDE {
                return None;
            }
            let place = (x, y, pw, ph);
            x += pw;
            row_h = row_h.max(ph);
            Some(place)
        })
        .collect()
}
