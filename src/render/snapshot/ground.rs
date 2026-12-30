//! What of a snapshot comes from the tiles alone: their kinds and states,
//! how far down they let the view through, paint, coats, cables, ladders. Tiles
//! change on few ticks, so [`GroundCache`] keeps it all for a grid until
//! one does, with the light on them until that is worked out again; what
//! changes all the time (air, power, people) is read each tick in [`super::build`].

use std::collections::BTreeMap;
use std::sync::Arc;

use super::build::see_depths;
use super::{coats, paint, veins, Cells, LadderLook, LaidView, TileCoat, TilePaint};
use crate::game::defs::Defs;
use crate::game::lighting::Light;
use crate::game::vertical::ladder_ends;
use crate::game::world::{Heading, Position, TileKind, TileMap, TileShape, TileState};
use crate::game::{Grid, GridId};

/// The ground of the grids in the last snapshot. Good while the same game
/// goes on: start afresh when it may be another, or was changed between
/// ticks.
#[derive(Debug, Default)]
pub(super) struct GroundCache {
    grids: Vec<GridGround>,
}

impl GroundCache {
    /// The ground of `grid` seen from its level `z`, worked out again if a
    /// tile of it changed.
    pub fn of(&mut self, defs: &Defs, grid: &Grid, z: i16) -> &mut GridGround {
        let known = self.grids.iter().position(|g| g.id == grid.id);
        let i = match known {
            Some(i) if self.grids[i].is_of(defs, grid, z) => {
                self.grids[i].follow_states(grid);
                i
            }
            Some(i) => {
                self.grids[i] = GridGround::new(defs, grid, z);
                i
            }
            None => {
                self.grids.push(GridGround::new(defs, grid, z));
                self.grids.len() - 1
            }
        };
        &mut self.grids[i]
    }

    /// Forget the grids that are no longer in sight.
    pub fn keep(&mut self, seen: impl Fn(GridId) -> bool) {
        self.grids.retain(|g| seen(g.id));
    }
}

/// One grid's ground as seen from one of its levels.
#[derive(Debug)]
pub(super) struct GridGround {
    id: GridId,
    z: i16,
    /// The state of each level's tiles this was made from, lowest first.
    made_from: Vec<TilesSeen>,
    /// [`see_depths`].
    pub see_depth: Cells<u8>,
    pub roofs: Cells<bool>,
    /// Each level drawn, with how far down it is. Seen from above the
    /// grid, its highest level comes first, at 0, with
    /// [`Shown::NOTHING`]: it only gives the empty space there its size.
    levels: Vec<(u8, LevelGround)>,
}

/// Which level of a grid it was, and the state of its tiles. Damage is not
/// counted as a change of the map ([`TileMap::generation`]), so it is kept
/// itself: few tiles have any.
#[derive(Debug, PartialEq, Eq)]
struct TilesSeen {
    z: i16,
    /// [`TileMap::built_generation`]: a tile's state alone, a door opening,
    /// is taken over by [`GridGround::follow_states`].
    built: u64,
    generation: u64,
    damage: BTreeMap<(u16, u16), u32>,
    /// Nor is what grows in its trays.
    growing: coats::Growing,
}

impl GridGround {
    fn new(defs: &Defs, grid: &Grid, z: i16) -> Self {
        let (see_depth, roofs) = see_depths(grid, defs, z);
        let deepest = see_depth.iter().copied().max().unwrap_or(0);
        let top = match grid.levels.contains(z) {
            true => LevelGround::new(defs, grid, z, None),
            false => LevelGround::new(defs, grid, grid.levels.highest(), Some(Shown::NOTHING)),
        };
        let below = (1..=deepest)
            .filter(|&depth| grid.levels.contains(z - i16::from(depth)))
            .map(|depth| {
                let shown = Shown {
                    see_depth: &see_depth,
                    depth,
                };
                let level = z - i16::from(depth);
                (depth, LevelGround::new(defs, grid, level, Some(shown)))
            });
        Self {
            id: grid.id,
            z,
            levels: std::iter::once((0, top)).chain(below).collect(),
            made_from: grid
                .levels
                .iter()
                .map(|(z, l)| TilesSeen {
                    z,
                    built: l.tile_map.built_generation(),
                    generation: l.tile_map.generation(),
                    damage: l.tile_map.damaged().clone(),
                    growing: coats::growing(defs, l),
                })
                .collect(),
            see_depth: see_depth.into(),
            roofs: roofs.into(),
        }
    }

