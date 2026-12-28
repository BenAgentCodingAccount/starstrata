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

mod debug;
mod defence;
mod designate;
mod item_orders;
mod medical_orders;
mod paint;
mod pawn_orders;
mod possess;
mod remains;
mod schedules;

pub use item_orders::ItemOrder;
pub use paint::Brush;

use bevy_ecs::entity::Entity;
use bevy_ecs::system::Resource;
use bevy_ecs::world::World;

use super::demo_scene::setup_demo_scene;
use super::test_room::setup_test_room;
use crate::game::alert_log::{self, AlertLog};
use crate::game::atmosphere::Atmosphere;
use crate::game::construction::{ConstructionSite, SiteAction, SITE_WORK};
use crate::game::grid::{Grid, GridId, GridTransform, Grids};
use crate::game::level::{Level, Levels};
use crate::game::lighting::LightMap;
use crate::game::orders::{CommandQueues, TickCommands};
use crate::game::power::PowerStatus;
use crate::game::rng::SimRng;
use crate::game::schedule::{default_schedule, CoreSystems, TickCount};
use crate::game::sector::{sites::DEFAULT_MAP_SEED, IntelLevel, SectorMap};
use crate::game::systems::Notice;
use crate::game::world::{
    Decoration, Heading, MoveIntent, PersistId, PlayerCommand, Position, TileKind, TileMap,
    WorkingOn,
};

/// The person the player possesses, if any: whoever their input goes to
/// ([`GameEngine::enqueue`]), and whose eyes the view is. Who carries a
/// command out is up to the command ([`crate::game::orders`]), never to
/// this. Written only by `GameEngine::set_player()` (and loading), which
/// also keeps the `Player` marker on this entity and no other.
#[derive(Resource, Default, Debug)]
pub struct PossessedActor(pub Option<Entity>);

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
    /// Everyone's queued commands: each person does one a tick, oldest
    /// first (a turn and the command after it count as one).
    pub(super) orders: CommandQueues,
    /// The fixed-order tick schedule (`default_schedule`).
    pub(super) schedule: bevy_ecs::schedule::Schedule,
    /// Debug flag for optional logging.
    pub(super) debug: bool,
    /// Where the view was left when the player let go of someone
    /// (`possess.rs`). For viewports only: no tick reads it, no save has it.
    pub(super) view: Option<(GridId, i16)>,
}

