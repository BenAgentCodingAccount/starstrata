//! The game engine: a `bevy_ecs` world plus the grids, the command input
//! buffer and the tick schedule (AGENTS.md Rule #1, #2). Single-threaded and
//! deterministic.
//!
//! Each tick runs every system in `default_schedule` order and consumes at
//! most one queued `PlayerCommand`. No delta time, no rendering.
//!
//! Where the rest lives:
//! - `crate::game::schedule`: `TickSystem`, `SystemSchedule`, `default_schedule()`.
//! - `crate::game::systems`: the tick systems, one file per area.
//! - `crate::game::persistence`: `sim_state()`, `from_sim_state()`, `canonical_hash()`.
//!
//! The schedule and system types are re-exported here so older
//! `crate::game::engine::...` paths keep working.

use std::collections::VecDeque;

use bevy_ecs::entity::Entity;
use bevy_ecs::system::Resource;
use bevy_ecs::world::World;

use super::demo_scene::setup_demo_scene;
use super::test_room::setup_test_room;
use crate::game::atmosphere::Atmosphere;
use crate::game::construction::{ConstructionSite, SiteAction, SITE_WORK_TICKS};
use crate::game::grid::{Grid, GridId, GridTransform, Grids};
use crate::game::level::{Level, Levels};
use crate::game::lighting::LightMap;
use crate::game::power::PowerStatus;
use crate::game::rng::SimRng;
use crate::game::schedule::default_schedule;
pub use crate::game::schedule::{RunCondition, SystemConfig, SystemSchedule, TickSystem};
pub use crate::game::systems::{
    AtmosphereSystem, BoardSystem, CancelSiteSystem, CrewMoveSystem, CrewPlanSystem, DockSystem,
    FaceSystem, InteractSystem, ItemSystem, MovementSystem, Notice, PlaceSiteSystem, PowerSystem,
    WorkSystem,
};
use crate::game::world::{
    Decoration, Heading, Item, ItemContainer, MoveIntent, Path, PlayerCommand, Position, TileKind,
    TileMap, WorkingOn,
};

/// Sprite IDs for entity types, matching the registration order in
/// `src/main.rs::load_graphics_assets` and `SpriteRenderer::register_default_sprites`
/// (player=2, crew=3, item=4, reactor=5, wrench=6, ration=7, battery=8,
/// engineer=9, quartermaster=10).
///
/// Tiles are no longer drawn as entity sprites: they use [`TileVisual`]
/// sprites loaded by [`crate::render::graphics::tilemap_renderer::TilemapRenderer::load_tile_sprites`].
pub const PLAYER_SPRITE: u32 = 2;

pub const CREW_SPRITE: u32 = 3;

pub const ITEM_SPRITE: u32 = 4;

pub const REACTOR_SPRITE: u32 = 5;

pub const WRENCH_SPRITE: u32 = 6;

pub const RATION_SPRITE: u32 = 7;

pub const BATTERY_SPRITE: u32 = 8;

pub const ENGINEER_SPRITE: u32 = 9;

pub const QUARTERMASTER_SPRITE: u32 = 10;

/// Sprite IDs for the construction materials added in #121, following the
/// existing item sprite ids (wrench=6, ration=7, battery=8).
pub const STEEL_SHEET_SPRITE: u32 = 11;

pub const CABLE_COIL_SPRITE: u32 = 12;

pub const MACHINE_PARTS_SPRITE: u32 = 13;

/// Returns the sprite ID for an item of the given type.
/// Wrench (1), ration (2) and battery (3) get dedicated sprites; anything
/// else falls back to the generic `ITEM_SPRITE`.
pub fn item_sprite(item_type_id: u16) -> u32 {
    match item_type_id {
        1 => WRENCH_SPRITE,
        2 => RATION_SPRITE,
        3 => BATTERY_SPRITE,
        4 => STEEL_SHEET_SPRITE,
        5 => CABLE_COIL_SPRITE,
        6 => MACHINE_PARTS_SPRITE,
        _ => ITEM_SPRITE,
    }
}

/// Resource holding the entity designated as the player for movement.
/// Written by `GameEngine::set_player()`, read by `MovementSystem`.
/// This avoids querying for the `Player` marker component, which could
/// match multiple entities (only one should move per tick).
#[derive(Resource, Default, Debug)]
pub struct DesignatedPlayer(pub Option<Entity>);

/// Resource tracking the next PersistId to assign.
/// Starts at 1 and increments on each spawn.
#[derive(Resource, Default, Debug)]
pub struct NextPersistId(pub u64);

/// Wraps a `bevy_ecs` world plus the grids (stations and ships) and the
/// command input buffer. Single-threaded; all state changes happen inside
/// `tick`.
pub struct GameEngine {
    /// Every grid: tiles, atmosphere, light and power. Today only the primary
    /// grid exists.
    pub grids: Grids,
    /// `bevy_ecs` world holding entities/components (`Position`, ...).
    pub ecs: World,
    /// Buffered commands, resolved FIFO: exactly one consumed per tick.
    pub(super) input_buffer: VecDeque<PlayerCommand>,
    /// Player entity whose `Position` movement intents mutate.
    pub(super) player: Option<Entity>,
    pub(super) tick_count: u64,
    /// Fixed-order system schedule.
    pub(super) schedule: SystemSchedule,
    /// Debug flag for optional logging.
    pub(super) debug: bool,
}

