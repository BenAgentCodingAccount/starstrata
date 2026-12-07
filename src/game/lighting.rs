//! Lighting simulation: per-tile light levels, powered lamps, and flood-fill
//! spreading blocked like air.
//!
//! Pure simulation logic: no rendering, no delta time. Light is *derived*:
//! recomputed when something changes, never saved or hashed.
//!
//! See AGENTS.md Rule #1 and Rule #2.

use crate::game::engine::TickSystem;
use crate::game::grid::{GridId, Grids};
use crate::game::power::PowerStatus;
use crate::game::world::{Position, TileKind, TileMap, TileState};
use std::collections::VecDeque;

/// A light level.
///
/// Kept as a struct (not a bare `u8`) so colour can be added later without
/// changing callers. Nothing outside this module does arithmetic on `level`
/// directly; use [`Light::max`], [`Light::dimmed`] and [`Light::is_dark`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Light {
    pub level: u8,
}

impl Light {
    /// Maximum light level.
    pub const MAX_LIGHT: u8 = 15;

    /// Full brightness.
    pub fn max() -> Self {
        Self {
            level: Self::MAX_LIGHT,
        }
    }

    /// No light (fully dark).
    pub fn dimmed() -> Self {
        Self { level: 0 }
    }

    /// True when this tile receives no light.
    pub fn is_dark(&self) -> bool {
        self.level == 0
    }
}

/// A resource holding one [`Light`] per tile, row-major.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LightMap {
    width: u16,
    height: u16,
    /// One `Light` per tile, row-major (`y * width + x`).
    lights: Vec<Light>,
}

impl LightMap {
    /// Build an all-dark light map for the given dimensions.
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            lights: vec![Light::dimmed(); usize::from(width) * usize::from(height)],
        }
    }

    /// The light at `(x, y)`. Out of bounds is dark.
    pub fn light(&self, x: u16, y: u16) -> Light {
        if !self.in_bounds(x, y) {
            return Light::dimmed();
        }
        self.lights[self.index(x, y)]
    }

    fn in_bounds(&self, x: u16, y: u16) -> bool {
        x < self.width && y < self.height
    }

    fn index(&self, x: u16, y: u16) -> usize {
        usize::from(y) * usize::from(self.width) + usize::from(x)
    }
}

/// Whether a tile blocks light.
///
/// True for Wall, a closed Door and a sealed Airlock.
/// False for Space (light crosses a vacuum) and everything else.
///
/// Out of bounds counts as blocking so a flood fill never leaves the map.
pub fn blocks_light(tile_map: &TileMap, x: u16, y: u16) -> bool {
    if !tile_map.in_bounds(x, y) {
        return true;
    }
    match tile_map.tile(x, y) {
        Some(TileKind::Wall) => true,
        Some(TileKind::Door) => {
            matches!(tile_map.state(x, y), Some(TileState::Door { open: false }))
        }
        Some(TileKind::Airlock) => matches!(
            tile_map.state(x, y),
            Some(TileState::Airlock { sealed: true })
        ),
        _ => false,
    }
}

/// The reactor decoration kind.
const REACTOR_KIND: u16 = 1;

/// One side of the grid: (dy, dx), in a fixed order for deterministic BFS.
const NEIGHBORS: [(i16, i16); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)]; // N, E, S, W

/// Compute the [`LightMap`] for the given map state.
///
/// Sources:
/// * Lamp tile — level 15, when powered;
/// * Machine tile — level 6, when on and powered;
/// * Reactor (decoration kind 1) — level 10, always;
/// * Player — level 5, always.
///
/// A breadth-first flood from each source over the 4 side neighbours drops the
/// level by 1 per tile. A tile's light is the maximum over all sources. A
/// blocking tile is lit but does not pass light on.
pub fn compute_light_map(
    tile_map: &TileMap,
    power_status: &PowerStatus,
    decorations: &[(Position, u16)],
    player_pos: Option<Position>,
) -> LightMap {
    let width = tile_map.width();
    let height = tile_map.height();
    let size = usize::from(width) * usize::from(height);
    let mut lights = vec![0u8; size];

    // Collect sources in a fixed order: lamps (row-major), machines (row-major),
    // reactors (decorations order), then the player. The final value is the max
    // over all sources, so source order does not affect the result, but a fixed
    // order keeps the computation deterministic.
    let mut sources: Vec<(u16, u16, u8)> = Vec::new();

    // Lamps: row-major, only when powered.
    for y in 0..height {
        for x in 0..width {
            if tile_map.tile(x, y) != Some(TileKind::Lamp) {
                continue;
            }
            if !power_status.powered.contains(&(x, y)) {
                continue;
            }
            sources.push((x, y, Light::MAX_LIGHT));
        }
    }

    // Machines: row-major, only when on and powered.
    for y in 0..height {
        for x in 0..width {
            if tile_map.tile(x, y) != Some(TileKind::Machine) {
                continue;
            }
            let on = match tile_map.state(x, y) {
                Some(TileState::Machine { on }) => on,
                _ => true,
            };
            if !on {
                continue;
            }
            if !power_status.powered.contains(&(x, y)) {
                continue;
            }
            sources.push((x, y, 6));
        }
    }

    // Reactors: always, at their position.
    for (pos, kind) in decorations {
        if *kind != REACTOR_KIND {
            continue;
        }
        sources.push((pos.x, pos.y, 10));
    }

    // Player: always, at the player's position.
    if let Some(pos) = player_pos {
        sources.push((pos.x, pos.y, 5));
    }

    let size = lights.len();
    for (sx, sy, level) in sources {
        flood_fill(&mut lights, tile_map, width, size, sx, sy, level);
    }

    LightMap {
        width,
        height,
        lights: lights.into_iter().map(|level| Light { level }).collect(),
    }
}

