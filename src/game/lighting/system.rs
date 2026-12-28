//! [`LightState`]: keeps every level's light map current, recomputing a
//! grid only when something its light depends on changes.

use std::collections::BTreeMap;

use bevy_ecs::system::Local;
use bevy_ecs::world::World;

use super::carried;
use super::compute::{compute_with, glowing, LevelLight, Scratch};
use super::{LightMap, LightSource};
use crate::game::defs::Defs;
use crate::game::equipment::{EquipSlot, Equipment};
use crate::game::grid::{Grid, GridId, Grids};
use crate::game::read;
use crate::game::schedule::with_grids;
use crate::game::vertical::{openings, Through};
use crate::game::world::{Item, Position, TileMap};

/// Light system: sets every level's `light` each tick.
///
/// A grid's levels are lit together, since light crosses between them. A
/// grid is recomputed only when a level's tiles, powered list, light-giving
/// decorations or the player on it change, and only then are its levels'
/// light maps written. Between recomputes each level keeps the map last
/// written: nothing else writes `Level::light` (a loaded game starts a
/// fresh `LightState`, which recomputes every grid).
pub struct LightState {
    caches: BTreeMap<GridId, LightCache>,
    /// Number of times a grid's light has been (re)computed. For testing
    /// the recompute-on-change behaviour.
    recompute_count: usize,
    scratch: Scratch,
}

/// The inputs of one grid's last light computation. Its result lives in
/// the grid's levels.
struct LightCache {
    inputs: Vec<LevelInputs>,
    /// Each level's `built_generation`, which `ups` and `glows` follow from.
    built: Vec<u64>,
    /// The light of all that `inputs` holds.
    still: Vec<LightMap>,
    /// The lights people carry on each level, laid over it.
    carried: Vec<Vec<LightSource>>,
    /// Each level's light openings to the level above, lowest first. They
    /// follow from the tiles' kinds alone.
    ups: Vec<Vec<(u16, u16)>>,
    /// The tiles of each level that glow, which follow from the tiles too.
    glows: Vec<Vec<(u16, u16)>>,
}

/// The decorations on a level that give off light, and their kinds.
type Shining = Vec<(Position, u16)>;

/// What one level's light depends on, but for the lights people carry. The openings between levels follow
/// from the tiles, so the generations cover them.
#[derive(PartialEq, Eq)]
struct LevelInputs {
    generation: u64,
    powered: Vec<(u16, u16)>,
    /// Powered wall fixtures.
    powered_fixtures: Vec<(u16, u16, crate::game::world::Heading)>,
    /// Decorations that give off light.
    shining: Shining,
}

impl LightState {
    pub fn new() -> Self {
        Self {
            caches: BTreeMap::new(),
            recompute_count: 0,
            scratch: Scratch::default(),
        }
    }
}

impl Default for LightState {
    fn default() -> Self {
        Self::new()
    }
}

/// Each level's light openings to the level above, lowest first.
fn light_openings(grid: &Grid, defs: &Defs) -> Vec<Vec<(u16, u16)>> {
    grid.levels
        .zs()
        .map(|z| openings(grid, defs, z, Through::Light))
        .collect()
}

/// The lamps people wear on their heads (`lamp` in `items.ron`), and where,
/// in order of place.
fn worn_lamps(world: &World, defs: &Defs) -> Vec<(Position, u8)> {
    let lamp = |worn: &Equipment| {
        let kind = world.get::<Item>(worn.get(EquipSlot::Head)?)?.item_type_id;
        defs.item(kind).map(|d| d.lamp).filter(|&light| light > 0)
    };
    let mut lamps: Vec<(Position, u8)> = read::with_both::<Equipment, Position>(world)
        .filter_map(|(_, worn, &at)| Some((at, lamp(worn)?)))
        .collect();
    lamps.sort_unstable_by_key(|&(p, light)| (p.grid, p.z, p.y, p.x, light));
    lamps
}

