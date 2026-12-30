//! Working out light levels: the sources, and how far their light spreads
//! over one level or over all of a grid's levels at once.

use std::collections::BTreeSet;

use super::{blocks_light, kind_blocks_light, Light, LightMap, LightSource};
use crate::game::defs::{Defs, LightColor};
use crate::game::power::PowerStatus;
use crate::game::world::{Position, TileKind, TileMap, TileShape, TileState, BESIDE};

/// The light the player carries.
pub const PLAYER_LIGHT: u8 = 5;

/// The inputs for one level's light.
pub struct LevelLight<'a> {
    /// How much light each kind gives off, and what blocks it.
    pub defs: &'a Defs,
    /// The level's tiles.
    pub tile_map: &'a TileMap,
    /// The level's power: which lamps and machines are powered.
    pub power: &'a PowerStatus,
    /// The decorations on this level (those with `light` give it off).
    pub decorations: &'a [(Position, u16)],
    /// The player, when they stand on this level.
    pub player: Option<Position>,
    /// The lamps people wear on this level (an EVA helmet's), and how bright.
    pub lamps: &'a [(Position, u8)],
    /// Where light passes between this level and the one above it, in
    /// row-major order (`crate::game::vertical::openings`). Empty for the
    /// top level.
    pub up: &'a [(u16, u16)],
    /// The tiles that glow by themselves ([`glowing`]).
    pub glows: &'a [(u16, u16)],
}

/// What working out light writes in, kept so that the next time needs no
/// new memory. What was in it before never shows.
#[derive(Debug, Default)]
pub(super) struct Scratch {
    /// Each level's light so far, row-major.
    pub values: Vec<Vec<u8>>,
    /// `buckets[v]` holds tiles raised to light `v`, waiting to spread.
    buckets: Vec<Vec<(usize, u16, u16)>>,
    pub hue: super::hue::Scratch,
}

/// The tiles of `map` whose kind glows by itself (`glow` in `tiles.ron`),
/// row by row. They follow from the tiles alone.
pub fn glowing(defs: &Defs, map: &TileMap) -> Vec<(u16, u16)> {
    let mut glows = [false; TileKind::ALL.len()];
    for def in defs.tiles.iter().filter(|d| d.glow > 0) {
        glows[def.kind as usize] = true;
    }
    let width = usize::from(map.width());
    let cells = map.cells().0.iter().enumerate();
    cells
        .filter(|(_, &kind)| glows[kind as usize])
        .map(|(i, _)| ((i % width) as u16, (i / width) as u16))
        .collect()
}

/// Compute the [`LightMap`] of a single level.
///
/// Sources, at the `light` their kind has in `defs`:
/// * a powered tile (a lamp, a machine), unless switched off;
/// * a powered wall fixture (a wall light), on the tile in front of its
///   wall (a fixture switched off draws no power, so it is never powered);
/// * a tile that glows (`glow`), always;
/// * a decoration (the reactor), always;
/// * the player, [`PLAYER_LIGHT`], always, and lamps people wear.
///
/// Light drops by 1 per tile over the 4 side neighbours. A tile's light is
/// the maximum over all sources. A blocking tile ([`blocks_light`]) is lit
/// but does not pass light on.
pub fn compute_light_map(
    defs: &Defs,
    tile_map: &TileMap,
    power_status: &PowerStatus,
    decorations: &[(Position, u16)],
    player_pos: Option<Position>,
) -> LightMap {
    compute_levels_light(&[LevelLight {
        defs,
        tile_map,
        power: power_status,
        decorations,
        player: player_pos,
        lamps: &[],
        up: &[],
        glows: &glowing(defs, tile_map),
    }])
    .pop()
    .expect("one level in, one map out")
}