    /// Whether this is still the ground of `grid` seen from `z`, but for
    /// its tiles' states.
    fn is_of(&self, defs: &Defs, grid: &Grid, z: i16) -> bool {
        let same = |(seen, (z, level)): (&TilesSeen, (i16, &crate::game::level::Level))| {
            let map = &level.tile_map;
            (seen.z, seen.built) == (z, map.built_generation())
                && seen.damage == *map.damaged()
                && seen.growing == coats::growing(defs, level)
        };
        self.z == z
            && self.made_from.len() == grid.levels.iter().count()
            && self.made_from.iter().zip(grid.levels.iter()).all(same)
    }

    /// Take over the states of the tiles of `grid`, of which nothing else
    /// changed ([`Self::is_of`]), and what follows from them.
    fn follow_states(&mut self, grid: &Grid) {
        for (seen, (_, level)) in self.made_from.iter_mut().zip(grid.levels.iter()) {
            let now = level.tile_map.generation();
            if std::mem::replace(&mut seen.generation, now) == now {
                continue;
            }
            for (depth, ground) in self.levels.iter_mut().filter(|(_, g)| g.z == seen.z) {
                let shown = match *depth {
                    0 => (!grid.levels.contains(self.z)).then_some(Shown::NOTHING),
                    depth => Some(Shown {
                        see_depth: &self.see_depth,
                        depth,
                    }),
                };
                ground.states = shown_states(&level.tile_map, shown);
                ground.airy = super::air::airy(&level.tile_map);
            }
        }
    }

    /// Each level drawn, the top first, with its depth.
    pub fn levels(&mut self) -> impl Iterator<Item = (u8, &mut LevelGround)> {
        self.levels.iter_mut().map(|(depth, level)| (*depth, level))
    }
}

/// Which tiles of a level below are seen: those whose `see_depth` reaches
/// `depth`.
#[derive(Clone, Copy)]
pub(super) struct Shown<'a> {
    pub see_depth: &'a [u8],
    pub depth: u8,
}

impl Shown<'_> {
    /// No tile is seen.
    pub const NOTHING: Self = Shown {
        see_depth: &[],
        depth: 1,
    };

    /// Whether tile `idx` is seen.
    pub fn at(&self, idx: usize) -> bool {
        self.see_depth.get(idx).is_some_and(|&d| d >= self.depth)
    }
}

/// One level's ground. A tile not shown keeps its kind (cable and ledge
/// masks read neighbours) but no state or ladder look.
#[derive(Debug)]
pub(super) struct LevelGround {
    z: i16,
    pub tiles: Cells<TileKind>,
    pub states: Cells<Option<TileState>>,
    pub headings: Cells<Heading>,
    pub shapes: Cells<Option<TileShape>>,
    pub coats: Cells<TileCoat>,
    pub paint: Cells<TilePaint>,
    /// What is laid, with no site open on it.
    pub laid: LaidView,
    pub ladders: BTreeMap<(u32, u32), LadderLook>,
    /// Every tile that holds air, shown or not, row-major.
    pub airy: Vec<u32>,
    /// The tiles whose kind gives light, by `(x, y)`.
    pub lamps: Vec<(u16, u16)>,
    /// The tiles whose kind is switched on and off, by `(x, y)`.
    pub switched: Vec<(u16, u16)>,
    /// The laser turrets shown, row-major.
    #[cfg(feature = "graphics")]
    pub turrets: Vec<usize>,
    /// The light last seen here, and the level of it on each tile shown.
    light: Option<(Arc<Vec<Light>>, Cells<u8>)>,
}