/// Every level of `grid`, lowest first, as its light is worked out: through
/// `ups` ([`light_openings`]), with what `glows` on it and what `shining`
/// decorations stand there, and nobody on it.
fn unpeopled<'a>(
    grid: &'a Grid,
    defs: &'a Defs,
    shining: &'a [LevelInputs],
    [ups, glows]: [&'a [Vec<(u16, u16)>]; 2],
) -> Vec<LevelLight<'a>> {
    grid.levels
        .iter()
        .enumerate()
        .map(|(i, (_, level))| LevelLight {
            defs,
            tile_map: &level.tile_map,
            power: &level.power,
            decorations: &shining[i].shining,
            player: None,
            lamps: &[],
            up: &ups[i],
            glows: &glows[i],
        })
        .collect()
}

impl LightState {
    /// One tick's update, keeping the caches for the next.
    pub(crate) fn run(&mut self, world: &mut bevy_ecs::world::World, grids: &mut Grids) {
        let all_decorations = crate::game::systems::decorations(world);
        let player = world
            .get_resource::<crate::game::engine::PossessedActor>()
            .and_then(|dp| dp.0)
            .and_then(|e| world.get::<Position>(e).copied());
        let defs: &Defs = match world.get_resource::<Defs>() {
            Some(defs) => defs,
            None => Defs::builtin(),
        };

        // Every tile of an object's footprint gives off its light. Only
        // those that shine are looked at each tick: the rest matter once
        // the light is worked out again.
        let tiles = |(p, kind): (Position, u16)| {
            let tiles = crate::game::objects::footprint(defs, kind, p);
            tiles.into_iter().map(move |t| (t, kind))
        };
        let shines = |d: &(Position, u16)| defs.decoration_light(d.1) > 0;
        let all_shining: Vec<(Position, u16)> = all_decorations
            .iter()
            .copied()
            .filter(shines)
            .flat_map(tiles)
            .collect();
        let all_lamps = worn_lamps(world, defs);
        for grid in grids.iter_mut() {
            let id = grid.id;
            let on_level = |all: &[(Position, u16)], z: i16| -> Vec<(Position, u16)> {
                let here = all.iter().filter(|(p, _)| p.grid == id && p.z == z);
                here.copied().collect()
            };
            // The player lights the level they stand on (and through it,
            // the levels it opens onto), as do lamps people wear.
            let carried: Vec<Vec<LightSource>> = grid
                .levels
                .zs()
                .map(|z| {
                    let here = |p: &Position| p.grid == id && p.z == z;
                    let lamps = all_lamps.iter().filter(|(p, _)| here(p));
                    let lamps: Vec<(Position, u8)> = lamps.copied().collect();
                    carried::sources(&lamps, player.filter(here))
                })
                .collect();
            let shining: Vec<Shining> = (grid.levels.zs())
                .map(|z| on_level(&all_shining, z))
                .collect();
            // Compared in place: the powered lists are cloned only when the
            // light is computed again.
            let same = |c: &LightCache| {
                c.inputs.len() == shining.len()
                    && c.inputs.iter().zip(grid.levels.iter()).zip(&shining).all(
                        |((cached, (_, level)), shining)| {
                            cached.generation == level.tile_map.generation()
                                && cached.powered == level.power.powered
                                && cached.powered_fixtures == level.power.powered_fixtures
                                && cached.shining == *shining
                        },
                    )
            };
            let last = self.caches.remove(&id);
            let cache = match last {
                Some(c) if same(&c) && c.carried == carried => {
                    self.caches.insert(id, c);
                    continue;
                }
                Some(c) if same(&c) => LightCache { carried, ..c },
                last => relight(grid, defs, last, (shining, carried), &mut self.scratch),
            };
            self.recompute_count += 1;
            let levels = unpeopled(grid, defs, &cache.inputs, [&cache.ups, &cache.glows]);
            let lights = carried::over(&levels, &cache.still, &cache.carried, &mut self.scratch);
            for ((_, level), light) in grid.levels.iter_mut().zip(lights) {
                level.light = light;
            }
            self.caches.insert(id, cache);
        }
    }
}

