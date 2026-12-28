//! The colour of each tile's light, for viewports to draw it in: worked
//! out from the light levels spread and the sources they spread from. No
//! rule of the game reads it (AGENTS.md Rule #1: it is a property of the
//! light, like its level, not a way of drawing it).
//!
//! Light drops by one level a tile, so a lit tile at level `L` that is not
//! a source got its light from an open neighbour at `L + 1`. Taking tiles
//! from the brightest down, each takes the average hue of its open
//! neighbours one level brighter (a source tile takes its sources' hue), so
//! a hue follows exactly the paths its light took: round walls, through
//! doors, and blended where equal lights meet. A lit tile with no such
//! neighbour on its level (lit through a hole from another level) is white.

use super::{Light, LightSource};
use crate::game::defs::LightColor;

/// What [`hues`] writes in, kept so that the next time needs no new memory.
#[derive(Debug, Default)]
pub(super) struct Scratch {
    /// Each tile's sources: their summed hue and count. All zero between uses.
    seed: Vec<([u32; 3], u32)>,
    /// The tiles lit at each level.
    buckets: Vec<Vec<usize>>,
}

/// The hue of each tile, row-major, for a `width`-wide level with light
/// `levels` (row-major), where `blocks(idx)` says whether a tile blocks
/// light. Empty when every source is white: then every tile is.
pub(super) fn hues(
    width: usize,
    levels: &[u8],
    blocks: impl Fn(usize) -> bool,
    sources: &[LightSource],
    scratch: &mut Scratch,
) -> Vec<[u8; 3]> {
    if sources.iter().all(|s| s.color == LightColor::WHITE) || width == 0 {
        return Vec::new();
    }
    let n = levels.len();
    let height = n / width;
    let Scratch { seed, buckets } = scratch;
    sow(seed, width, levels, sources);
    buckets.resize_with(usize::from(Light::MAX_LIGHT) + 1, Vec::new);
    buckets.iter_mut().for_each(Vec::clear);
    for (idx, &lvl) in levels.iter().enumerate() {
        if lvl > 0 {
            buckets[usize::from(lvl.min(Light::MAX_LIGHT))].push(idx);
        }
    }
    let mut hue = vec![[255u8; 3]; n];
    for lvl in (1..=Light::MAX_LIGHT).rev() {
        for &idx in &buckets[usize::from(lvl)] {
            hue[idx] = hue_of(idx, (width, height), levels, &blocks, seed, &hue);
        }
    }
    clear(seed, width, sources);
    hue
}

/// Put `hue` right, as [`hues`] would give it, after the light of the tiles
/// `changed` got brighter or sources were added on them. `sources` are all
/// there are now. From the brightest down, each tile whose hue comes out
/// otherwise has those it lights looked at too.
pub(super) fn again(
    width: usize,
    levels: &[u8],
    blocks: impl Fn(usize) -> bool,
    sources: &[LightSource],
    changed: &[usize],
    hue: &mut [[u8; 3]],
    scratch: &mut Scratch,
) {
    let height = levels.len() / width;
    let Scratch { seed, buckets } = scratch;
    sow(seed, width, levels, sources);
    buckets.resize_with(usize::from(Light::MAX_LIGHT) + 1, Vec::new);
    buckets.iter_mut().for_each(Vec::clear);
    // A brighter tile gives its hue to others than before.
    let changed = changed.iter().filter(|&&idx| idx < levels.len());
    for idx in changed.flat_map(|&idx| sides(idx, width, height).chain([idx])) {
        if levels[idx] > 0 {
            buckets[usize::from(levels[idx].min(Light::MAX_LIGHT))].push(idx);
        }
    }
    for lvl in (1..=Light::MAX_LIGHT).rev() {
        // What is found on the way is dimmer.
        for idx in std::mem::take(&mut buckets[usize::from(lvl)]) {
            let now = hue_of(idx, (width, height), levels, &blocks, seed, hue);
            if std::mem::replace(&mut hue[idx], now) != now {
                let lit = sides(idx, width, height).filter(|&nb| levels[nb] + 1 == lvl);
                buckets[usize::from(lvl) - 1].extend(lit);
            }
        }
    }
    clear(seed, width, sources);
}

/// The sources that still shine at full strength on their tile, put in
/// `seed`.
fn sow(seed: &mut Vec<([u32; 3], u32)>, width: usize, levels: &[u8], sources: &[LightSource]) {
    seed.resize(levels.len().max(seed.len()), ([0; 3], 0));
    for s in sources {
        let idx = usize::from(s.y) * width + usize::from(s.x);
        if levels.get(idx) == Some(&s.level) {
            let (sum, count) = &mut seed[idx];
            for (c, v) in sum.iter_mut().zip([s.color.0, s.color.1, s.color.2]) {
                *c += u32::from(v);
            }
            *count += 1;
        }
    }
}