impl LevelGround {
    fn new(defs: &Defs, grid: &Grid, z: i16, shown: Option<Shown>) -> Self {
        let level = grid.level(z).expect("the level exists");
        let map = &level.tile_map;
        let mut coats = veins::vein_coats(defs, map);
        coats.extend(coats::tile_coats(defs, map));
        coats.extend(coats::crop_coats(defs, &coats::growing(defs, level)));
        let (kinds, _) = map.cells();
        let is_shown = |idx: usize| shown.is_none_or(|s| s.at(idx));
        let width = usize::from(map.width());
        let place = |idx: usize| ((idx % width) as u16, (idx / width) as u16);
        let mut ladders = BTreeMap::new();
        for (idx, _) in kinds
            .iter()
            .enumerate()
            .filter(|&(idx, &kind)| kind == TileKind::Ladder && is_shown(idx))
        {
            let (x, y) = place(idx);
            let (up, down) = ladder_ends(grid, Position::new(grid.id, x, y, z));
            let look = LadderLook::from_ends(up, down);
            if look != LadderLook::default() {
                ladders.insert((u32::from(x), u32::from(y)), look);
            }
        }
        // Every tile of a kind `is` holds for, by `(x, y)`.
        let of_kinds = |is: &dyn Fn(TileKind) -> bool| {
            let is = TileKind::ALL.map(is);
            let all = kinds.iter().enumerate();
            let mut found: Vec<_> = all
                .filter(|&(_, &kind)| is[kind as usize])
                .map(|(idx, _)| place(idx))
                .collect();
            found.sort_unstable();
            found
        };
        Self {
            z,
            tiles: shown_tiles(grid, kinds, z).into(),
            states: shown_states(map, shown),
            headings: drawn_headings(defs, map).into(),
            shapes: drawn_shapes(map).into(),
            coats: coats.into(),
            paint: paint::tile_paint(defs, map).into(),
            laid: LaidView::of(map, std::iter::empty()),
            ladders,
            airy: super::air::airy(map),
            lamps: of_kinds(&|kind| kind != TileKind::Space && defs.tile(kind).light > 0),
            switched: of_kinds(&|kind| kind.is_switched() && kind != TileKind::SignalSwitch),
            #[cfg(feature = "graphics")]
            turrets: (0..kinds.len())
                .filter(|&idx| kinds[idx] == TileKind::LaserTurret && is_shown(idx))
                .collect(),
            light: None,
        }
    }

    /// The level of `light`, the level's, on each tile, 0 where it is not
    /// shown (`shown` as this ground was made with).
    pub fn light(&mut self, light: &Arc<Vec<Light>>, shown: Option<Shown>) -> Cells<u8> {
        if let Some((of, levels)) = &self.light {
            if Arc::ptr_eq(of, light) {
                return levels.clone();
            }
        }
        let is_shown = |idx: usize| shown.is_none_or(|s| s.at(idx));
        let lights = light.iter().enumerate();
        let levels: Cells<u8> = lights
            .map(|(idx, l)| if is_shown(idx) { l.level } else { 0 })
            .collect();
        self.light = Some((Arc::clone(light), levels.clone()));
        levels
    }
}

/// The state of each tile of `map` that is `shown`, row-major.
fn shown_states(map: &TileMap, shown: Option<Shown>) -> Cells<Option<TileState>> {
    let states = map.cells().1.iter().enumerate();
    states
        .map(|(idx, state)| state.filter(|_| shown.is_none_or(|s| s.at(idx))))
        .collect()
}

/// Level `z`'s tiles (`kinds`, row-major) as they are drawn: each through
/// [`crate::game::sight::shown_as`] with the same tile of the level
/// beneath, so a hole onto Space shows as Space.
fn shown_tiles(grid: &Grid, kinds: &[TileKind], z: i16) -> Vec<TileKind> {
    let below = z
        .checked_sub(1)
        .and_then(|bz| grid.level(bz))
        .map(|l| l.tile_map.cells().0);
    match below {
        Some(below) => kinds
            .iter()
            .zip(below)
            .map(|(&kind, &b)| crate::game::sight::shown_as(kind, Some(b)))
            .collect(),
        None => kinds.to_vec(),
    }
}