/// Work out the light of `grid` with nobody on it, whose `shining`
/// decorations and lights `carried` are those of each level. Openings and
/// what glows are taken from the `last` time while nothing was built.
fn relight(
    grid: &Grid,
    defs: &Defs,
    last: Option<LightCache>,
    (shining, carried): (Vec<Shining>, Vec<Vec<LightSource>>),
    scratch: &mut Scratch,
) -> LightCache {
    let maps = || grid.levels.iter().map(|(_, l)| &l.tile_map);
    let built: Vec<u64> = maps().map(TileMap::built_generation).collect();
    let (ups, glows) = match last {
        Some(c) if c.built == built => (c.ups, c.glows),
        _ => (
            light_openings(grid, defs),
            maps().map(|map| glowing(defs, map)).collect(),
        ),
    };
    let levels = grid.levels.iter().zip(shining);
    let inputs: Vec<LevelInputs> = levels
        .map(|((_, level), shining)| LevelInputs {
            generation: level.tile_map.generation(),
            powered: level.power.powered.clone(),
            powered_fixtures: level.power.powered_fixtures.clone(),
            shining,
        })
        .collect();
    let still = compute_with(&unpeopled(grid, defs, &inputs, [&ups, &glows]), scratch);
    LightCache {
        inputs,
        built,
        still,
        carried,
        ups,
        glows,
    }
}

/// The light system: `LightState::run` each tick, each grid's light
/// cached between ticks.
pub fn light_system(world: &mut bevy_ecs::world::World, mut state: Local<LightState>) {
    with_grids(world, |world, grids| state.run(world, grids));
}

#[cfg(test)]
mod tests {
    use super::super::Light;
    use super::*;
    use crate::game::engine::PossessedActor;
    use crate::game::grid::GridTransform;
    use crate::game::world::{Decoration, TileKind, TileMap};

    fn empty_map() -> TileMap {
        TileMap::filled(40, 40, TileKind::Floor)
    }

    fn light_at(lm: &LightMap, x: u16, y: u16) -> u8 {
        lm.light(x, y).level
    }

    /// One grid over `tile_map` with `powered` as its powered list.
    fn one_grid(tile_map: TileMap, powered: Vec<(u16, u16)>) -> Grids {
        let mut grids = Grids::new();
        let id = grids.spawn_grid(tile_map, GridTransform::IDENTITY, true);
        grids
            .get_mut(id)
            .unwrap()
            .level_mut(0)
            .unwrap()
            .power
            .powered = powered;
        grids
    }

    #[test]
    fn recompute_count_stable_when_nothing_changes() {
        let mut tile_map = empty_map();
        let _ = tile_map.set_tile(20, 20, TileKind::Lamp);
        let mut grids = one_grid(tile_map, vec![(20, 20)]);
        let mut world = World::new();
        let mut sys = LightState::new();
        sys.run(&mut world, &mut grids);
        assert_eq!(sys.recompute_count, 1, "first run computes");
        for _ in 0..10 {
            sys.run(&mut world, &mut grids);
        }
        assert_eq!(
            sys.recompute_count, 1,
            "no recompute when nothing changes across 10 ticks"
        );
        assert_eq!(
            light_at(&grids.primary().level(0).unwrap().light, 20, 20),
            Light::MAX_LIGHT
        );
    }

    #[test]
    fn recompute_count_changes_on_tile_change() {
        let mut grids = one_grid(empty_map(), Vec::new());
        let mut world = World::new();
        let mut sys = LightState::new();
        sys.run(&mut world, &mut grids);
        let after_first = sys.recompute_count;
        // Changing a tile bumps the generation, forcing a recompute.
        let _ = grids
            .primary_mut()
            .level_mut(0)
            .unwrap()
            .tile_map
            .set_subfloor(5, 5, true);
        sys.run(&mut world, &mut grids);
        assert_eq!(
            sys.recompute_count,
            after_first + 1,
            "exactly one recompute after a tile change"
        );
    }