/// Maximum number of commands that may be queued in `input_buffer`.
/// Prevents unbounded memory growth from a fast input source
/// outpacing the fixed tick rate.
const MAX_QUEUED_INTENTS: usize = 1000;

impl GameEngine {
    pub fn new(tile_map: TileMap) -> Self {
        Self::new_with_defs(tile_map, crate::game::defs::Defs::builtin().clone())
    }

    /// [`GameEngine::new`] with the given definitions instead of the
    /// built-in ones (a new game reads them from `assets/defs/`). `levels`
    /// become the primary grid; a bare `TileMap` is one level.
    pub fn new_with_defs(levels: impl Into<Levels>, defs: crate::game::defs::Defs) -> Self {
        let schedule = default_schedule();

        let mut ecs = World::new();
        // The stats of every kind of thing, for this game.
        ecs.insert_resource(defs);
        // Insert the DesignatedPlayer resource (initially None)
        ecs.insert_resource(DesignatedPlayer(None));
        // Insert the NextPersistId resource starting at 1
        ecs.insert_resource(NextPersistId(1));
        // Insert the simulation RNG with a fixed seed so runs are deterministic
        ecs.insert_resource(SimRng::new(0x5EED_5EED_5EED_5EED));
        // The map becomes the primary grid, an anchored station. Its power
        // and light are derived, and computed straight away so they are
        // correct before the first tick.
        let mut grids = Grids::new();
        grids.spawn_grid(levels, GridTransform::IDENTITY, true);

        let mut engine = Self {
            grids,
            ecs,
            input_buffer: VecDeque::new(),
            player: None,
            tick_count: 0,
            schedule,
            debug: false,
        };
        engine.rebuild_power_status();
        engine.rebuild_light_map();
        engine
    }

    /// Set debug mode for optional logging.
    pub fn set_debug(&mut self, debug: bool) {
        self.debug = debug;
    }

    /// Construct a test engine with a 10x10 enclosed room and a player at the center.
    pub fn new_with_test_room() -> Self {
        let mut tile_map = TileMap::filled(
            TileMap::TEST_ROOM_WIDTH,
            TileMap::TEST_ROOM_HEIGHT,
            TileKind::Floor,
        );
        // Add border walls: x=0, x=width-1, y=0, y=height-1
        for x in 0..TileMap::TEST_ROOM_WIDTH {
            tile_map
                .set_tile(x, 0, TileKind::Wall)
                .expect("wall tile in bounds");
            tile_map
                .set_tile(x, TileMap::TEST_ROOM_HEIGHT - 1, TileKind::Wall)
                .expect("wall tile in bounds");
        }
        for y in 0..TileMap::TEST_ROOM_HEIGHT {
            tile_map
                .set_tile(0, y, TileKind::Wall)
                .expect("wall tile in bounds");
            tile_map
                .set_tile(TileMap::TEST_ROOM_WIDTH - 1, y, TileKind::Wall)
                .expect("wall tile in bounds");
        }
        let mut engine = GameEngine::new(tile_map);
        let player = setup_test_room(&mut engine.ecs);
        engine.set_player(player);
        engine
    }

    /// Construct a demo engine with a 180x180 demo map containing a space station
    /// layout that uses all 7 `TileKind`s, plus entities at specified positions.
    ///
    /// Unlike `new_with_test_room`, this spawns several entities at interesting
    /// positions so the 2D renderer's sprite drawing, camera pan/zoom, and
    /// view-rect culling can all be observed.
    pub fn new_demo_scene() -> Self {
        Self::new_demo_scene_with_defs(crate::game::defs::Defs::builtin().clone())
    }