/// Take `sources` out of `seed` again.
fn clear(seed: &mut [([u32; 3], u32)], width: usize, sources: &[LightSource]) {
    for s in sources {
        if let Some(seed) = seed.get_mut(usize::from(s.y) * width + usize::from(s.x)) {
            *seed = ([0; 3], 0);
        }
    }
}

/// The hue of the lit tile `idx`, those of brighter tiles being known.
fn hue_of(
    idx: usize,
    size: (usize, usize),
    levels: &[u8],
    blocks: &impl Fn(usize) -> bool,
    seed: &[([u32; 3], u32)],
    hue: &[[u8; 3]],
) -> [u8; 3] {
    let (sum, count) = match seed[idx] {
        (_, 0) => from_brighter(idx, size, levels, blocks, hue),
        own => own,
    };
    match count {
        0 => [255; 3],
        _ => sum.map(|c| (c / count) as u8),
    }
}

/// The tiles beside `idx`.
fn sides(idx: usize, width: usize, height: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (idx % width, idx / width);
    let sides = [
        (y > 0).then(|| idx - width),
        (x + 1 < width).then_some(idx + 1),
        (y + 1 < height).then_some(idx + width),
        (x > 0).then(|| idx - 1),
    ];
    sides.into_iter().flatten()
}

/// The summed hue and count of tile `idx`'s open side neighbours one level
/// brighter than it (their hue is already final).
fn from_brighter(
    idx: usize,
    (width, height): (usize, usize),
    levels: &[u8],
    blocks: &impl Fn(usize) -> bool,
    hue: &[[u8; 3]],
) -> ([u32; 3], u32) {
    let mut sum = [0u32; 3];
    let mut count = 0;
    for nb in sides(idx, width, height) {
        if levels[nb] == levels[idx].saturating_add(1) && !blocks(nb) {
            for (c, v) in sum.iter_mut().zip(hue[nb]) {
                *c += u32::from(v);
            }
            count += 1;
        }
    }
    (sum, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: LightColor = LightColor(255, 0, 0);
    const BLUE: LightColor = LightColor(0, 0, 255);

    fn source(x: u16, y: u16, level: u8, color: LightColor) -> LightSource {
        LightSource { x, y, level, color }
    }

    #[test]
    fn white_sources_give_no_hues() {
        let levels = [3, 2, 1];
        let s = [source(0, 0, 3, LightColor::WHITE)];
        assert!(hues(3, &levels, |_| false, &s, &mut Scratch::default()).is_empty());
    }

    #[test]
    fn a_hue_follows_its_light() {
        let levels = [3, 2, 1, 0];
        let s = [source(0, 0, 3, RED)];
        let h = hues(4, &levels, |_| false, &s, &mut Scratch::default());
        assert_eq!(h[..3], [[255, 0, 0]; 3]);
        assert_eq!(h[3], [255; 3], "unlit stays white");
    }

    #[test]
    fn equal_lights_blend_where_they_meet() {
        // Red at the left, blue at the right, both level 2: the middle tile
        // is lit 1 by each.
        let levels = [2, 1, 2];
        let s = [source(0, 0, 2, RED), source(2, 0, 2, BLUE)];
        let h = hues(3, &levels, |_| false, &s, &mut Scratch::default());
        assert_eq!(h[1], [127, 0, 127]);
    }

    #[test]
    fn a_hue_does_not_cross_a_wall() {
        // A red room | wall | a white-lit room: the wall is lit from the
        // red side but passes nothing on.
        let levels = [5, 4, 4, 5];
        let s = [source(0, 0, 5, RED), source(3, 0, 5, LightColor::WHITE)];
        let h = hues(4, &levels, |i| i == 1, &s, &mut Scratch::default());
        assert_eq!(h[2], [255; 3], "lit from the white side only");
        assert_eq!(h[1], [255, 0, 0], "the wall's face takes the red");
    }

    #[test]
    fn a_dimmed_source_takes_the_brighter_light() {
        // A red source of 1 sits where a white one gives 3.
        let levels = [3, 2];
        let s = [source(0, 0, 3, LightColor::WHITE), source(1, 0, 1, RED)];
        let h = hues(2, &levels, |_| false, &s, &mut Scratch::default());
        assert_eq!(h[1], [255; 3]);
    }
}