/// A site to fly to, for the system map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitCheck {
    pub to: crate::game::sector::SectorId,
    /// What the player's side calls it.
    pub label: String,
    /// The fuel the trip takes.
    pub fuel: u32,
    /// Whether the drive can engage for it now, or why not.
    pub check: Result<(), &'static str>,
}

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
        // The system map, and the stats of every kind of thing, for this game.
        ecs.insert_resource(SectorMap::generate(&defs.sectors, DEFAULT_MAP_SEED));
        ecs.insert_resource(crate::game::trade::Trade::new(&defs.trade));
        ecs.insert_resource(defs);
        // Insert the PossessedActor resource (initially None)
        ecs.insert_resource(PossessedActor(None));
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
        ecs.insert_resource(crate::game::raid::Raids::default());
        ecs.insert_resource(crate::game::meteoroids::Meteoroids::default());
        ecs.insert_resource(crate::game::crafting::ItemVariants::default());
        ecs.insert_resource(crate::game::activity::ActivityLog::default());
        ecs.insert_resource(AlertLog::default());

        let mut engine = Self {
            ecs,
            orders: CommandQueues::default(),
            schedule,
            debug: false,
            view: None,
        };
        engine.rebuild_power_status();
        engine.rebuild_light_map();
        engine
    }

    /// Set debug mode for optional logging.
    pub fn set_debug(&mut self, debug: bool) {
        self.debug = debug;
    }

    /// Whether debug mode is on.
    pub fn debug(&self) -> bool {
        self.debug
    }

    /// Construct a test engine with a 10x10 enclosed room of standard air
    /// and a player at the center.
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
        let level = engine.base_level_mut();
        level.atmos = crate::game::atmosphere::Atmosphere::new_filled(&level.tile_map);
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

    /// A new game: the demo scene with the given definitions, on the system
    /// map that `map_seed` makes, with the crew on their shifts.
    pub fn new_game(defs: crate::game::defs::Defs, map_seed: u64) -> Self {
        let map = SectorMap::generate(&defs.sectors, map_seed);
        let mut engine = Self::new_demo_scene_with_defs(defs);
        engine.ecs.insert_resource(map);
        crate::game::clock::give_schedules(&mut engine.ecs);
        crate::game::traits::give_traits(&mut engine.ecs);
        crate::game::sleep::settle_in(&mut engine.ecs);
        engine
    }

    /// The system map: every site, known or not.
    pub fn sector_map(&self) -> &SectorMap {
        self.ecs.resource::<SectorMap>()
    }

    /// The system map, to change (scene setup and tests).
    pub fn sector_map_mut(&mut self) -> bevy_ecs::world::Mut<'_, SectorMap> {
        self.ecs.resource_mut::<SectorMap>()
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
        engine.grids_mut().primary_mut().name = "Station".to_string();
        // The reactor hall on the lower deck.
        for (x, y) in crate::game::demo_levels::HALL_REACTORS {
            let _ = engine.spawn_with_id((
                Position::new(crate::game::GridId::PRIMARY, x, y, -1),
                Decoration { kind: 1 },
            ));
        }
        crate::game::demo_scene::plant_crops(&mut engine);
        crate::game::demo_scene::plan_meals(&mut engine);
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
        ship.owner = crate::game::grid::GridOwner::Player;
        ship.name = "Shuttle".to_string();
        for (_, level) in ship.levels.iter_mut() {
            level.atmos = Atmosphere::new_filled(&level.tile_map);
        }
        for (x, y) in crate::game::demo_scene::SHUTTLE_REACTORS {
            let at = Position::new(shuttle, x, y, 0);
            let _ = engine.spawn_with_id((at, Decoration { kind: 1 }));
        }
        for (x, y, kind, count) in crate::game::demo_scene::LYING_ON_SHUTTLE {
            let item = engine.defs().new_item(kind, count);
            let _ = engine.spawn_with_id((Position::new(shuttle, x, y, 0), item));
        }
        crate::game::dock::dock(engine.grids_mut(), shuttle)
            .expect("the demo shuttle starts docked");
        // The demo outpost: a second station out east, for the shuttle to
        // fly to.
        let outpost = engine.grids_mut().spawn_grid(
            crate::game::demo_scene::outpost_levels(),
            crate::game::demo_scene::OUTPOST_TRANSFORM,
            true,
        );
        let station = engine
            .grids_mut()
            .get_mut(outpost)
            .expect("outpost just spawned");
        station.owner = crate::game::grid::GridOwner::Neutral;
        station.name = "Outpost".to_string();
        for (_, level) in station.levels.iter_mut() {
            level.atmos = Atmosphere::new_filled(&level.tile_map);
        }
        let (rx, ry) = crate::game::demo_scene::OUTPOST_REACTOR;
        let _ = engine.spawn_with_id((Position::new(outpost, rx, ry, 0), Decoration { kind: 1 }));
        let derelict = engine.spawn_derelict();
        engine.turn_to_open_sides();
        // Every storage tile of every grid gets its hidden container, and
        // the station's and the derelict's are stocked.
        crate::game::storage::spawn_units(&mut engine.ecs);
        crate::game::demo_scene::stock_storage(&mut engine.ecs);
        crate::game::demo_scene::stock_shuttle(&mut engine.ecs, shuttle);
        crate::game::demo_scene::stock_derelict(&mut engine.ecs, derelict);
        engine.mark_demo_stockpiles(shuttle);
        engine.charge_air_pipes();
        engine.rebuild_power_status();
        engine.rebuild_light_map();
        engine
    }

    /// Turn what none of its sides can be used from to where one can be ([`crate::game::front`]).
    pub fn turn_to_open_sides(&mut self) {
        crate::game::schedule::with_grids(&mut self.ecs, |world, grids| {
            crate::game::front::turn_to_open(world.resource::<crate::game::Defs>(), grids);
            crate::game::storage::note_kinds(world, grids);
        });
    }

    /// Fill the pipes every air supply feeds, as if it had run for long.
    fn charge_air_pipes(&mut self) {
        crate::game::schedule::with_grids(&mut self.ecs, |world, grids| {
            for grid in grids.iter_mut() {
                crate::game::pipes::charge(world.resource::<crate::game::Defs>(), grid);
            }
        });
    }

    /// Mark the stockpiles the station and the `shuttle` start with
    /// ([`crate::game::demo_scene::STATION_STOCKPILES`]).
    fn mark_demo_stockpiles(&mut self, shuttle: crate::game::GridId) {
        use crate::game::demo_scene::{SHUTTLE_STOCKPILES, STATION_STOCKPILES};
        let station = STATION_STOCKPILES
            .iter()
            .flat_map(|&(z, zones)| zones.iter().map(move |&zone| (z, zone)))
            .map(|(z, zone)| (crate::game::GridId::PRIMARY, z, zone));
        let aboard = SHUTTLE_STOCKPILES.iter().map(|&zone| (shuttle, 0, zone));
        for (grid, z, (a, b, filter)) in station.chain(aboard) {
            let at = |(x, y): (u16, u16)| Position::new(grid, x, y, z);
            self.mark_stockpile(at(a), at(b), Some(filter));
        }
    }

    /// The demo derelict (`crate::game::demo_scene::DERELICT_PLAN`): a
    /// neutral grid, still, with air but for its breached store, a reactor
    /// out of fuel and a raider waiting. Its storage is stocked later.
    /// Returns its id.
    fn spawn_derelict(&mut self) -> crate::game::GridId {
        use crate::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
        use crate::game::sector::{hulks::WRECKS, SectorId};
        let hulk = &WRECKS[0];
        crate::game::schedule::with_grids(&mut self.ecs, |world, grids| {
            let at = (SectorId::HOME, crate::game::demo_scene::DERELICT_TRANSFORM);
            let id = hulk.place(world, grids, at, "Derelict", false);
            for at in hulk.posts_on(id) {
                spawn_raider(world, at, RAIDER_FACTION);
            }
            id
        })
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
        crate::game::spawn_with_id(&mut self.ecs, bundle)
    }

    pub fn player(&self) -> Option<Entity> {
        self.ecs.get_resource::<PossessedActor>()?.0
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

    /// The grid the possessed person is on; with nobody possessed, the one
    /// the view was left on, or the primary grid. Renderers draw this grid.
    pub fn view_grid(&self) -> &Grid {
        self.looking_at()
            .and_then(|(grid, _)| self.grids().get(grid))
            .unwrap_or_else(|| self.grids().primary())
    }

    /// The level of the view grid in view, the one renderers draw: the
    /// possessed person's, or where the view was left. Else the view grid's base level (or its lowest, when it
    /// has no level 0).
    pub fn view_z(&self) -> i16 {
        let grid = self.view_grid();
        self.looking_at()
            .filter(|&(on, z)| on == grid.id && grid.levels.contains(z))
            .map(|(_, z)| z)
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

    /// The last news to say on screen, if not read yet.
    pub fn take_bulletin(&mut self) -> Option<String> {
        let bulletin = self
            .ecs
            .remove_resource::<crate::game::activity::Bulletin>();
        bulletin.map(|b| b.0)
    }

    /// The helm the player is flying from, if any.
    pub fn piloting(&self) -> Option<crate::game::world::Piloting> {
        self.player()
            .and_then(|e| self.ecs.get::<crate::game::world::Piloting>(e))
            .copied()
    }

    /// Whether the grid the player is piloting could dock now: `Ok` names
    /// nothing, `Err` says why not. For the helm, which asks once when
    /// it opens.
    pub fn dock_check(&self) -> Result<(), &'static str> {
        let Some(piloting) = self.piloting() else {
            return Err(crate::game::systems::TAKE_THE_HELM);
        };
        crate::game::dock::find_dock(self.grids(), piloting.grid).map(|_| ())
    }

    /// Every site the ship the player is piloting could be taken to (known
    /// at least by its kind), nearest first, and whether its drive can
    /// engage now (`Err` says why not). For the system map; empty away from a
    /// helm.
    pub fn transit_checks(&self) -> Vec<TransitCheck> {
        let Some(ship) = self.piloting().map(|p| p.grid) else {
            return Vec::new();
        };
        let here = self.grids().sector_of(ship);
        let map = self.sector_map();
        let Ok(drive) = crate::game::sector::Drive::of(&self.ecs, self.grids(), ship) else {
            return Vec::new();
        };
        let mut others: Vec<_> = map
            .sites
            .iter()
            .filter(|s| s.id != here && s.intel >= IntelLevel::RoughType)
            .collect();
        others.sort_by_key(|s| (map.distance(here, s.id), s.id));
        others
            .into_iter()
            .map(|site| TransitCheck {
                to: site.id,
                label: site.label(),
                fuel: map.fuel(&self.defs().sectors, here, site.id).unwrap_or(0),
                check: drive.check(&self.ecs, site.id),
            })
            .collect()
    }

    /// Whether the mining modules of the ship the player is piloting are
    /// switched on; `None` away from a helm or without any.
    pub fn mining_switch(&self) -> Option<bool> {
        let ship = self.grids().get(self.piloting()?.grid)?;
        let any = !crate::game::mining::modules(ship).is_empty();
        any.then_some(ship.mining_on)
    }

    /// What each mining module of the ship the player is piloting does, a
    /// line each; nothing while they are switched off.
    pub fn mining_lines(&self) -> Vec<String> {
        if self.mining_switch() != Some(true) {
            return Vec::new();
        }
        let ship = self.piloting().and_then(|p| self.grids().get(p.grid));
        let modules = ship.map_or(Vec::new(), crate::game::mining::modules);
        let doing = |at| crate::game::mining::status(self.grids(), self.defs(), at);
        let doing = modules.into_iter().filter_map(doing);
        doing.map(|s| s.label(self.defs())).collect()
    }

    /// Whether the grid the player is piloting is docked to another.
    pub fn piloted_grid_docked(&self) -> bool {
        self.piloting()
            .is_some_and(|p| self.grids().docks.parent_link(p.grid).is_some())
    }

    /// A direction in the frame of the player's dock tree (its root's
    /// "up", which the window keeps at the top of the screen) as a direction
    /// on the grid the player stands on. Keys are screen directions, so the
    /// window turns each move and face through this: "up" then moves the
    /// same way on every grid of a docked tree, across ports too. Unchanged
    /// on a root grid or with no player.
    pub fn tree_to_player_grid(&self, tree: Heading) -> Heading {
        match self.player_position() {
            Some(p) => tree.turned((4 - self.grids().docks.turns_to_root(p.grid)) % 4),
            None => tree,
        }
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
    /// A treatment under way (`Treating`) reports first, with its item
    /// kind, then `Looting`. Otherwise it is work on a construction site: the
    /// player has `WorkingOn` for a tile they face that holds a site. The
    /// progress is the site's, out of [`SITE_WORK`]. A site waiting at
    /// full progress for its tile to clear still reports, at 100%.
    pub fn player_action(&self) -> Option<crate::game::PlayerAction> {
        use crate::game::{PlayerAction, PlayerActionKind};
        let player = self.player()?;
        if let Some(t) = self.ecs.get::<crate::game::medical::Treating>(player) {
            let item = crate::game::equipment::carried::find_by_id(&self.ecs, player, t.item)?;
            let kind = self
                .ecs
                .get::<crate::game::world::Item>(item.item)?
                .item_type_id;
            return Some(PlayerAction {
                kind: PlayerActionKind::Treat(kind),
                progress: t.total - t.left,
                total: t.total,
            });
        }
        if let Some(l) = self.ecs.get::<crate::game::looting::Looting>(player) {
            let item = crate::game::looting::taking(&self.ecs, player)?;
            let item = self.ecs.get::<crate::game::world::Item>(item)?;
            return Some(PlayerAction {
                kind: PlayerActionKind::Loot(item.item_type_id),
                progress: l.total - l.left,
                total: l.total,
            });
        }
        let work = *self.ecs.get::<WorkingOn>(player)?;
        let pos = *self.ecs.get::<Position>(player)?;
        let facing = *self.ecs.get::<Heading>(player)?;
        let site = work.0;
        if pos.faced(facing).map(|(x, y)| pos.with_xy(x, y)) != Some(site) {
            return None;
        }
        let begun = self
            .construction_sites_on(site.grid, site.z)
            .into_iter()
            .find(|(x, y, _, _)| (*x, *y) == site.xy())
            .map(|(_, _, action, progress)| (action, progress));
        let Some((action, progress)) = begun else {
            use crate::game::refining::{status, Status};
            let Some(Status::Loaded { ore, pct, .. }) = status(self.grids(), self.defs(), site)
            else {
                return self.fabricating(site);
            };
            return Some(PlayerAction {
                kind: PlayerActionKind::Refine(ore),
                progress: pct as u16,
                total: 100,
            });
        };
        let kind = match action {
            SiteAction::Build(structure) => PlayerActionKind::Build(structure),
            SiteAction::BuildMaterial(id) => PlayerActionKind::BuildMaterial(id),
            SiteAction::Deconstruct => match crate::game::objects::object_at(&self.ecs, site) {
                Some(object) => PlayerActionKind::DeconstructObject(object.kind),
                None => {
                    let map = &self.grids().get(site.grid)?.level(site.z)?.tile_map;
                    let material = map.material(site.x, site.y);
                    PlayerActionKind::Deconstruct(map.tile(site.x, site.y)?, material)
                }
            },
            SiteAction::Repair(r) => PlayerActionKind::Repair(r.of, r.material),
            SiteAction::RepairObject(kind) => PlayerActionKind::RepairObject(kind),
            SiteAction::BuildObject(kind) => PlayerActionKind::BuildObject(kind),
            SiteAction::Refit(host) => PlayerActionKind::Refit(host),
            SiteAction::Mount { kind, .. } => PlayerActionKind::Mount(kind),
            SiteAction::Unmount { side } => {
                let at = crate::game::fixtures::on_side(site.x, site.y, side)?;
                let map = &self.grids().get(site.grid)?.level(site.z)?.tile_map;
                PlayerActionKind::Unmount(map.fixture(at)?.kind)
            }
            SiteAction::Lay(kind) => PlayerActionKind::Lay(kind),
            SiteAction::TakeUp(kind) => PlayerActionKind::TakeUp(kind),
        };
        Some(PlayerAction {
            kind,
            progress,
            total: SITE_WORK,
        })
    }

    /// The run under way at the fabricator at `at`.
    fn fabricating(&self, at: Position) -> Option<crate::game::action::PlayerAction> {
        use crate::game::action::{PlayerAction, PlayerActionKind};
        use crate::game::fabricator::{status, Status};
        match status(self.grids(), self.defs(), at)? {
            Status::Making { recipe, pct } => Some(PlayerAction {
                kind: PlayerActionKind::Fabricate(recipe),
                progress: pct as u16,
                total: 100,
            }),
            _ => None,
        }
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
    /// dropped ([`crate::game::orders::MAX_QUEUED_COMMANDS`]).
    pub fn enqueue_move(&mut self, intent: MoveIntent) {
        self.enqueue(PlayerCommand::Move(intent));
    }

    /// Queue a step written in the player's dock-tree frame (a screen
    /// direction in the window): turned onto the player's grid by
    /// [`Self::tree_to_player_grid`] as it is queued.
    pub fn enqueue_tree_move(&mut self, intent: MoveIntent) {
        let local = self.tree_to_player_grid(intent.heading());
        self.enqueue_move(MoveIntent::toward(local));
    }

    /// Queue a turn to face `(dx, dy)`, written in the player's dock-tree
    /// frame like [`Self::enqueue_tree_move`].
    pub fn enqueue_tree_face(&mut self, dx: i8, dy: i8) {
        let (dx, dy) = match Heading::from_offset(dx, dy) {
            Some(h) => self.tree_to_player_grid(h).offset(),
            None => (dx, dy),
        };
        self.enqueue(PlayerCommand::Face { dx, dy });
    }

    /// Queue a command for whoever the player possesses; with nobody
    /// possessed it goes nowhere.
    pub fn enqueue(&mut self, command: PlayerCommand) {
        if let Some(actor) = self.player() {
            self.enqueue_for(actor, command);
        }
    }

    /// Queue a command for `actor`, possessed or not. It goes nowhere when
    /// they have no `PersistId` (everyone spawned with one has).
    pub fn enqueue_for(&mut self, actor: Entity, command: PlayerCommand) {
        if let Some(id) = self.ecs.get::<PersistId>(actor) {
            self.orders.push(id.0, actor, command);
        }
    }

    /// Number of commands queued for whoever the player possesses.
    pub fn queued_intents(&self) -> usize {
        self.player()
            .and_then(|actor| self.ecs.get::<PersistId>(actor))
            .map_or(0, |id| self.orders.len(id.0))
    }

    /// Advance the simulation one discrete step. Always increments
    /// `tick_count`, even with an empty buffer. At most one command of
    /// each actor is consumed per tick; a blocked move or failed interact drops the command and leaves
    /// state unchanged (except for Heading updates on moves).
    pub fn tick(&mut self) {
        self.tick_with(|schedule, world| schedule.run(world));
    }

    /// [`Self::tick`] with its systems run by `run`, which gets the
    /// schedule and the world: the benchmarks time each system by itself.
    pub fn tick_with(&mut self, run: impl FnOnce(&mut bevy_ecs::schedule::Schedule, &mut World)) {
        // Remember where every grid was, for drawing between ticks.
        for grid in self.grids_mut().iter_mut() {
            grid.previous_transform = grid.transform;
        }
        // Run all systems in order via schedule, on this tick's commands
        // only. A command no system took (a schedule without its system)
        // goes back to the front of its queue, so none is lost.
        let commands = self.orders.take_tick(&self.ecs);
        self.ecs.insert_resource(commands);
        run(&mut self.schedule, &mut self.ecs);
        let left = std::mem::take(&mut *self.ecs.resource_mut::<TickCommands>());
        self.orders.put_back(&self.ecs, left);

        self.ecs.resource_mut::<TickCount>().0 += 1;
        self.note_alerts();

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

    /// Write down what goes wrong now, every few ticks.
    fn note_alerts(&mut self) {
        let now = self.tick_count();
        if now.is_multiple_of(alert_log::EVERY) {
            let found = self.alerts();
            self.ecs.resource_mut::<AlertLog>().note(now, found);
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

#[cfg(test)]
mod tests;