/// Compute the light of a grid's levels together, `levels` lowest first,
/// one [`LightMap`] each.
///
/// The rules of [`compute_light_map`] hold on every level, and a tile in a
/// level's `up` list is also a neighbour of the same tile on the level
/// above: light crosses there with the usual drop of 1.
///
/// Every source spreads at once, brightest first (a bucket per level of
/// light), so a tile is visited only while its light can still rise. That
/// gives the same maximum over sources as one flood per source, at the cost
/// of one pass over the lit tiles.
pub fn compute_levels_light(levels: &[LevelLight]) -> Vec<LightMap> {
    compute_with(levels, &mut Scratch::default())
}

/// [`compute_levels_light`], written in `scratch`.
pub(super) fn compute_with(levels: &[LevelLight], scratch: &mut Scratch) -> Vec<LightMap> {
    let values = &mut scratch.values;
    values.resize_with(levels.len().max(values.len()), Vec::new);
    for (values, l) in values.iter_mut().zip(levels) {
        values.clear();
        values.resize(l.tile_map.cells().0.len(), 0);
    }
    let found: Vec<Vec<LightSource>> = levels.iter().map(sources).collect();
    spread(levels, &found, scratch, |_, _| ());
    let Scratch { values, hue, .. } = scratch;
    levels
        .iter()
        .zip(&*values)
        .zip(found)
        .map(|((l, v), s)| {
            let map = l.tile_map;
            let hues = super::hue::hues(usize::from(map.width()), v, blocks_of(l), &s, hue);
            LightMap::from_levels(map.width(), map.height(), v, s, hues)
        })
        .collect()
}

/// Whether the tile at an index of `level` blocks light.
pub(super) fn blocks_of<'a>(level: &'a LevelLight) -> impl Fn(usize) -> bool + 'a {
    let (map, width) = (level.tile_map, usize::from(level.tile_map.width()));
    move |idx| {
        let (x, y) = ((idx % width) as u16, (idx / width) as u16);
        blocks_light(level.defs, map, x, y)
    }
}

/// Spread the light of `found`, the sources on each of `levels`, over what
/// is in `scratch` already. `raised` is told of every tile that got
/// brighter: its level's place in `levels`, and its own there.
pub(super) fn spread(
    levels: &[LevelLight],
    found: &[Vec<LightSource>],
    scratch: &mut Scratch,
    mut raised: impl FnMut(usize, usize),
) {
    let Scratch {
        values, buckets, ..
    } = scratch;
    buckets.resize_with(usize::from(Light::MAX_LIGHT) + 1, Vec::new);
    // Raise tile `(x, y)` of level `li` to `lvl` if that is brighter, and
    // queue it to spread.
    let mut raise = |values: &mut [Vec<u8>],
                     buckets: &mut [Vec<(usize, u16, u16)>],
                     li: usize,
                     x: u16,
                     y: u16,
                     lvl: u8| {
        let map = levels[li].tile_map;
        if !map.in_bounds(x, y) || lvl == 0 {
            return;
        }
        let idx = usize::from(y) * usize::from(map.width()) + usize::from(x);
        if lvl > values[li][idx] {
            values[li][idx] = lvl;
            buckets[usize::from(lvl)].push((li, x, y));
            raised(li, idx);
        }
    };
    for (li, level_sources) in found.iter().enumerate() {
        for s in level_sources {
            raise(values, buckets, li, s.x, s.y, s.level);
        }
    }
    // The tiles that got brighter with a shape on them or on a side.
    let mut by_shapes: Vec<(usize, u16, u16)> = Vec::new();
    for lvl in (1..=Light::MAX_LIGHT).rev() {
        // Light only spreads to lower levels, so nothing joins these.
        let mut batch = std::mem::take(&mut buckets[usize::from(lvl)]);
        for (li, x, y) in batch.drain(..) {
            let map = levels[li].tile_map;
            let idx = usize::from(y) * usize::from(map.width()) + usize::from(x);
            let by_shape = map.is_by_shape(x, y);
            if by_shape {
                by_shapes.extend([(li, x, y)]);
            }
            // Raised again since it was queued: that copy spreads instead.
            if values[li][idx] != lvl || blocks_light(levels[li].defs, map, x, y) {
                continue;
            }
            let next = lvl - 1;
            for (side, (dx, dy)) in BESIDE.into_iter().enumerate() {
                let shape = |x, y| dark_shape(levels[li].defs, map, x, y);
                if by_shape && map.gap_where(x, y, side, shape) == 0 {
                    continue;
                }
                let (nx, ny) = (i32::from(x) + i32::from(dx), i32::from(y) + i32::from(dy));
                if let (Ok(nx), Ok(ny)) = (u16::try_from(nx), u16::try_from(ny)) {
                    raise(values, buckets, li, nx, ny, next);
                }
            }
            if li + 1 < levels.len() && opens(levels[li].up, x, y) {
                raise(values, buckets, li + 1, x, y, next);
            }
            if li > 0 && opens(levels[li - 1].up, x, y) {
                raise(values, buckets, li - 1, x, y, next);
            }
        }
        buckets[usize::from(lvl)] = batch;
    }
    light_shapes(levels, by_shapes, values, &mut raised);
}