    /// [`GameEngine::new_demo_scene`] with the given definitions.
    pub fn new_demo_scene_with_defs(defs: crate::game::defs::Defs) -> Self {
        let mut tile_map = TileMap::filled(
            TileMap::DEMO_ROOM_WIDTH,
            TileMap::DEMO_ROOM_HEIGHT,
            TileKind::Floor,
        );
        // Outer border walls at x=0, x=179, y=0, y=179
        for x in 0..TileMap::DEMO_ROOM_WIDTH {
            let _ = tile_map.set_tile(x, 0, TileKind::Wall);
            let _ = tile_map.set_tile(x, TileMap::DEMO_ROOM_HEIGHT - 1, TileKind::Wall);
        }
        for y in 0..TileMap::DEMO_ROOM_HEIGHT {
            let _ = tile_map.set_tile(0, y, TileKind::Wall);
            let _ = tile_map.set_tile(TileMap::DEMO_ROOM_WIDTH - 1, y, TileKind::Wall);
        }
        // Build the demo station layout (hull, rooms, corridor, etc.), with
        // its decks above and below.
        crate::game::demo_scene::build_demo_station(&mut tile_map);
        let levels = crate::game::demo_levels::demo_station_levels(tile_map);
        let mut engine = GameEngine::new_with_defs(levels, defs);
        // Replace default atmosphere with demo atmosphere (station starts full
        // of air, on every level)
        let station = engine.grids.primary_mut();
        for (_, level) in station.levels.iter_mut() {
            level.atmos = Atmosphere::new_demo(&level.tile_map);
        }
        let demo = setup_demo_scene(&mut engine.ecs);
        engine.set_player(demo.player);
        // The demo shuttle: a second grid, docked to the station's airlock.
        let shuttle = engine.grids.spawn_grid(
            Levels::single(Level::new(crate::game::demo_scene::build_demo_shuttle())),
            crate::game::demo_scene::SHUTTLE_TRANSFORM,
            false,
        );
        let ship = engine.grids.get_mut(shuttle).expect("shuttle just spawned");
        for (_, level) in ship.levels.iter_mut() {
            level.atmos = Atmosphere::new_filled(&level.tile_map);
        }
        let (rx, ry) = crate::game::demo_scene::SHUTTLE_REACTOR;
        let _ = engine.spawn_with_id((Position::new(shuttle, rx, ry, 0), Decoration { kind: 1 }));
        crate::game::dock::dock(&mut engine.grids, shuttle)
            .expect("the demo shuttle starts docked");
        engine.rebuild_power_status();
        engine.rebuild_light_map();
        engine
    }

    /// The primary grid's base level (level 0), for scene setup and tests.
    ///
    /// Panics if the primary grid has no level 0.
    pub fn base_level(&self) -> &Level {
        self.grids
            .primary()
            .level(0)
            .expect("the primary grid has a level 0")
    }

    /// The primary grid's base level, mutably (scene setup and tests).
    pub fn base_level_mut(&mut self) -> &mut Level {
        self.grids
            .primary_mut()
            .level_mut(0)
            .expect("the primary grid has a level 0")
    }

    /// The primary grid's base-level tile map (scene setup and tests).
    pub fn tile_map(&self) -> &TileMap {
        &self.base_level().tile_map
    }

    /// The primary grid's base-level tile map, mutably (scene setup and
    /// tests).
    pub fn tile_map_mut(&mut self) -> &mut TileMap {
        &mut self.base_level_mut().tile_map
    }

    /// Spawn an entity with a PersistId assigned from the NextPersistId counter.
    ///
    /// This is the preferred way to spawn entities that need persistent identity
    /// across save/load cycles. The entity will be assigned the next available
    /// PersistId, and the counter will be incremented.
    pub fn spawn_with_id(&mut self, bundle: impl bevy_ecs::bundle::Bundle) -> Entity {
        let next_id = {
            let mut next_id = self.ecs.get_resource_mut::<NextPersistId>().unwrap();
            let id = next_id.0;
            next_id.0 += 1;
            id
        };
        let entity = self
            .ecs
            .spawn((bundle, crate::game::world::PersistId(next_id)))
            .id();
        entity
    }

    /// Designate the entity that movement intents move.
    /// Also assigns a PersistId and Heading if the entity doesn't already have them.
    pub fn set_player(&mut self, entity: Entity) {
        self.player = Some(entity);
        self.ecs.insert_resource(DesignatedPlayer(Some(entity)));
        // Ensure the player has a PersistId
        if self
            .ecs
            .get::<crate::game::world::PersistId>(entity)
            .is_none()
        {
            let next_id = {
                let mut next_id = self.ecs.get_resource_mut::<NextPersistId>().unwrap();
                let id = next_id.0;
                next_id.0 += 1;
                id
            };
            self.ecs
                .entity_mut(entity)
                .insert(crate::game::world::PersistId(next_id));
        }
        // Ensure the player has a Heading (default down)
        if self.ecs.get::<Heading>(entity).is_none() {
            self.ecs.entity_mut(entity).insert(Heading::S);
        }
    }

    pub fn player(&self) -> Option<Entity> {
        self.player
    }

    pub fn tick_count(&self) -> u64 {
        self.tick_count
    }

    /// The grid the player is on, or the primary grid when there is no
    /// player. Renderers draw this grid.
    pub fn view_grid(&self) -> &Grid {
        self.player_position()
            .and_then(|p| self.grids.get(p.grid))
            .unwrap_or_else(|| self.grids.primary())
    }

    /// The level of the view grid the player is on: the one renderers draw.
    /// Without a player, the view grid's base level (or its lowest, when it
    /// has no level 0).
    pub fn view_z(&self) -> i16 {
        let grid = self.view_grid();
        self.player_position()
            .filter(|p| p.grid == grid.id && grid.levels.contains(p.z))
            .map(|p| p.z)
            .unwrap_or_else(|| {
                if grid.levels.contains(0) {
                    0
                } else {
                    grid.levels.lowest()
                }
            })
    }

