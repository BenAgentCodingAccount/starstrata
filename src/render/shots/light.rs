//! Light from muzzle flashes, bolts and fires: real light, spread over a drawn
//! layer's tiles as the simulation spreads a lamp's (one level less each
//! tile, stopped by what blocks light). Drawing only: the simulation's own
//! light never changes.

use std::collections::HashSet;

use super::look::Shine;
use crate::game::lighting::kind_blocks_light;
use crate::game::world::{BESIDE, PARTS};
use crate::game::Defs;
use crate::render::snapshot::RenderSnapshot;

/// Light `layer` from tile `(x, y)`; nothing when that is off the layer.
pub fn light_up(layer: &mut RenderSnapshot, defs: &Defs, from: (i64, i64), shine: Shine) {
    let (brightest, hue) = shine;
    spread(layer, defs, from, brightest, |level, light, now| {
        if level > *light {
            *light = level;
            *now = hue;
        }
    });
}

/// [`light_up`] for a light that also colours what other lights reach:
/// each tile takes as much of its colour as it gives of the tile's light.
pub fn tint_up(layer: &mut RenderSnapshot, defs: &Defs, from: (i64, i64), shine: Shine) {
    let (brightest, hue) = shine;
    spread(layer, defs, from, brightest, |level, light, now| {
        let (new, old) = (u16::from(level), u16::from(*light));
        for (c, to) in now.iter_mut().zip(hue) {
            let mixed = (u16::from(*c) * old + u16::from(to) * new) / (old + new);
            *c = mixed as u8;
        }
        *light = level.max(*light);
    });
}

/// Call `reach` with the level that light of `brightest` from tile `from`
/// has on each tile it reaches, and that tile's own level and colour.
fn spread(
    layer: &mut RenderSnapshot,
    defs: &Defs,
    from: (i64, i64),
    brightest: u8,
    reach: impl Fn(u8, &mut u8, &mut [u8; 3]),
) {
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
    if layer.light_hue.len() != layer.light.len() {
        // Empty means white everywhere.
        layer.light_hue = vec![[255; 3]; layer.light.len()].into();
    }
    let mut edge = vec![from];
    let mut seen = HashSet::from([from]);
    for level in (1..=brightest).rev() {
        let mut next = Vec::new();
        for (x, y) in edge {
            let Some(i) = index((x, y)) else { continue };
            reach(level, &mut layer.light[i], &mut layer.light_hue[i]);
            let state = layer.tile_states.get(i).copied().flatten();
            let blocks =
                |i: usize, state| kind_blocks_light(defs.tile(layer.tiles[i]).blocks_light, state);
            let shape = layer.shapes.get(i).copied().flatten();
            if blocks(i, state) && shape.is_none() {
                continue;
            }
            for (side, (dx, dy)) in BESIDE.into_iter().enumerate() {
                // Round what is solid of a tile that a wall fills only part of.
                let solid = shape.filter(|_| blocks(i, state));
                if solid.is_some_and(|s| s.side(side) == (0, PARTS)) {
                    continue;
                }
                let to = (x + i64::from(dx), y + i64::from(dy));
                if seen.insert(to) {
                    next.push(to);
                }
            }
        }
        edge = next;
    }
}