/// Light what is solid of a shaped tile from its back too, and the walls it
/// stands before through it: they pass nothing on. Only round the tiles
/// `lit`: nothing else can have changed.
fn light_shapes(
    levels: &[LevelLight],
    lit: Vec<(usize, u16, u16)>,
    values: &mut [Vec<u8>],
    raised: &mut impl FnMut(usize, usize),
) {
    let shaped = lit.into_iter().flat_map(|(li, x, y)| {
        let map = levels[li].tile_map;
        let round = sides_of(map, x, y).chain([(x, y)]);
        let shaped = round.filter(|&(x, y)| map.shape(x, y).is_some());
        shaped.map(move |at| (li, at)).collect::<Vec<_>>()
    });
    let shaped: BTreeSet<_> = shaped.collect();
    let mut raise = |values: &mut [Vec<u8>], li: usize, idx: usize, lvl: u8| {
        if lvl > values[li][idx] {
            values[li][idx] = lvl;
            raised(li, idx);
        }
    };
    let idx = |li: usize, (x, y): (u16, u16)| {
        usize::from(y) * usize::from(levels[li].tile_map.width()) + usize::from(x)
    };
    for &(li, (x, y)) in &shaped {
        let (map, defs) = (levels[li].tile_map, levels[li].defs);
        let open = sides_of(map, x, y).filter(|&(x, y)| {
            !blocks_light(defs, map, x, y) && dark_shape(defs, map, x, y).is_none()
        });
        let lvl = open.map(|at| values[li][idx(li, at)]).max();
        let lvl = lvl.unwrap_or(0).saturating_sub(1);
        raise(values, li, idx(li, (x, y)), lvl);
    }
    for &(li, (x, y)) in &shaped {
        let (map, defs) = (levels[li].tile_map, levels[li].defs);
        let lvl = values[li][idx(li, (x, y))].saturating_sub(1);
        for at in walls_by(defs, map, (x, y)) {
            raise(values, li, idx(li, at), lvl);
        }
    }
    // A corner of the hull has no light but its walls'.
    let corners: BTreeSet<_> = shaped
        .iter()
        .flat_map(|&(li, at)| {
            let (map, defs) = (levels[li].tile_map, levels[li].defs);
            let beyond = walls_by(defs, map, at).flat_map(move |(x, y)| sides_of(map, x, y));
            beyond.chain([at]).map(move |at| (li, at))
        })
        .collect();
    for (li, (x, y)) in corners {
        let (map, defs) = (levels[li].tile_map, levels[li].defs);
        if dark_shape(defs, map, x, y).is_none() {
            continue;
        }
        let lvl = walls_by(defs, map, (x, y)).map(|at| values[li][idx(li, at)]);
        let lvl = lvl.max().unwrap_or(0).saturating_sub(1);
        raise(values, li, idx(li, (x, y)), lvl);
    }
}