    /// The level renderers draw ([`Self::view_grid`] at [`Self::view_z`]).
    pub fn view_level(&self) -> &Level {
        self.view_grid()
            .level(self.view_z())
            .expect("view_z is a level of the view grid")
    }

    /// The primary grid's base-level power status from the most recent tick
    /// (tests).
    pub fn power_status(&self) -> &PowerStatus {
        &self.base_level().power
    }

    /// The primary grid's base-level light map from the most recent tick
    /// (tests).
    pub fn light_map(&self) -> &LightMap {
        &self.base_level().light
    }

    /// The primary grid's base-level atmosphere (tests).
    pub fn atmosphere(&self) -> &Atmosphere {
        &self.base_level().atmos
    }

    /// Player position snapshot for read-only consumption by renderers.
    pub fn player_position(&self) -> Option<Position> {
        self.player
            .and_then(|e| self.ecs.get::<Position>(e))
            .copied()
    }

    /// The game's definitions: the stats of every kind of thing, as this
    /// game started with them (see [`crate::game::defs`]).
    pub fn defs(&self) -> &crate::game::defs::Defs {
        self.ecs.resource::<crate::game::defs::Defs>()
    }

    /// What the player's last command did ("Docked", "At the helm", ...),
    /// if not read yet.
    pub fn take_notice(&mut self) -> Option<&'static str> {
        self.ecs.remove_resource::<Notice>().map(|n| n.0)
    }

    /// The helm the player is flying from, if any.
    pub fn piloting(&self) -> Option<crate::game::world::Piloting> {
        self.player
            .and_then(|e| self.ecs.get::<crate::game::world::Piloting>(e))
            .copied()
    }

    /// Whether the grid the player is piloting could dock now: `Ok` names
    /// nothing, `Err` says why not. For the helm menu, which asks once when
    /// it opens.
    pub fn dock_check(&self) -> Result<(), &'static str> {
        let Some(piloting) = self.piloting() else {
            return Err(crate::game::systems::TAKE_THE_HELM);
        };
        crate::game::dock::find_dock(&self.grids, piloting.grid).map(|_| ())
    }

    /// Whether the grid the player is piloting is docked to another.
    pub fn piloted_grid_docked(&self) -> bool {
        self.piloting()
            .is_some_and(|p| self.grids.docks.parent_link(p.grid).is_some())
    }

    /// Player facing direction for read-only consumption by renderers.
    pub fn player_facing(&self) -> Option<Heading> {
        self.player
            .and_then(|e| self.ecs.get::<Heading>(e))
            .copied()
    }

    /// The player's timed action in progress, or `None` when the player is
    /// not busy.
    ///
    /// Today the only timed action is work on a construction site: the
    /// player has `WorkingOn` for a tile they face that holds a site. The
    /// progress is the site's, out of [`SITE_WORK_TICKS`]. A site waiting at
    /// full progress for its tile to clear still reports, at 100%.
    pub fn player_action(&mut self) -> Option<crate::game::PlayerAction> {
        use crate::game::{PlayerAction, PlayerActionKind};
        let player = self.player()?;
        let work = *self.ecs.get::<WorkingOn>(player)?;
        let pos = *self.ecs.get::<Position>(player)?;
        let facing = *self.ecs.get::<Heading>(player)?;
        if pos.faced(facing) != Some((work.0, work.1)) {
            return None;
        }
        let (action, progress) = self
            .construction_sites()
            .into_iter()
            .find(|(x, y, _, _)| (*x, *y) == (work.0, work.1))
            .map(|(_, _, action, progress)| (action, progress))?;
        let kind = match action {
            SiteAction::Build(structure) => PlayerActionKind::Build(structure),
            SiteAction::Deconstruct => PlayerActionKind::Deconstruct(
                self.grids
                    .get(pos.grid)?
                    .level(pos.z)?
                    .tile_map
                    .tile(work.0, work.1)?,
            ),
        };
        Some(PlayerAction {
            kind,
            progress,
            total: SITE_WORK_TICKS,
        })
    }

    /// Construction sites on the level renderers draw ([`Self::view_level`]):
    /// `(tile_x, tile_y, action, progress)`. Read-only consumption by
    /// renderers.
    pub fn construction_sites(&mut self) -> Vec<(u16, u16, SiteAction, u16)> {
        let (grid, z) = (self.view_grid().id, self.view_z());
        self.construction_sites_on(grid, z)
    }

    /// Construction sites on level `z` of `grid`: `(tile_x, tile_y, action,
    /// progress)`.
    pub fn construction_sites_on(
        &mut self,
        grid: GridId,
        z: i16,
    ) -> Vec<(u16, u16, SiteAction, u16)> {
        let mut sites: Vec<(u16, u16, SiteAction, u16)> = Vec::new();
        let mut query = self.ecs.query::<(&Position, &ConstructionSite)>();
        for (pos, site) in query.iter(&self.ecs) {
            if pos.grid == grid && pos.z == z {
                sites.push((pos.x, pos.y, site.action, site.progress));
            }
        }
        sites.sort_by_key(|(x, y, _, _)| (*y, *x));
        sites
    }

    /// Entities on the view grid ([`Self::view_grid`]), exposed as
    /// read-only render data.
    ///
    /// This is the only sanctioned way for render code to inspect engine
    /// entity state; `engine.ecs` is not accessible from render modules.
    pub fn render_entities(&mut self) -> Vec<crate::render::RenderEntity> {
        let (grid, z) = (self.view_grid().id, self.view_z());
        self.render_entities_on(grid, z)
    }

    /// Entities on level `z` of `grid`, as read-only render data in that
    /// grid's tile coordinates.
    pub fn render_entities_on(&mut self, grid: GridId, z: i16) -> Vec<crate::render::RenderEntity> {
        let mut entities: Vec<crate::render::RenderEntity> = Vec::new();

        // Player (layer 2 - on top)
        let mut query = self.ecs.query::<(
            Entity,
            &Position,
            &super::test_room::Player,
            Option<&Heading>,
        )>();
        for (_, pos, _player, facing) in query.iter(&self.ecs) {
            if pos.grid != grid || pos.z != z {
                continue;
            }
            let heading = facing.copied().unwrap_or_default();
            entities.push(crate::render::RenderEntity {
                sprite: PLAYER_SPRITE,
                position: (u32::from(pos.x), u32::from(pos.y)),
                layer: 2,
                tint: (0, 0, 0, 0),
                heading,
            });
        }

        // Crew (layer 1)
        let mut query = self.ecs.query::<(
            Entity,
            &Position,
            &super::test_room::Crew,
            Option<&Heading>,
            Option<&super::world::CrewRole>,
        )>();
        for (_, pos, _crew, facing, role) in query.iter(&self.ecs) {
            if pos.grid != grid || pos.z != z {
                continue;
            }
            let heading = facing.copied().unwrap_or_default();
            let sprite = role
                .map(|r| match r.0 {
                    crate::game::routine::CrewRole::Engineer => ENGINEER_SPRITE,
                    crate::game::routine::CrewRole::Quartermaster => QUARTERMASTER_SPRITE,
                })
                .unwrap_or(CREW_SPRITE);
            entities.push(crate::render::RenderEntity {
                sprite,
                position: (u32::from(pos.x), u32::from(pos.y)),
                layer: 1,
                tint: (0, 0, 0, 0),
                heading,
            });
        }

        // Reactor/Decorations (layer 1)
        let mut query = self
            .ecs
            .query::<(Entity, &Position, &super::world::Decoration)>();
        for (_, pos, decoration) in query.iter(&self.ecs) {
            if pos.grid != grid || pos.z != z {
                continue;
            }
            // Kind 1 = reactor
            if decoration.kind == 1 {
                entities.push(crate::render::RenderEntity {
                    sprite: REACTOR_SPRITE,
                    position: (u32::from(pos.x), u32::from(pos.y)),
                    layer: 1,
                    tint: (0, 0, 0, 0),
                    heading: Heading::S,
                });
            }
        }

        // Items (layer 0 - bottom)
        let mut query = self.ecs.query::<(Entity, &Position, &Item)>();
        for (_, pos, item) in query.iter(&self.ecs) {
            if pos.grid != grid || pos.z != z {
                continue;
            }
            entities.push(crate::render::RenderEntity {
                sprite: item_sprite(item.item_type_id),
                position: (u32::from(pos.x), u32::from(pos.y)),
                layer: 0,
                tint: (0, 0, 0, 0),
                heading: Heading::S,
            });
        }

        // Sort by layer ascending (stable sort to keep insertion order within layer)
        entities.sort_by_key(|e| e.layer);

        entities
    }

    /// Items on the player's tile, sorted by ascending `PersistId`, with how
    /// many of each fit in the player's inventory. Read-only render data.
    pub fn ground_items(&mut self) -> Vec<crate::render::snapshot::GroundItemRow> {
        let Some(player) = self.player else {
            return Vec::new();
        };
        let Some(player_pos) = self.ecs.get::<Position>(player).copied() else {
            return Vec::new();
        };
        let mut rows: Vec<crate::render::snapshot::GroundItemRow> = Vec::new();
        let mut query = self
            .ecs
            .query::<(&crate::game::world::PersistId, &Position, &Item)>();
        for (persist_id, pos, item) in query.iter(&self.ecs) {
            if *pos == player_pos {
                let space = self
                    .ecs
                    .get::<ItemContainer>(player)
                    .map(|c| c.inventory.space_for(item.item_type_id, item.max_stack))
                    .unwrap_or(0);
                let name = self.defs().item_name(item.item_type_id).to_string();
                rows.push(crate::render::snapshot::GroundItemRow {
                    id: persist_id.0,
                    name,
                    count: item.stack_count,
                    fits: item.stack_count.min(space),
                });
            }
        }
        rows.sort_by_key(|row| row.id);
        rows
    }

    /// Crew debug data for the F3 overlay and F4 path view.
    /// Returns the crew on the level renderers draw, sorted by PersistId.
    pub fn crew_debug(&mut self) -> Vec<crate::render::snapshot::CrewDebug> {
        let (grid, z) = (self.view_grid().id, self.view_z());
        let mut crew: Vec<(u64, crate::render::snapshot::CrewDebug)> = Vec::new();
        let mut query = self.ecs.query::<(
            Entity,
            &crate::game::world::PersistId,
            &Position,
            &crate::game::test_room::Crew,
            Option<&crate::game::world::CrewRole>,
            Option<&crate::game::world::Routine>,
            Option<&Path>,
        )>();
        for (_entity, persist_id, pos, _crew, role, routine, path) in query.iter(&self.ecs) {
            if pos.grid != grid || pos.z != z {
                continue;
            }
            let role_name = role
                .map(|r| match r.0 {
                    crate::game::routine::CrewRole::Engineer => "engineer",
                    crate::game::routine::CrewRole::Quartermaster => "quartermaster",
                })
                .unwrap_or("crew");
            let phase_name = routine
                .map(|r| match r.phase {
                    crate::game::routine::Phase::Home => "home",
                    crate::game::routine::Phase::Work => "work",
                })
                .unwrap_or("idle");
            crew.push((
                persist_id.0,
                crate::render::snapshot::CrewDebug {
                    id: persist_id.0,
                    role: role_name,
                    phase: phase_name,
                    position: (u32::from(pos.x), u32::from(pos.y)),
                    path: path
                        .map(|p| {
                            p.0.iter()
                                .filter(|s| s.grid == pos.grid && s.z == pos.z)
                                .map(|s| (u32::from(s.x), u32::from(s.y)))
                                .collect()
                        })
                        .unwrap_or_default(),
                },
            ));
        }
        crew.sort_by_key(|(id, _)| *id);
        crew.into_iter().map(|(_, d)| d).collect()
    }

    /// Queue a move command. Nothing is applied until the next `tick`, which takes
    /// exactly one queued command. Unconsumed commands remain queued across
    /// ticks (never lost). If the buffer is full, the oldest command is
    /// dropped to prevent unbounded memory growth.
    pub fn enqueue_move(&mut self, intent: MoveIntent) {
        self.enqueue(PlayerCommand::Move(intent));
    }

    /// Queue any player command.
    pub fn enqueue(&mut self, command: PlayerCommand) {
        if self.input_buffer.len() >= MAX_QUEUED_INTENTS {
            self.input_buffer.pop_front();
        }
        self.input_buffer.push_back(command);
    }

    /// Number of commands currently queued.
    pub fn queued_intents(&self) -> usize {
        self.input_buffer.len()
    }

    /// Advance the simulation one discrete step. Always increments
    /// `tick_count`, even with an empty buffer. At most one command is consumed
    /// per tick; a blocked move or failed interact drops the command and leaves
    /// state unchanged (except for Heading updates on moves).
    pub fn tick(&mut self) {
        // Remember where every grid was, for drawing between ticks.
        for grid in self.grids.iter_mut() {
            grid.previous_transform = grid.transform;
        }
        // Run all systems in order via schedule
        self.schedule.run_all(
            &mut self.ecs,
            &mut self.grids,
            self.tick_count,
            &mut self.input_buffer,
        );

        self.tick_count += 1;

        if self.debug {
            if let Some(pos) = self.player_position() {
                println!(
                    "[debug] tick={} player=({}, {})",
                    self.tick_count, pos.x, pos.y
                );
            }
        }
    }

    /// Register a new system dynamically (for Phase 2+).
    pub fn register_system(
        &mut self,
        name: impl Into<String>,
        system: Box<dyn TickSystem>,
        config: SystemConfig,
    ) -> usize {
        self.schedule.register(name, system, config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::test_support::*;

    #[test]
    fn tick_count_increments_and_queue_persists() {
        let mut engine = engine_with_test_room();
        engine.enqueue_move(MoveIntent::right());
        engine.enqueue_move(MoveIntent::right());
        assert_eq!(engine.queued_intents(), 2);

        engine.tick();
        assert_eq!(engine.tick_count(), 1);
        assert_eq!(player_pos(&engine), Position::primary(6, 5));
        assert_eq!(engine.queued_intents(), 1, "second intent stays queued");

        engine.tick();
        assert_eq!(engine.tick_count(), 2);
        assert_eq!(player_pos(&engine), Position::primary(7, 5));
        assert_eq!(engine.queued_intents(), 0);

        engine.tick();
        assert_eq!(engine.tick_count(), 3);
        assert_eq!(player_pos(&engine), Position::primary(7, 5));
    }

    #[test]
    fn tick_count_increments() {
        let mut engine = engine_with_test_room();
        for expected in 1..=3 {
            engine.tick();
            assert_eq!(engine.tick_count(), expected);
        }
    }

    #[test]
    fn deterministic_100_tick_sequence() {
        let mut a = engine_with_test_room();
        let mut b = engine_with_test_room();
        let sequence = (0..100)
            .map(|i| match i % 4 {
                0 => MoveIntent::right(),
                1 => MoveIntent::right(),
                2 => MoveIntent::up(),
                _ => MoveIntent::down(),
            })
            .collect::<Vec<_>>();
        for intent in &sequence {
            a.enqueue_move(*intent);
            b.enqueue_move(*intent);
        }
        for _ in 0..100 {
            a.tick();
            b.tick();
        }
        assert_eq!(player_pos(&a), player_pos(&b));
        assert_eq!(a.tick_count(), b.tick_count());
        assert_eq!(a.tick_count(), 100);
        assert_eq!(player_pos(&a), Position::primary(8, 5));
    }

    #[test]
    fn headless_dry_run_20_ticks() {
        let mut engine = GameEngine::new_with_test_room();

        let sequence = vec![
            MoveIntent::right(),
            MoveIntent::right(),
            MoveIntent::right(),
            MoveIntent::right(),
            MoveIntent::right(),
            MoveIntent::up(),
            MoveIntent::up(),
            MoveIntent::up(),
            MoveIntent::left(),
            MoveIntent::left(),
            MoveIntent::down(),
        ];
        for intent in sequence {
            engine.enqueue_move(intent);
        }

        for _ in 0..20 {
            engine.tick();
        }

        assert_eq!(engine.tick_count(), 20);
        assert_eq!(engine.player_position(), Some(Position::primary(6, 3)));
    }

    #[test]
    fn demo_scene_entities_stand_on_non_blocked_tiles() {
        let mut engine = GameEngine::new_demo_scene();
        let entities = engine.render_entities();

        for entity in &entities {
            let (x, y) = entity.position;
            let blocked = engine.tile_map().is_blocked(x as u16, y as u16);
            assert!(
                !blocked,
                "entity at ({}, {}) with sprite {} stands on blocked tile",
                x, y, entity.sprite
            );
        }
    }

    #[test]
    fn render_entities_carry_their_heading() {
        let mut engine = GameEngine::new_with_test_room();

        // Each entity's heading picks its image when drawn.
        crate::game::spawn_with_id(
            &mut engine.ecs,
            (
                Position::primary(3, 5),
                crate::game::test_room::Crew,
                Path(vec![]),
                MoveSpeed { ticks_per_step: 1 },
                StepCooldown(0),
                OpenedDoor(None),
                Heading::W,
            ),
        );
        // A second crew member, facing east.
        crate::game::spawn_with_id(
            &mut engine.ecs,
            (
                Position::primary(7, 5),
                crate::game::test_room::Crew,
                Path(vec![]),
                MoveSpeed { ticks_per_step: 1 },
                StepCooldown(0),
                OpenedDoor(None),
                Heading::E,
            ),
        );

        let entities = engine.render_entities();
        let mut crew: Vec<_> = entities
            .iter()
            .filter(|e| e.sprite == CREW_SPRITE)
            .collect();
        assert_eq!(
            crew.len(),
            2,
            "both crew members should appear in render output"
        );
        crew.sort_by_key(|e| e.position);
        assert_eq!(crew[0].position, (3, 5));
        assert_eq!(crew[0].heading, Heading::W);
        assert_eq!(crew[1].position, (7, 5));
        assert_eq!(crew[1].heading, Heading::E);
    }

    #[test]
    fn demo_map_contains_all_7_tile_kinds() {
        let engine = GameEngine::new_demo_scene();
        let mut found = [false; 7];

        for y in 0..engine.tile_map().height() {
            for x in 0..engine.tile_map().width() {
                if let Some(kind) = engine.tile_map().tile(x, y) {
                    match kind {
                        TileKind::Wall => found[0] = true,
                        TileKind::Floor => found[1] = true,
                        TileKind::Door => found[2] = true,
                        TileKind::Airlock => found[3] = true,
                        TileKind::Machine => found[4] = true,
                        TileKind::Storage => found[5] = true,
                        TileKind::Cable => found[6] = true,
                        TileKind::Ground
                        | TileKind::Space
                        | TileKind::Subfloor
                        | TileKind::Lamp
                        | TileKind::Helm
                        | TileKind::Open
                        | TileKind::Stairs
                        | TileKind::Ladder
                        | TileKind::CableRiser => {}
                    }
                }
            }
        }

        for (i, &found_kind) in found.iter().enumerate() {
            assert!(found_kind, "TileKind {:?} not found in demo map", i);
        }
    }

    #[test]
    fn route_input_blocks_movement_when_menu_open() {
        // While menu is open, held movement keys don't move the player
        // Test through route_input
        assert_eq!(ui::route_input(true, StarstrataInput::Up), ui::Route::Menu);
        assert_eq!(
            ui::route_input(true, StarstrataInput::Down),
            ui::Route::Menu
        );
        assert_eq!(
            ui::route_input(true, StarstrataInput::Left),
            ui::Route::Menu
        );
        assert_eq!(
            ui::route_input(true, StarstrataInput::Right),
            ui::Route::Menu
        );

        // When closed, movement goes to game
        assert_eq!(ui::route_input(false, StarstrataInput::Up), ui::Route::Game);
    }

    #[test]
    fn item_sprite_maps_item_types() {
        assert_eq!(item_sprite(1), WRENCH_SPRITE);
        assert_eq!(item_sprite(2), RATION_SPRITE);
        assert_eq!(item_sprite(3), BATTERY_SPRITE);
        assert_eq!(item_sprite(99), ITEM_SPRITE);
        assert_eq!(item_sprite(0), ITEM_SPRITE);
    }

    #[test]
    fn render_entities_uses_item_sprite_by_type() {
        // Item type 3 (Battery) renders as BATTERY_SPRITE.
        let mut engine = engine_with_test_room();
        let player = engine.player().expect("player");
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((pos, crate::game::Item::new(3, 1, 5)));
        let sprites: Vec<u32> = engine
            .render_entities()
            .iter()
            .filter(|e| e.layer == 0)
            .map(|e| e.sprite)
            .collect();
        assert!(
            sprites.contains(&BATTERY_SPRITE),
            "battery renders as BATTERY_SPRITE"
        );
    }

    #[test]
    fn render_entities_unknown_item_type_falls_back_to_item_sprite() {
        let mut engine = engine_with_test_room();
        let player = engine.player().expect("player");
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((pos, crate::game::Item::new(99, 1, 1)));
        let sprites: Vec<u32> = engine
            .render_entities()
            .iter()
            .filter(|e| e.layer == 0)
            .map(|e| e.sprite)
            .collect();
        assert!(
            sprites.contains(&ITEM_SPRITE),
            "unknown item renders as ITEM_SPRITE"
        );
    }

    #[test]
    fn render_entities_crew_engineer_uses_engineer_sprite() {
        let mut engine = engine_with_test_room();
        let player = engine.player().expect("player");
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((
            pos,
            crate::game::test_room::Crew,
            crate::game::world::CrewRole(crate::game::routine::CrewRole::Engineer),
        ));
        let sprites: Vec<u32> = engine
            .render_entities()
            .iter()
            .filter(|e| e.layer == 1)
            .map(|e| e.sprite)
            .collect();
        assert!(
            sprites.contains(&ENGINEER_SPRITE),
            "engineer crew renders as ENGINEER_SPRITE"
        );
    }

    #[test]
    fn render_entities_crew_without_role_uses_crew_sprite() {
        let mut engine = engine_with_test_room();
        let player = engine.player().expect("player");
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((pos, crate::game::test_room::Crew));
        let sprites: Vec<u32> = engine
            .render_entities()
            .iter()
            .filter(|e| e.layer == 1)
            .map(|e| e.sprite)
            .collect();
        assert!(
            sprites.contains(&CREW_SPRITE),
            "role-less crew renders as CREW_SPRITE"
        );
    }

    #[test]
    fn player_action_reports_build_progress_until_done() {
        use crate::game::construction::{SiteAction, Structure};
        use crate::game::{PlayerAction, PlayerActionKind};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        assert_eq!(engine.player_action(), None, "idle player has no action");
        give(&mut engine, player, 4, 1);
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        for _ in 0..13 {
            engine.tick();
        }
        let action = engine.player_action().expect("building");
        assert_eq!(
            action,
            PlayerAction {
                kind: PlayerActionKind::Build(Structure::Wall),
                progress: 13,
                total: 20,
            }
        );
        assert_eq!(action.percent(), 65);
        for _ in 0..7 {
            engine.tick();
        }
        assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Wall));
        assert_eq!(
            engine.player_action(),
            None,
            "a finished build ends the action"
        );
    }

    #[test]
    fn player_action_reports_what_is_deconstructed() {
        use crate::game::construction::SiteAction;
        use crate::game::PlayerActionKind;
        let mut engine = GameEngine::new_with_test_room();
        let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Deconstruct,
        });
        engine.tick();
        let action = engine.player_action().expect("deconstructing");
        assert_eq!(action.kind, PlayerActionKind::Deconstruct(TileKind::Wall));
        assert_eq!(action.progress, 1);
    }

    #[test]
    fn player_action_ends_when_the_player_moves_or_turns_away() {
        use crate::game::construction::{SiteAction, Structure};
        for stop in [
            PlayerCommand::Face { dx: 1, dy: 0 },
            PlayerCommand::Move(MoveIntent::left()),
        ] {
            let mut engine = GameEngine::new_with_test_room();
            let player = engine.player().unwrap();
            give(&mut engine, player, 4, 1);
            engine.enqueue(PlayerCommand::PlaceSite {
                action: SiteAction::Build(Structure::Wall),
            });
            engine.tick();
            assert!(engine.player_action().is_some());
            engine.enqueue(stop);
            engine.tick();
            assert_eq!(engine.player_action(), None, "{stop:?} ends the action");
        }
    }
}