    #[test]
    fn recompute_count_changes_on_player_move() {
        let mut grids = one_grid(empty_map(), Vec::new());
        let mut world = World::new();
        let player = world.spawn(Position::primary(20, 20)).id();
        world.insert_resource(PossessedActor(Some(player)));
        let mut sys = LightState::new();
        sys.run(&mut world, &mut grids);
        let after_first = sys.recompute_count;
        // Moving the player changes the light source position.
        if let Some(mut p) = world.get_mut::<Position>(player) {
            *p = Position::primary(25, 25);
        }
        sys.run(&mut world, &mut grids);
        assert_eq!(
            sys.recompute_count,
            after_first + 1,
            "exactly one recompute after the player moves"
        );
    }

    #[test]
    fn each_grid_is_lit_by_its_own_sources_only() {
        let mut grids = one_grid(empty_map(), Vec::new());
        let other = grids.spawn_grid(empty_map(), GridTransform::IDENTITY, false);
        let mut world = World::new();
        // The player and a reactor stand on the second grid.
        let player = world.spawn(Position::new(other, 10, 10, 0)).id();
        world.insert_resource(PossessedActor(Some(player)));
        world.spawn((Position::new(other, 30, 30, 0), Decoration { kind: 1 }));
        let mut sys = LightState::new();
        sys.run(&mut world, &mut grids);
        assert_eq!(
            light_at(&grids.get(other).unwrap().level(0).unwrap().light, 10, 10),
            5
        );
        assert_eq!(
            light_at(&grids.get(other).unwrap().level(0).unwrap().light, 30, 30),
            10
        );
        assert_eq!(
            light_at(&grids.primary().level(0).unwrap().light, 10, 10),
            0
        );
        assert_eq!(
            light_at(&grids.primary().level(0).unwrap().light, 30, 30),
            0
        );

        // Moving the player recomputes only the grid they are on.
        let before = sys.recompute_count;
        world.get_mut::<Position>(player).unwrap().x = 11;
        sys.run(&mut world, &mut grids);
        assert_eq!(sys.recompute_count, before + 1);
    }

    #[test]
    fn a_lamp_lights_the_level_above_through_the_demo_hole() {
        use crate::game::demo_levels::UPPER_DECK_HOLE;
        let mut engine = crate::game::engine::GameEngine::new_demo_scene();
        let (hx, hy) = UPPER_DECK_HOLE.min;
        // A powered lamp on level 0 right under the hole.
        let base = engine.grids_mut().primary_mut().level_mut(0).unwrap();
        base.tile_map.set_tile(hx, hy, TileKind::Lamp).unwrap();
        let mut sys = LightState::new();
        engine
            .grids_mut()
            .primary_mut()
            .level_mut(0)
            .unwrap()
            .power
            .powered = vec![(hx, hy)];
        with_grids(&mut engine.ecs, |world, grids| sys.run(world, grids));
        let upper = &engine.grids().primary().level(1).unwrap().light;
        assert_eq!(light_at(upper, hx, hy), Light::MAX_LIGHT - 1);
        // A floor elsewhere on the deck lets nothing through: lit only by
        // spreading across the deck from the hole.
        assert_eq!(light_at(upper, hx, hy + 3), Light::MAX_LIGHT - 4);
    }

    #[test]
    fn a_grid_added_later_is_lit_and_keeps_its_light_between_recomputes() {
        let mut engine = crate::game::engine::GameEngine::new_demo_scene();
        engine.tick();
        // A new ship with a reactor (which gives light) on it.
        let ship =
            engine
                .grids_mut()
                .spawn_grid(empty_map(), GridTransform::at_tile(400, 400, 0), false);
        engine.spawn_with_id((Position::new(ship, 10, 10, 0), Decoration { kind: 1 }));
        engine.tick();
        let lit = engine
            .grids()
            .get(ship)
            .unwrap()
            .level(0)
            .unwrap()
            .light
            .clone();
        assert!(light_at(&lit, 10, 10) > 0, "the new grid is lit");
        // Nothing on it changes: its light is left as it was.
        for _ in 0..3 {
            engine.tick();
        }
        assert_eq!(
            engine.grids().get(ship).unwrap().level(0).unwrap().light,
            lit
        );
    }
}