/// The row-major heading list for [`RenderSnapshot::headings`]: the stored
/// heading of each tile whose kind is drawn per heading, `Heading::S`
/// everywhere else. Empty when no such tile is turned, which is the usual
/// case, so most grids cost nothing here.
fn drawn_headings(defs: &Defs, tile_map: &TileMap) -> Vec<Heading> {
    let drawn = |&(&(x, y), _): &(&(u16, u16), &Heading)| {
        tile_map
            .tile(x, y)
            .is_some_and(|kind| defs.tile(kind).heading.sprite_per_heading)
    };
    if !tile_map.headings().iter().any(|e| drawn(&e)) {
        return Vec::new();
    }
    let width = tile_map.width() as usize;
    let mut headings = vec![Heading::S; width * tile_map.height() as usize];
    for (&(x, y), &heading) in tile_map.headings().iter().filter(drawn) {
        headings[y as usize * width + x as usize] = heading;
    }
    headings
}

/// The row-major list of shapes for [`RenderSnapshot::shapes`], empty when
/// `map` has none.
fn drawn_shapes(map: &TileMap) -> Vec<Option<TileShape>> {
    if map.shapes().is_empty() {
        return Vec::new();
    }
    let width = usize::from(map.width());
    let mut shapes = vec![None; map.cells().0.len()];
    for (&(x, y), &shape) in map.shapes() {
        shapes[usize::from(y) * width + usize::from(x)] = Some(shape);
    }
    shapes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GameEngine;

    #[test]
    fn ground_is_kept_until_a_tile_changes_or_is_damaged() {
        let mut engine = GameEngine::new_demo_scene();
        let mut cache = GroundCache::default();
        let id = engine.view_grid().id;
        let coats = |cache: &mut GroundCache, engine: &GameEngine| {
            let ground = cache.of(engine.defs(), engine.view_grid(), 0);
            let (_, top) = ground.levels().next().unwrap();
            top.coats.clone()
        };
        let first = coats(&mut cache, &engine);
        assert!(first.same(&coats(&mut cache, &engine)), "kept");
        let map = &mut engine.base_level_mut().tile_map;
        let (tiles, _) = map.cells();
        let wall = tiles.iter().position(|&k| k == TileKind::Wall).unwrap();
        let width = usize::from(map.width());
        let (x, y) = ((wall % width) as u16, (wall / width) as u16);
        map.set_damage(x, y, 90).unwrap();
        let hit = coats(&mut cache, &engine);
        assert!(!first.same(&hit) && first != hit, "damage shows");
        let map = &mut engine.base_level_mut().tile_map;
        map.set_tile(x, y, TileKind::Floor).unwrap();
        assert!(!hit.same(&coats(&mut cache, &engine)), "a tile changed");
        cache.keep(|seen| seen != id);
        assert!(cache.grids.is_empty());
    }

    #[test]
    fn ground_after_a_door_opens_is_as_made_afresh() {
        let mut engine = GameEngine::new_demo_scene();
        let id = engine.view_grid().id;
        let zs: Vec<i16> = engine.view_grid().levels.zs().collect();
        // From each level and from above them all.
        let views: Vec<i16> = zs.iter().copied().chain([zs[zs.len() - 1] + 1]).collect();
        let mut caches: Vec<GroundCache> = views.iter().map(|_| GroundCache::default()).collect();
        let mut opened = 0;
        for &z in &zs {
            for (&z, cache) in views.iter().zip(&mut caches) {
                cache.of(engine.defs(), engine.view_grid(), z);
            }
            let level = engine
                .grids_mut()
                .get_mut(id)
                .unwrap()
                .level_mut(z)
                .unwrap();
            let map = &mut level.tile_map;
            for i in 0..map.cells().0.len() {
                let (x, y) = (i % usize::from(map.width()), i / usize::from(map.width()));
                opened += usize::from(map.open_closed_door(x as u16, y as u16));
            }
            for (&z, cache) in views.iter().zip(&mut caches) {
                let first = cache.grids[0].levels[0].1.tiles.clone();
                let kept = cache.of(engine.defs(), engine.view_grid(), z);
                assert!(first.same(&kept.levels[0].1.tiles), "not made again");
                let afresh = GridGround::new(engine.defs(), engine.view_grid(), z);
                assert_eq!(format!("{kept:?}"), format!("{afresh:?}"), "from {z}");
            }
        }
        assert!(opened > 3, "{opened}");
    }
}