/// Breadth-first flood from a single source, dropping the level by 1 per tile.
///
/// A blocking tile is lit but not propagated from. `level` reaches 0 at the
/// edge of the source's range and is not propagated beyond.
fn flood_fill(
    lights: &mut [u8],
    tile_map: &TileMap,
    width: u16,
    size: usize,
    sx: u16,
    sy: u16,
    level: u8,
) {
    let mut visited = vec![false; size];
    let mut queue: VecDeque<(u16, u16, u8)> = VecDeque::new();
    queue.push_back((sx, sy, level));

    while let Some((x, y, lvl)) = queue.pop_front() {
        if !tile_map.in_bounds(x, y) {
            continue;
        }
        let idx = usize::from(y) * usize::from(width) + usize::from(x);
        if idx >= size || visited[idx] {
            continue;
        }
        visited[idx] = true;
        if lvl > lights[idx] {
            lights[idx] = lvl;
        }
        if lvl == 0 || blocks_light(tile_map, x, y) {
            // Lit (if brighter), but do not pass light on.
            continue;
        }
        for (dy, dx) in NEIGHBORS {
            let nx = x as i32 + dx as i32;
            let ny = y as i32 + dy as i32;
            if nx < 0 || ny < 0 || nx >= tile_map.width() as i32 || ny >= tile_map.height() as i32 {
                continue;
            }
            queue.push_back((nx as u16, ny as u16, lvl - 1));
        }
    }
}

/// `LightSystem` caches each level's derived light map and recomputes a
/// level's map only when one of its inputs changes: the level's tile
/// generation, its powered list, its reactor positions, or the player's
/// position on it.
pub struct LightSystem {
    caches: std::collections::BTreeMap<(GridId, i16), LightCache>,
    /// Number of times a light map has been (re)computed, over all grids. For
    /// testing the recompute-on-change behaviour.
    recompute_count: usize,
}

/// The inputs and result of one level's last light computation.
struct LightCache {
    generation: u64,
    powered: Vec<(u16, u16)>,
    reactors: Vec<(Position, u16)>,
    player_pos: Option<Position>,
    light: LightMap,
}

impl LightSystem {
    pub fn new() -> Self {
        Self {
            caches: std::collections::BTreeMap::new(),
            recompute_count: 0,
        }
    }
}

impl Default for LightSystem {
    fn default() -> Self {
        Self::new()
    }
}

/// The reactor positions tracked for change detection (kind 1 decorations).
fn reactor_positions(decorations: &[(Position, u16)]) -> Vec<(Position, u16)> {
    decorations
        .iter()
        .filter(|(_, kind)| *kind == REACTOR_KIND)
        .copied()
        .collect()
}

