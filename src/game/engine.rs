//! The game engine: a `bevy_ecs` world plus the grids, the command input
//! buffer and the tick schedule (AGENTS.md Rule #1, #2). Single-threaded and
//! deterministic.
//!
//! Each tick runs every system in `default_schedule` order and consumes at
//! most one queued `PlayerCommand`. No delta time, no rendering.
//!
//! Where the rest lives:
//! - `crate::game::schedule`: `default_schedule()` and the per-tick resources.
//! - `crate::game::systems`: the tick systems, one file per area.
//! - `crate::game::persistence`: `sim_state()`, `from_sim_state()`, `canonical_hash()`.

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
use crate::game::schedule::{default_schedule, CoreSystems, TickCommands, TickCount};
use crate::game::systems::Notice;
use crate::game::world::{
    Decoration, Heading, MoveIntent, PlayerCommand, Position, TileKind, TileMap, WorkingOn,
};

/// The entity that player commands move: the one record of who the player
/// is. Written only by `GameEngine::set_player()` (and loading), which also
/// keeps the `Player` marker on this entity and no other.
#[derive(Resource, Default, Debug)]
pub struct DesignatedPlayer(pub Option<Entity>);

/// Resource tracking the next PersistId to assign.
/// Starts at 1 and increments on each spawn.
#[derive(Resource, Default, Debug)]
pub struct NextPersistId(pub u64);

/// Wraps a `bevy_ecs` world, the command input buffer and the tick
/// schedule. Single-threaded; all state changes happen inside `tick`.
pub struct GameEngine {
    /// `bevy_ecs` world holding entities/components (`Position`, ...) and
    /// the resources: every grid ([`Grids`], see [`GameEngine::grids`]),
    /// the [`TickCount`], the defs and the RNG.
    pub ecs: World,
    /// Buffered commands, resolved FIFO: one per tick (a turn and the
    /// command after it count as one; see [`take_tick_commands`]).
    pub(super) input_buffer: VecDeque<PlayerCommand>,
    /// The fixed-order tick schedule (`default_schedule`).
    pub(super) schedule: bevy_ecs::schedule::Schedule,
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
        ecs.insert_resource(grids);
        ecs.insert_resource(TickCount(0));
        ecs.insert_resource(TickCommands::default());

        let mut engine = Self {
            ecs,
            input_buffer: VecDeque::new(),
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

    /// Construct a demo engine: a 180x180 station map (with levels above and
    /// below), a docked shuttle, and entities at specified positions.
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
        let station = engine.grids_mut().primary_mut();
        for (_, level) in station.levels.iter_mut() {
            use crate::game::demo_scene::{
                STATION_MAX_X, STATION_MAX_Y, STATION_MIN_X, STATION_MIN_Y,
            };
            level.atmos = Atmosphere::new_filled_in(
                &level.tile_map,
                (STATION_MIN_X, STATION_MIN_Y),
                (STATION_MAX_X, STATION_MAX_Y),
            );
        }
        let demo = setup_demo_scene(&mut engine.ecs);
        engine.set_player(demo.player);
        // The demo shuttle: a second grid, docked to the station's airlock.
        let shuttle = engine.grids_mut().spawn_grid(
            Levels::single(Level::new(crate::game::demo_scene::build_demo_shuttle())),
            crate::game::demo_scene::SHUTTLE_TRANSFORM,
            false,
        );
        let ship = engine
            .grids_mut()
            .get_mut(shuttle)
            .expect("shuttle just spawned");
        for (_, level) in ship.levels.iter_mut() {
            level.atmos = Atmosphere::new_filled(&level.tile_map);
        }
        let (rx, ry) = crate::game::demo_scene::SHUTTLE_REACTOR;
        let _ = engine.spawn_with_id((Position::new(shuttle, rx, ry, 0), Decoration { kind: 1 }));
        crate::game::dock::dock(engine.grids_mut(), shuttle)
            .expect("the demo shuttle starts docked");
        engine.rebuild_power_status();
        engine.rebuild_light_map();
        engine
    }

