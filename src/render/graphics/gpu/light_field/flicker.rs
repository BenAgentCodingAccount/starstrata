// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Which tiles' light flickers: those lit by a light whose power network
//! is strained, drawing [`STRAIN_FROM_PERMILLE`] or more of its supply.
//! Drawing only: the simulation's light does not change.
//!
//! A tile flickers with the light it takes its light from. Light drops by
//! one level a tile and a tile keeps its brightest source (`LightMap`), so a
//! strained light `L` lights tile `t` when `t`'s level is `L`'s level less
//! their distance. A wall in between makes the real path longer than that
//! distance, so a tile behind a wall is not caught unless another light
//! gives it exactly that level.

use crate::render::snapshot::RenderSnapshot;

/// The network load, in thousandths of its supply, at which lights start
/// to flicker; at full load (or overloaded) they flicker hardest.
pub const STRAIN_FROM_PERMILLE: u16 = 850;

/// The most a tile flickers, as stored in its light texel (7 bits).
pub const FULL_FLICKER: u8 = 127;

/// How hard a light on a network drawing `load_permille` flickers, 0 to
/// [`FULL_FLICKER`].
pub fn strain(load_permille: u16) -> u8 {
    if load_permille < STRAIN_FROM_PERMILLE {
        return 0;
    }
    let past = u32::from(load_permille.min(1000) - STRAIN_FROM_PERMILLE);
    let span = u32::from(1000 - STRAIN_FROM_PERMILLE);
    // At least a little, once strained.
    (past * u32::from(FULL_FLICKER) / span).max(1) as u8
}

/// How hard each tile of `layer` flickers (row-major), or an empty list
/// when nothing on it does.
pub fn flicker(layer: &RenderSnapshot) -> Vec<u8> {
    let (w, h) = (layer.width as i32, layer.height as i32);
    let mut out = Vec::new();
    for l in &layer.power.light_loads {
        let s = strain(l.load_permille);
        if s == 0 {
            continue;
        }
        if out.is_empty() {
            out = vec![0; (w * h) as usize];
        }
        let reach = i32::from(l.level);
        let (lx, ly) = (i32::from(l.x), i32::from(l.y));
        for y in (ly - reach).max(0)..=(ly + reach).min(h - 1) {
            for x in (lx - reach).max(0)..=(lx + reach).min(w - 1) {
                let dist = (x - lx).abs() + (y - ly).abs();
                let idx = (y * w + x) as usize;
                let here = layer.light.get(idx).map_or(0, |&v| i32::from(v));
                if dist < reach && here > 0 && here == reach - dist {
                    out[idx] = out[idx].max(s);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::view::LightLoad;

    fn layer(w: u32, h: u32, light: Vec<u8>, loads: Vec<LightLoad>) -> RenderSnapshot {
        let mut s =
            crate::render::snapshot::build_snapshot(&crate::game::GameEngine::new_demo_scene());
        (s.width, s.height, s.light) = (w, h, light.into());
        s.power.light_loads = loads;
        s
    }

    fn lamp(x: u16, y: u16, load_permille: u16) -> LightLoad {
        LightLoad {
            x,
            y,
            level: 3,
            load_permille,
        }
    }

    #[test]
    fn strain_starts_past_the_threshold_and_peaks_at_full_load() {
        assert_eq!(strain(0), 0);
        assert_eq!(strain(STRAIN_FROM_PERMILLE - 1), 0);
        assert!(strain(STRAIN_FROM_PERMILLE) >= 1);
        assert_eq!(strain(1000), FULL_FLICKER);
        assert_eq!(strain(5000), FULL_FLICKER);
    }

    #[test]
    fn a_strained_lamp_flickers_the_tiles_it_lights() {
        // A row of 6: a level-3 lamp at x 0 lights 3, 2, 1; another, steady,
        // at x 5 lights 1, 2, 3 from the other end.
        let light = vec![3, 2, 1, 1, 2, 3];
        let s = layer(6, 1, light.clone(), vec![lamp(0, 0, 1000), lamp(5, 0, 100)]);
        let f = flicker(&s);
        assert_eq!(&f[..3], &[FULL_FLICKER; 3]);
        assert_eq!(&f[4..], &[0, 0], "the steady lamp's side is steady");
        // Tile 3 gets level 1 from both: it flickers with the strained one.
        assert_eq!(f[3], 0, "past the strained lamp's reach");
        // Nothing strained, nothing flickers.
        assert!(flicker(&layer(6, 1, light, vec![lamp(0, 0, 849)])).is_empty());
    }

    #[test]
    fn a_tile_lit_brighter_by_another_light_is_steady() {
        // The strained lamp at x 0 would give tile 1 level 2, but a steady
        // one beside it gives 3.
        let s = layer(3, 1, vec![3, 3, 3], vec![lamp(0, 0, 1000), lamp(1, 0, 0)]);
        assert_eq!(flicker(&s), vec![FULL_FLICKER, 0, 0]);
    }
}