impl TickSystem for LightSystem {
    fn run(
        &mut self,
        world: &mut bevy_ecs::world::World,
        grids: &mut Grids,
        _tick: u64,
        _input_buffer: &mut VecDeque<crate::game::world::PlayerCommand>,
    ) {
        let all_decorations = crate::game::systems::decorations(world);
        let player = world
            .get_resource::<crate::game::engine::DesignatedPlayer>()
            .and_then(|dp| dp.0)
            .and_then(|e| world.get::<Position>(e).copied());

        for grid in grids.iter_mut() {
            let id = grid.id;
            for (z, level) in grid.levels.iter_mut() {
                let decorations: Vec<(Position, u16)> = all_decorations
                    .iter()
                    .filter(|(p, _)| p.grid == id && p.z == z)
                    .copied()
                    .collect();
                let reactors = reactor_positions(&decorations);
                // The player lights only the level they stand on.
                let player_pos = player.filter(|p| p.grid == id && p.z == z);
                let generation = level.tile_map.generation();
                let powered = &level.power.powered;

                if let Some(c) = self.caches.get(&(id, z)) {
                    if c.generation == generation
                        && &c.powered == powered
                        && c.reactors == reactors
                        && c.player_pos == player_pos
                    {
                        level.light = c.light.clone();
                        continue;
                    }
                }
                self.recompute_count += 1;
                let light =
                    compute_light_map(&level.tile_map, &level.power, &decorations, player_pos);
                level.light = light.clone();
                self.caches.insert(
                    (id, z),
                    LightCache {
                        generation,
                        powered: powered.clone(),
                        reactors,
                        player_pos,
                        light,
                    },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::engine::DesignatedPlayer;
    use crate::game::grid::GridTransform;
    use crate::game::world::{Decoration, TileMap, TileState};
    use bevy_ecs::world::World;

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
        let lm = compute_light_map(&tile_map, &power_status, &decorations, None);
        assert!(lm.light(20, 20).is_dark());
        assert!(lm.light(0, 0).is_dark());
    }

    #[test]
    fn out_of_bounds_is_dark() {
        let tile_map = empty_map();
        let lm = compute_light_map(&tile_map, &PowerStatus::new(), &Vec::new(), None);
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
        };
        let lm = compute_light_map(&tile_map, &power_status, &Vec::new(), None);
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
        };
        let lm = compute_light_map(&tile_map, &power_status, &Vec::new(), None);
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
        };
        let lm = compute_light_map(&tile_map, &power_status, &Vec::new(), None);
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
        };
        let lm = compute_light_map(&tile_map, &power_status, &Vec::new(), None);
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
        };
        let lm = compute_light_map(&tile_map, &power_status, &Vec::new(), None);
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
        };
        let lm = compute_light_map(&tile_map, &power_status, &Vec::new(), None);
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
        };
        let lm = compute_light_map(&tile_map, &power_status, &Vec::new(), None);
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
            &tile_map,
            &PowerStatus::new(),
            &[(Position::primary(20, 20), 1)],
            None,
        );
        assert_eq!(light_at(&lm, 20, 20), 10);
        assert_eq!(light_at(&lm, 21, 20), 9);
    }

    #[test]
    fn player_gives_level_5_and_moves() {
        let tile_map = empty_map();
        let lm = compute_light_map(
            &tile_map,
            &PowerStatus::new(),
            &Vec::new(),
            Some(Position::primary(20, 20)),
        );
        assert_eq!(light_at(&lm, 20, 20), 5);
        let lm2 = compute_light_map(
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
        };
        let lm = compute_light_map(&tile_map, &power_status, &Vec::new(), None);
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
        };
        let lm = compute_light_map(&tile_map, &power_status, &Vec::new(), None);
        assert_eq!(light_at(&lm, 20, 20), 6);
        // Switching it off removes its light.
        let _ = tile_map.set_state(20, 20, TileState::Machine { on: false });
        let lm2 = compute_light_map(&tile_map, &power_status, &Vec::new(), None);
        assert!(lm2.light(20, 20).is_dark());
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
        let mut sys = LightSystem::new();
        sys.run(&mut world, &mut grids, 0, &mut VecDeque::new());
        assert_eq!(sys.recompute_count, 1, "first run computes");
        for _ in 0..10 {
            sys.run(&mut world, &mut grids, 0, &mut VecDeque::new());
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
        let mut sys = LightSystem::new();
        sys.run(&mut world, &mut grids, 0, &mut VecDeque::new());
        let after_first = sys.recompute_count;
        // Changing a tile bumps the generation, forcing a recompute.
        let _ = grids
            .primary_mut()
            .level_mut(0)
            .unwrap()
            .tile_map
            .set_subfloor(5, 5, true);
        sys.run(&mut world, &mut grids, 1, &mut VecDeque::new());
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
        world.insert_resource(DesignatedPlayer(Some(player)));
        let mut sys = LightSystem::new();
        sys.run(&mut world, &mut grids, 0, &mut VecDeque::new());
        let after_first = sys.recompute_count;
        // Moving the player changes the light source position.
        if let Some(mut p) = world.get_mut::<Position>(player) {
            *p = Position::primary(25, 25);
        }
        sys.run(&mut world, &mut grids, 1, &mut VecDeque::new());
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
        world.insert_resource(DesignatedPlayer(Some(player)));
        world.spawn((
            Position::new(other, 30, 30, 0),
            Decoration { kind: REACTOR_KIND },
        ));
        let mut sys = LightSystem::new();
        sys.run(&mut world, &mut grids, 0, &mut VecDeque::new());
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
        sys.run(&mut world, &mut grids, 1, &mut VecDeque::new());
        assert_eq!(sys.recompute_count, before + 1);
    }
}