/// The whole tiles on the sides of `(x, y)` that stop light.
fn walls_by<'a>(
    defs: &'a Defs,
    map: &'a TileMap,
    (x, y): (u16, u16),
) -> impl Iterator<Item = (u16, u16)> + 'a {
    let whole = move |&(x, y): &(u16, u16)| map.shape(x, y).is_none();
    let sides = sides_of(map, x, y).filter(whole);
    sides.filter(move |&(x, y)| blocks_light(defs, map, x, y))
}

/// The tiles on the sides of `(x, y)`, on the map.
fn sides_of(map: &TileMap, x: u16, y: u16) -> impl Iterator<Item = (u16, u16)> + '_ {
    let beside = move |(dx, dy)| x.checked_add_signed(dx).zip(y.checked_add_signed(dy));
    let beside = BESIDE.into_iter().filter_map(beside);
    beside.filter(|&(x, y)| map.in_bounds(x, y))
}

/// The shape of what stops light in part of the tile at `(x, y)`: a pane
/// lets it through.
fn dark_shape(defs: &Defs, map: &TileMap, x: u16, y: u16) -> Option<TileShape> {
    let shape = map.shape(x, y)?;
    let kind = map.tile(x, y)?;
    kind_blocks_light(defs.tile(kind).blocks_light, map.state(x, y)).then_some(shape)
}

/// Whether `(x, y)` is in a row-major list of openings.
fn opens(up: &[(u16, u16)], x: u16, y: u16) -> bool {
    up.binary_search_by_key(&(y, x), |&(ox, oy)| (oy, ox))
        .is_ok()
}

