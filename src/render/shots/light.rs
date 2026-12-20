//! Light from muzzle flashes and bolts: real light, spread over a drawn
//! layer's tiles as the simulation spreads a lamp's (one level less each
//! tile, stopped by what blocks light). Drawing only: the simulation's own
//! light never changes.

use std::collections::HashSet;

use super::look::Shine;
use crate::game::lighting::kind_blocks_light;
use crate::game::Defs;
use crate::render::snapshot::RenderSnapshot;

/// Light `layer` from tile `(x, y)`; nothing when that is off the layer.
pub fn light_up(layer: &mut RenderSnapshot, defs: &Defs, from: (i64, i64), shine: Shine) {
    let (w, h) = (i64::from(layer.width), i64::from(layer.height));
    let tiles = layer.light.len().min(layer.tiles.len());
    let index = |(x, y): (i64, i64)| {
        let inside = (0..w).contains(&x) && (0..h).contains(&y);
        let i = inside.then_some((y * w + x) as usize)?;
        (i < tiles).then_some(i)
    };
    if index(from).is_none() {
        return;
    }
    let (brightest, hue) = shine;
    if layer.light_hue.len() != layer.light.len() {
        // Empty means white everywhere.
        layer.light_hue = vec![[255; 3]; layer.light.len()];
    }
    let mut edge = vec![from];
    let mut seen = HashSet::from([from]);
    for level in (1..=brightest).rev() {
        let mut next = Vec::new();
        for (x, y) in edge {
            let Some(i) = index((x, y)) else { continue };
            if level > layer.light[i] {
                layer.light[i] = level;
                layer.light_hue[i] = hue;
            }
            let state = layer.tile_states.get(i).copied().flatten();
            if kind_blocks_light(defs.tile(layer.tiles[i]).blocks_light, state) {
                continue;
            }
            for to in [(x, y - 1), (x + 1, y), (x, y + 1), (x - 1, y)] {
                if seen.insert(to) {
                    next.push(to);
                }
            }
        }
        edge = next;
    }
}
