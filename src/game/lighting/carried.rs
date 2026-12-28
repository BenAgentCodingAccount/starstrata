//! The light people carry, a helmet's lamp or the player's own, laid over
//! the light of everything that stays where it is: somebody walking then
//! costs the few tiles round them, never the whole grid. What comes out is
//! what [`super::compute_levels_light`] gives with their lights among its
//! sources: a tile's light is the most any source gives it, and a hue
//! follows from the levels next to it ([`super::hue::again`]).

use super::compute::{blocks_of, spread, LevelLight, Scratch, PLAYER_LIGHT};
use super::{LightMap, LightSource};
use crate::game::defs::LightColor;
use crate::game::world::Position;

/// The lights people carry on one level: `lamps` they wear, how bright, and
/// that of the `player`.
pub(super) fn sources(lamps: &[(Position, u8)], player: Option<Position>) -> Vec<LightSource> {
    let player = player.map(|at| (at, PLAYER_LIGHT));
    let source = |(at, level): (Position, u8)| LightSource {
        x: at.x,
        y: at.y,
        level,
        color: LightColor::WHITE,
    };
    let all = lamps.iter().copied().chain(player);
    all.map(source).collect()
}

/// Lay the lights of `carried`, those on each of `levels`, over `still`,
/// the light of all else there. A level they don't reach keeps the very map
/// it has.
pub(super) fn over(
    levels: &[LevelLight],
    still: &[LightMap],
    carried: &[Vec<LightSource>],
    scratch: &mut Scratch,
) -> Vec<LightMap> {
    if carried.iter().all(Vec::is_empty) {
        return still.to_vec();
    }
    let values = &mut scratch.values;
    values.resize_with(levels.len().max(values.len()), Vec::new);
    for (values, map) in values.iter_mut().zip(still) {
        values.clear();
        values.extend(map.levels());
    }
    let mut brighter: Vec<Vec<usize>> = vec![Vec::new(); levels.len()];
    spread(levels, carried, scratch, |li, idx| brighter[li].push(idx));
    let maps = levels.iter().zip(still).zip(carried).zip(brighter);
    maps.zip(&scratch.values)
        .map(|((((level, still), carried), mut changed), values)| {
            if changed.is_empty() && carried.is_empty() {
                return still.clone();
            }
            let width = level.tile_map.width();
            // Where a carried light is no brighter than what was there, its
            // white still counts.
            let places = carried.iter();
            changed
                .extend(places.map(|s| usize::from(s.y) * usize::from(width) + usize::from(s.x)));
            let mut sources = still.sources().to_vec();
            sources.extend(carried);
            let mut hues = still.hues().to_vec();
            if !hues.is_empty() {
                let blocks = blocks_of(level);
                let hue = &mut scratch.hue;
                super::hue::again(
                    width.into(),
                    values,
                    blocks,
                    &sources,
                    &changed,
                    &mut hues,
                    hue,
                );
            }
            LightMap::from_levels(width, level.tile_map.height(), values, sources, hues)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::compute::compute_with;
    use super::super::{compute_levels_light, glowing};
    use super::*;
    use crate::game::vertical::{openings, Through};

    #[test]
    fn carried_light_laid_over_the_rest_is_as_if_worked_out_with_it() {
        let mut engine = crate::game::GameEngine::new_demo_scene();
        for _ in 0..5 {
            engine.tick();
        }
        let defs = engine.defs();
        let (mut scratch, mut coloured, mut changed) = (Scratch::default(), 0, 0);
        for grid in engine.grids().iter() {
            let zs: Vec<i16> = grid.levels.zs().collect();
            let ups: Vec<_> = zs
                .iter()
                .map(|&z| openings(grid, defs, z, Through::Light))
                .collect();
            let level = |i: usize| &grid.level(zs[i]).unwrap().tile_map;
            let glows: Vec<_> = (0..zs.len()).map(|i| glowing(defs, level(i))).collect();
            for turn in 0..60usize {
                // Up to three lamps about the grid, some on one tile, and
                // the player on some turns.
                let places: Vec<Vec<(Position, u8)>> = (0..zs.len())
                    .map(|i| {
                        let map = level(i);
                        let lamp = |n: usize| {
                            let x = (turn * 7 + n * 5) % usize::from(map.width());
                            let y = (turn * 11 + n * 3 * (turn % 2)) % usize::from(map.height());
                            (
                                Position::new(grid.id, x as u16, y as u16, zs[i]),
                                6 + (n * 4) as u8,
                            )
                        };
                        (0..(turn + i) % 4).map(lamp).collect()
                    })
                    .collect();
                let player = |i: usize| {
                    (turn % 3 == 0 && i == 0).then(|| {
                        Position::new(grid.id, (turn % 9) as u16, (turn % 7) as u16, zs[i])
                    })
                };
                let input = |i: usize, with: bool| {
                    let its = grid.level(zs[i]).unwrap();
                    LevelLight {
                        defs,
                        tile_map: &its.tile_map,
                        power: &its.power,
                        decorations: &[],
                        player: player(i).filter(|_| with),
                        lamps: if with { &places[i] } else { &[] },
                        up: &ups[i],
                        glows: &glows[i],
                    }
                };
                let without: Vec<_> = (0..zs.len()).map(|i| input(i, false)).collect();
                let with: Vec<_> = (0..zs.len()).map(|i| input(i, true)).collect();
                let still = compute_with(&without, &mut scratch);
                let carried: Vec<_> = (0..zs.len())
                    .map(|i| sources(&places[i], player(i)))
                    .collect();
                let laid = over(&without, &still, &carried, &mut scratch);
                assert_eq!(laid, compute_levels_light(&with), "{:?} {turn}", grid.id);
                coloured += laid.iter().filter(|m| !m.hues().is_empty()).count();
                changed += usize::from(laid != still);
            }
        }
        assert!(coloured > 50 && changed > 50, "{coloured} {changed}");
    }
}