/// Every light source on a level. Tiles come from the powered list: only
/// powered ones shine, and not when switched off (a tile with no state
/// counts as on).
fn sources(level: &LevelLight) -> Vec<LightSource> {
    let (map, defs) = (level.tile_map, level.defs);
    let mut sources: Vec<LightSource> = Vec::new();
    let mut add = |x: u16, y: u16, level: u8, color: LightColor| {
        sources.push(LightSource { x, y, level, color });
    };
    for &(x, y) in &level.power.powered {
        let Some(kind) = map.tile(x, y) else { continue };
        let off = matches!(map.state(x, y), Some(TileState::Machine { on: false }));
        let def = defs.tile(kind);
        if def.light > 0 && !off {
            add(x, y, def.light, def.light_color);
        }
    }
    for &(x, y) in level.glows {
        let Some(kind) = map.tile(x, y) else { continue };
        let def = defs.tile(kind);
        add(x, y, def.glow, def.light_color);
    }
    for &(x, y, wall) in &level.power.powered_fixtures {
        let Some(fixture) = map.fixture((x, y, wall)) else {
            continue;
        };
        let def = defs.fixture(fixture.kind);
        if def.light > 0 && fixture.on {
            add(x, y, def.light, def.light_color);
        }
    }
    for (pos, kind) in level.decorations {
        let light = defs.decoration_light(*kind);
        if light > 0 {
            add(pos.x, pos.y, light, defs.decoration_light_color(*kind));
        }
    }
    sources.extend(super::carried::sources(level.lamps, level.player));
    sources
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_goes_round_a_slant_and_not_through_it() {
        use crate::game::world::{ShapeForm, TileShape};
        let mut map = TileMap::filled(3, 3, TileKind::Wall);
        // A bend: from the left into the middle, and down out of it.
        map.set_tile(0, 1, TileKind::Lamp).unwrap();
        map.set_tile(1, 2, TileKind::Floor).unwrap();
        map.set_tile(2, 1, TileKind::Floor).unwrap();
        let power = PowerStatus {
            powered: vec![(0, 1)],
            ..Default::default()
        };
        // Solid at the upper right: open to the left and below.
        map.set_shape(1, 1, Some(TileShape::new(ShapeForm::Slant, 2, false)))
            .unwrap();
        let lm = compute_light_map(Defs::builtin(), &map, &power, &[], None);
        let at = |x, y| lm.light(x, y).level;
        assert_eq!([at(1, 1), at(1, 2), at(2, 1)], [14, 13, 0]);
        // Turned away it is lit and stops it.
        map.set_shape(1, 1, Some(TileShape::new(ShapeForm::Slant, 0, false)))
            .unwrap();
        let lm = compute_light_map(Defs::builtin(), &map, &power, &[], None);
        let at = |x, y| lm.light(x, y).level;
        assert_eq!([at(1, 1), at(1, 2), at(2, 1)], [14, 0, 0]);
    }

    /// The wall behind a rounded room corner is as good as lit by the room.
    #[test]
    fn a_wall_behind_a_shaped_corner_is_lit() {
        use crate::game::world::{ShapeForm, TileShape};
        let mut map = TileMap::filled(4, 3, TileKind::Wall);
        map.set_tile(3, 1, TileKind::Lamp).unwrap();
        map.set_tile(2, 1, TileKind::Floor).unwrap();
        let hollow = TileShape::new(ShapeForm::Hollow, 0, false);
        map.set_shape(1, 1, Some(hollow)).unwrap();
        let power = PowerStatus {
            powered: vec![(3, 1)],
            ..Default::default()
        };
        let lm = compute_light_map(Defs::builtin(), &map, &power, &[], None);
        assert!(light_at(&lm, 1, 1) > 1);
        assert_eq!(light_at(&lm, 0, 1), light_at(&lm, 1, 1) - 1);
    }

    /// A slanted corner of the hull is lit as the walls beside it are.
    #[test]
    fn a_corner_of_the_hull_is_lit_by_its_walls() {
        use crate::game::world::{ShapeForm, TileShape};
        let mut map = TileMap::filled(5, 5, TileKind::Space);
        for (x, y) in (1..4).flat_map(|y| (1..4).map(move |x| (x, y))) {
            map.set_tile(x, y, TileKind::Wall).unwrap();
        }
        map.set_tile(2, 2, TileKind::Lamp).unwrap();
        let slant = TileShape::new(ShapeForm::Slant, 3, false);
        map.set_shape(1, 1, Some(slant)).unwrap();
        let power = PowerStatus {
            powered: vec![(2, 2)],
            ..Default::default()
        };
        let lm = compute_light_map(Defs::builtin(), &map, &power, &[], None);
        assert!(light_at(&lm, 2, 1) > 1);
        assert_eq!(light_at(&lm, 1, 1), light_at(&lm, 2, 1) - 1);
    }

    fn empty_map() -> TileMap {
        TileMap::filled(40, 40, TileKind::Floor)
    }

    fn light_at(lm: &LightMap, x: u16, y: u16) -> u8 {
        lm.light(x, y).level
    }

    #[test]
    fn lone_source_falls_off_by_distance() {
        let tile_map = empty_map();
        let power_status = PowerStatus::new();
        let decorations = Vec::new();
        // A level-15 source at (20, 20), powered. There are no lamps/machines,
        // so we simulate a source directly via the reactor path is not possible;
        // instead test flood semantics through a reactor-like source is not
        // exposed here. We test blocking and space instead in other tests.
        let lm = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &power_status,
            &decorations,
            None,
        );
        assert!(lm.light(20, 20).is_dark());
        assert!(lm.light(0, 0).is_dark());
    }

    #[test]
    fn out_of_bounds_is_dark() {
        let tile_map = empty_map();
        let lm = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &PowerStatus::new(),
            &Vec::new(),
            None,
        );
        assert!(lm.light(40, 20).is_dark());
        assert!(lm.light(20, 40).is_dark());
        assert!(lm.light(999, 999).is_dark());
    }

    #[test]
    fn wall_blocks_light_but_is_lit() {
        let mut tile_map = empty_map();
        // A full-width wall row at y = 21 is a real barrier: light cannot get
        // around it. Source lamp at (20, 20), powered.
        for x in 0..tile_map.width() {
            let _ = tile_map.set_tile(x, 21, TileKind::Wall);
        }
        let _ = tile_map.set_tile(20, 20, TileKind::Lamp);
        let power_status = PowerStatus {
            networks: Vec::new(),
            powered: vec![(20, 20)],
            ..Default::default()
        };
        let lm = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &power_status,
            &Vec::new(),
            None,
        );
        // Lamp tile itself is lit.
        assert_eq!(light_at(&lm, 20, 20), 15);
        // The wall tile is lit.
        assert_eq!(light_at(&lm, 20, 21), 14);
        // The far side of the wall row is dark.
        assert!(lm.light(20, 22).is_dark());
    }

    #[test]
    fn open_door_passes_light() {
        let mut tile_map = empty_map();
        let _ = tile_map.set_tile(20, 20, TileKind::Lamp);
        let _ = tile_map.set_tile(20, 21, TileKind::Door);
        let _ = tile_map.set_state(20, 21, TileState::Door { open: true });
        let power_status = PowerStatus {
            networks: Vec::new(),
            powered: vec![(20, 20)],
            ..Default::default()
        };
        let lm = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &power_status,
            &Vec::new(),
            None,
        );
        assert_eq!(light_at(&lm, 20, 20), 15);
        assert_eq!(light_at(&lm, 20, 21), 14);
        assert_eq!(light_at(&lm, 20, 22), 13);
    }

    #[test]
    fn closed_door_blocks_light() {
        let mut tile_map = empty_map();
        // A full-width closed-door row at y = 21 is a real barrier.
        for x in 0..tile_map.width() {
            tile_map.set_tile(x, 21, TileKind::Door).unwrap();
        }
        let _ = tile_map.set_tile(20, 20, TileKind::Lamp);
        let power_status = PowerStatus {
            networks: Vec::new(),
            powered: vec![(20, 20)],
            ..Default::default()
        };
        let lm = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &power_status,
            &Vec::new(),
            None,
        );
        assert_eq!(light_at(&lm, 20, 20), 15);
        // The door tile is lit.
        assert_eq!(light_at(&lm, 20, 21), 14);
        // The far side of the door row is dark.
        assert!(lm.light(20, 22).is_dark());
    }

    #[test]
    fn space_does_not_block_light() {
        let mut tile_map = empty_map();
        // Strip of Space at x=21, y 20..22, with a lamp at (20,21) and floor
        // beyond at (22,21).
        let _ = tile_map.set_tile(20, 21, TileKind::Lamp);
        for y in 20..=22 {
            let _ = tile_map.set_tile(21, y, TileKind::Space);
        }
        let _ = tile_map.set_tile(22, 21, TileKind::Floor);
        let power_status = PowerStatus {
            networks: Vec::new(),
            powered: vec![(20, 21)],
            ..Default::default()
        };
        let lm = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &power_status,
            &Vec::new(),
            None,
        );
        // Space tiles are lit as the beam crosses them.
        assert_eq!(light_at(&lm, 21, 21), 14);
        // Floor beyond the space strip is lit.
        assert_eq!(light_at(&lm, 22, 21), 13);
    }

    #[test]
    fn unpowered_lamp_gives_no_light() {
        let mut tile_map = empty_map();
        let _ = tile_map.set_tile(20, 20, TileKind::Lamp);
        let power_status = PowerStatus {
            networks: Vec::new(),
            powered: Vec::new(),
            ..Default::default()
        };
        let lm = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &power_status,
            &Vec::new(),
            None,
        );
        assert!(lm.light(20, 20).is_dark());
    }

    #[test]
    fn max_is_two_source_maximum() {
        let mut tile_map = empty_map();
        let _ = tile_map.set_tile(10, 20, TileKind::Lamp);
        let _ = tile_map.set_tile(30, 20, TileKind::Lamp);
        let power_status = PowerStatus {
            networks: Vec::new(),
            powered: vec![(10, 20), (30, 20)],
            ..Default::default()
        };
        let lm = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &power_status,
            &Vec::new(),
            None,
        );
        // Midpoint (20,20) is distance 10 from each: level 5 from both -> 5.
        assert_eq!(light_at(&lm, 20, 20), 5);
        // Closer to the left lamp.
        assert_eq!(light_at(&lm, 12, 20), 13);
        assert_eq!(light_at(&lm, 28, 20), 13);
    }

    #[test]
    fn two_sources_take_max() {
        // Two lamps 6 tiles apart on an open powered network.
        let mut tile_map = empty_map();
        let _ = tile_map.set_tile(20, 20, TileKind::Lamp);
        let _ = tile_map.set_tile(26, 20, TileKind::Lamp);
        let power_status = PowerStatus {
            networks: Vec::new(),
            powered: vec![(20, 20), (26, 20)],
            ..Default::default()
        };
        let lm = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &power_status,
            &Vec::new(),
            None,
        );
        // Each lamp is at full brightness on its own tile.
        assert_eq!(light_at(&lm, 20, 20), 15);
        assert_eq!(light_at(&lm, 26, 20), 15);
        // Tile 2 from lamp A (level 13) and 4 from lamp B (level 11): max is 13.
        assert_eq!(light_at(&lm, 22, 20), 13);
        // Midpoint: 3 from each, level 12 from both -> 12.
        assert_eq!(light_at(&lm, 23, 20), 12);
    }

    #[test]
    fn reactor_gives_level_10() {
        let tile_map = empty_map();
        let lm = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &PowerStatus::new(),
            &[(Position::primary(20, 20), 1)],
            None,
        );
        assert_eq!(light_at(&lm, 20, 20), 10);
        assert_eq!(light_at(&lm, 21, 20), 9);
    }

    #[test]
    fn the_map_keeps_its_sources_and_their_colours() {
        let defs = crate::game::defs::Defs::builtin();
        let tile_map = empty_map();
        let lm = compute_light_map(
            defs,
            &tile_map,
            &PowerStatus::new(),
            &[(Position::primary(20, 20), 1)],
            Some(Position::primary(3, 4)),
        );
        let reactor = LightSource {
            x: 20,
            y: 20,
            level: 10,
            color: defs.decoration_light_color(1),
        };
        let player = LightSource {
            x: 3,
            y: 4,
            level: PLAYER_LIGHT,
            color: LightColor::WHITE,
        };
        assert_eq!(lm.sources(), [reactor, player]);
        assert_ne!(reactor.color, LightColor::WHITE, "the reactor glows");
    }

    #[test]
    fn player_gives_level_5_and_moves() {
        let tile_map = empty_map();
        let lm = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &PowerStatus::new(),
            &Vec::new(),
            Some(Position::primary(20, 20)),
        );
        assert_eq!(light_at(&lm, 20, 20), 5);
        let lm2 = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &PowerStatus::new(),
            &Vec::new(),
            Some(Position::primary(25, 25)),
        );
        assert!(lm2.light(20, 20).is_dark());
        assert_eq!(light_at(&lm2, 25, 25), 5);
    }

    #[test]
    fn lone_source_falloff() {
        let mut tile_map = empty_map();
        let _ = tile_map.set_tile(20, 20, TileKind::Lamp);
        let power_status = PowerStatus {
            networks: Vec::new(),
            powered: vec![(20, 20)],
            ..Default::default()
        };
        let lm = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &power_status,
            &Vec::new(),
            None,
        );
        assert_eq!(light_at(&lm, 20, 20), 15);
        // Level at distance d is 15 - d.
        for d in 0..=15u32 {
            let x = (20 + d) as u16;
            assert_eq!(
                light_at(&lm, x, 20),
                15u8 - d as u8,
                "level at distance {d}"
            );
        }
        // 0 from distance 15 on (i.e. distance 16+ is dark).
        for d in 16..20u32 {
            let x = (20 + d) as u16;
            assert!(lm.light(x, 20).is_dark(), "level at distance {d}");
        }
    }

    #[test]
    fn machine_source_level_6() {
        let mut tile_map = empty_map();
        // A machine with no state counts as on.
        let _ = tile_map.set_tile(20, 20, TileKind::Machine);
        let power_status = PowerStatus {
            networks: Vec::new(),
            powered: vec![(20, 20)],
            ..Default::default()
        };
        let lm = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &power_status,
            &Vec::new(),
            None,
        );
        assert_eq!(light_at(&lm, 20, 20), 6);
        // Switching it off removes its light.
        let _ = tile_map.set_state(20, 20, TileState::Machine { on: false });
        let lm2 = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &tile_map,
            &power_status,
            &Vec::new(),
            None,
        );
        assert!(lm2.light(20, 20).is_dark());
    }

    #[test]
    fn light_worked_out_over_other_light_is_as_worked_out_afresh() {
        let engine = crate::game::GameEngine::new_demo_scene();
        let defs = engine.defs();
        let mut scratch = Scratch::default();
        let mut coloured = 0;
        // Maps of other sizes and other lights one after the other.
        for grid in engine.grids().iter().chain(engine.grids().iter()) {
            for (_, level) in grid.levels.iter() {
                let glows = glowing(defs, &level.tile_map);
                let input = [LevelLight {
                    defs,
                    tile_map: &level.tile_map,
                    power: &level.power,
                    decorations: &[],
                    player: Some(Position::primary(3, 3)),
                    lamps: &[],
                    up: &[],
                    glows: &glows,
                }];
                let maps = compute_with(&input, &mut scratch);
                assert_eq!(maps, compute_levels_light(&input));
                coloured += usize::from(!maps[0].hues().is_empty());
            }
        }
        assert!(coloured > 1, "{coloured}");
    }

    #[test]
    fn light_crosses_between_levels_only_through_openings() {
        let mut lower = empty_map();
        let _ = lower.set_tile(20, 20, TileKind::Lamp);
        let upper = empty_map();
        let power = PowerStatus {
            networks: Vec::new(),
            powered: vec![(20, 20)],
            ..Default::default()
        };
        let none = PowerStatus::new();
        // An opening two tiles east of the lamp.
        let up = [(22u16, 20u16)];
        let maps = compute_levels_light(&[
            LevelLight {
                defs: crate::game::defs::Defs::builtin(),
                tile_map: &lower,
                power: &power,
                decorations: &[],
                player: None,
                lamps: &[],
                up: &up,
                glows: &[],
            },
            LevelLight {
                defs: crate::game::defs::Defs::builtin(),
                tile_map: &upper,
                power: &none,
                decorations: &[],
                player: None,
                lamps: &[],
                up: &[],
                glows: &[],
            },
        ]);
        assert_eq!(light_at(&maps[0], 22, 20), 13);
        // One more step up through the opening, then spreading on.
        assert_eq!(light_at(&maps[1], 22, 20), 12);
        assert_eq!(light_at(&maps[1], 23, 20), 11);
        // Straight above the lamp is reached only by going round: 12 - 2.
        assert_eq!(light_at(&maps[1], 20, 20), 10);
        // The single-level map is unchanged by the second level.
        let alone = compute_light_map(
            crate::game::defs::Defs::builtin(),
            &lower,
            &power,
            &[],
            None,
        );
        assert_eq!(alone, maps[0]);
    }
}