    /// The primary grid's base level (level 0), for scene setup and tests.
    ///
    /// Panics if the primary grid has no level 0.
    pub fn base_level(&self) -> &Level {
        self.grids()
            .primary()
            .level(0)
            .expect("the primary grid has a level 0")
    }

    /// The primary grid's base level, mutably (scene setup and tests).
    pub fn base_level_mut(&mut self) -> &mut Level {
        self.grids_mut()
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

    /// Designate the entity that player commands move. Moves the `Player`
    /// marker from the old player to it, and gives it a PersistId and a
    /// Heading if it has none.
    pub fn set_player(&mut self, entity: Entity) {
        if let Some(old) = self.player().filter(|&old| old != entity) {
            if let Some(mut old) = self.ecs.get_entity_mut(old) {
                old.remove::<crate::game::test_room::Player>();
            }
        }
        self.ecs
            .entity_mut(entity)
            .insert(crate::game::test_room::Player);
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
        self.ecs.get_resource::<DesignatedPlayer>()?.0
    }

    pub fn tick_count(&self) -> u64 {
        self.ecs.resource::<TickCount>().0
    }

    /// Every grid: tiles, atmosphere, light and power. The primary grid (the
    /// station) always exists; the demo scene adds a shuttle.
    pub fn grids(&self) -> &Grids {
        self.ecs.resource::<Grids>()
    }

    /// [`GameEngine::grids`], to change.
    pub fn grids_mut(&mut self) -> &mut Grids {
        self.ecs.resource_mut::<Grids>().into_inner()
    }

    /// The grid the player is on, or the primary grid when there is no
    /// player. Renderers draw this grid.
    pub fn view_grid(&self) -> &Grid {
        self.player_position()
            .and_then(|p| self.grids().get(p.grid))
            .unwrap_or_else(|| self.grids().primary())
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
        self.player()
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
        self.player()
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
        crate::game::dock::find_dock(self.grids(), piloting.grid).map(|_| ())
    }

    /// Whether the grid the player is piloting is docked to another.
    pub fn piloted_grid_docked(&self) -> bool {
        self.piloting()
            .is_some_and(|p| self.grids().docks.parent_link(p.grid).is_some())
    }

    /// Player facing direction for read-only consumption by renderers.
    pub fn player_facing(&self) -> Option<Heading> {
        self.player()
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
    pub fn player_action(&self) -> Option<crate::game::PlayerAction> {
        use crate::game::{PlayerAction, PlayerActionKind};
        let player = self.player()?;
        let work = *self.ecs.get::<WorkingOn>(player)?;
        let pos = *self.ecs.get::<Position>(player)?;
        let facing = *self.ecs.get::<Heading>(player)?;
        let site = work.0;
        if pos.faced(facing).map(|(x, y)| pos.with_xy(x, y)) != Some(site) {
            return None;
        }
        let (action, progress) = self
            .construction_sites_on(site.grid, site.z)
            .into_iter()
            .find(|(x, y, _, _)| (*x, *y) == site.xy())
            .map(|(_, _, action, progress)| (action, progress))?;
        let kind = match action {
            SiteAction::Build(structure) => PlayerActionKind::Build(structure),
            SiteAction::Deconstruct => PlayerActionKind::Deconstruct(
                self.grids()
                    .get(site.grid)?
                    .level(site.z)?
                    .tile_map
                    .tile(site.x, site.y)?,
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
    pub fn construction_sites(&self) -> Vec<(u16, u16, SiteAction, u16)> {
        let (grid, z) = (self.view_grid().id, self.view_z());
        self.construction_sites_on(grid, z)
    }

    /// Construction sites on level `z` of `grid`: `(tile_x, tile_y, action,
    /// progress)`.
    pub fn construction_sites_on(&self, grid: GridId, z: i16) -> Vec<(u16, u16, SiteAction, u16)> {
        let mut sites: Vec<(u16, u16, SiteAction, u16)> =
            crate::game::read::with::<ConstructionSite>(&self.ecs)
                .filter_map(|(entity, site)| {
                    let pos = entity.get::<Position>()?;
                    (pos.grid == grid && pos.z == z).then_some((
                        pos.x,
                        pos.y,
                        site.action,
                        site.progress,
                    ))
                })
                .collect();
        sites.sort_by_key(|(x, y, _, _)| (*y, *x));
        sites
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
        for grid in self.grids_mut().iter_mut() {
            grid.previous_transform = grid.transform;
        }
        // Run all systems in order via schedule, on this tick's commands
        // only. A command no system took (a schedule without its system)
        // goes back to the front of the queue, so none is lost.
        let commands = take_tick_commands(&mut self.input_buffer);
        self.ecs.insert_resource(TickCommands(commands));
        self.schedule.run(&mut self.ecs);
        let mut left = std::mem::take(&mut self.ecs.resource_mut::<TickCommands>().0);
        while let Some(command) = left.pop_back() {
            self.input_buffer.push_front(command);
        }

        self.ecs.resource_mut::<TickCount>().0 += 1;

        if self.debug {
            if let Some(pos) = self.player_position() {
                println!(
                    "[debug] tick={} player=({}, {})",
                    self.tick_count(),
                    pos.x,
                    pos.y
                );
            }
        }
    }

    /// Add a system (or a chain of them) to run after the default
    /// schedule's systems, each tick.
    pub fn add_system<M>(
        &mut self,
        systems: impl bevy_ecs::schedule::IntoSystemConfigs<M>,
    ) -> &mut Self {
        self.schedule.add_systems(systems.after(CoreSystems));
        self
    }
}

/// The commands one tick resolves, taken off the front of `queue`: the next
/// command, and when that is a turn (`Face`), the command after it too
/// (unless it is another turn), so a turn and the move or action it sets up
/// happen together.
///
/// Every other command waits for its own tick, whatever its kind. Each
/// input system takes only its own kinds of command, so without this the
/// schedule's order would decide how many a tick took: `[Move, PickUp]`
/// in one tick but `[PickUp, Move]` in two.
fn take_tick_commands(queue: &mut VecDeque<PlayerCommand>) -> VecDeque<PlayerCommand> {
    let mut commands = VecDeque::new();
    let Some(first) = queue.pop_front() else {
        return commands;
    };
    let turn = matches!(first, PlayerCommand::Face { .. });
    commands.push_back(first);
    if turn && !matches!(queue.front(), None | Some(PlayerCommand::Face { .. })) {
        commands.extend(queue.pop_front());
    }
    commands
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
    fn one_command_per_tick_whatever_the_order() {
        // Move runs before PickUp in the schedule, so before the rule
        // `[Move, PickUp]` finished in one tick and `[PickUp, Move]` in two.
        let pick = PlayerCommand::PickUp { item: 0, count: 0 };
        let walk = PlayerCommand::Move(MoveIntent::right());
        for order in [[walk, pick], [pick, walk]] {
            let mut engine = engine_with_test_room();
            order.into_iter().for_each(|c| engine.enqueue(c));
            engine.tick();
            assert_eq!(
                engine.queued_intents(),
                1,
                "{order:?}: one left after tick 1"
            );
            engine.tick();
            assert_eq!(engine.queued_intents(), 0, "{order:?}: done after tick 2");
        }
    }

    #[test]
    fn a_turn_takes_the_next_command_with_it() {
        let face = |dx| PlayerCommand::Face { dx, dy: 0 };
        let walk = PlayerCommand::Move(MoveIntent::right());
        let mut queue = VecDeque::from([face(1), walk, face(-1), face(1), walk]);
        assert_eq!(take_tick_commands(&mut queue), [face(1), walk]);
        assert_eq!(
            take_tick_commands(&mut queue),
            [face(-1)],
            "two turns: one per tick"
        );
        assert_eq!(take_tick_commands(&mut queue), [face(1), walk]);
        assert!(take_tick_commands(&mut queue).is_empty());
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
