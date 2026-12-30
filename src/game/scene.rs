//! What every new scene is put together from, whichever station it has
//! ([`crate::game::demo_scene`], the tests' station, and
//! [`crate::game::home`], where a new game starts): people, ships, the
//! places near by, what lies about and what its stockpiles keep.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::atmosphere::Atmosphere;
use crate::game::defs::{StockpileFilter, Who};
use crate::game::demo_scene as near;
use crate::game::equipment::outfit::dress;
use crate::game::grid::{GridId, GridOwner, GridTransform};
use crate::game::level::{Level, Levels};
use crate::game::routine::{CrewRole as Role, Phase};
use crate::game::test_room::{Crew, Player};
use crate::game::world::{
    CrewRole, Decoration, Heading, MoveSpeed, OpenedDoor, Path, Position, Routine, StepCooldown,
    TileMap,
};
use crate::game::{spawn_with_id, GameEngine};

/// The reactor's kind in `decorations.ron`.
const REACTOR: u16 = 1;

/// One of the crew at `at`, dressed for `role`, with routine `def_index` of
/// `routines.ron`; `played` is whose body the game starts in.
pub(crate) fn spawn_crew(
    world: &mut World,
    at: Position,
    role: Role,
    def_index: u8,
    played: bool,
) -> Entity {
    let body = (
        at,
        Crew,
        CrewRole(role),
        Path(vec![]),
        MoveSpeed::CREW,
        StepCooldown(0),
        OpenedDoor(Vec::new()),
        Heading::S,
        Routine {
            def_index,
            phase: Phase::Work,
            idle_ticks_left: 0,
            replan_ticks_left: 0,
        },
    );
    let who = match played {
        true => spawn_with_id(world, (body, Player)),
        false => spawn_with_id(world, body),
    };
    dress(world, who, Who::Crew, Some(role));
    crate::game::skills::give(world, who, Who::Crew, Some(role));
    who
}

/// A rectangle of tiles, corners included, and what it keeps.
pub(crate) type Zone = ((u16, u16), (u16, u16), StockpileFilter);

impl GameEngine {
    /// A reactor, with its fuel, at `(x, y)` on level `z` of `grid`.
    pub(crate) fn add_reactor(&mut self, grid: GridId, (x, y): (u16, u16), z: i16) {
        let at = Position::new(grid, x, y, z);
        let _ = self.spawn_with_id((at, Decoration { kind: REACTOR }));
    }

    /// The player's shuttle: `map` at `at`, full of air and docked there,
    /// with `reactors` aboard and what lies about in it, as `(x, y, item
    /// kind, count)`.
    pub(crate) fn add_shuttle(
        &mut self,
        (map, at): (TileMap, GridTransform),
        reactors: &[(u16, u16)],
        lying: &[(u16, u16, u16, u16)],
    ) -> GridId {
        let levels = Levels::single(Level::new(map));
        let id = self.grids_mut().spawn_grid(levels, at, false);
        self.settle_grid(id, GridOwner::Player, "Shuttle");
        for &at in reactors {
            self.add_reactor(id, at, 0);
        }
        for &(x, y, kind, count) in lying {
            let item = self.defs().new_item(kind, count);
            let _ = self.spawn_with_id((Position::new(id, x, y, 0), item));
        }
        crate::game::dock::dock(self.grids_mut(), id).expect("the shuttle starts docked");
        id
    }

    /// Whose the new grid `id` is and its name, and air in all of it.
    fn settle_grid(&mut self, id: GridId, owner: GridOwner, name: &str) {
        let grid = self.grids_mut().get_mut(id).expect("just spawned");
        grid.owner = owner;
        grid.name = name.to_string();
        for (_, level) in grid.levels.iter_mut() {
            level.atmos = Atmosphere::new_filled(&level.tile_map);
        }
    }

    /// The places by the station: the outpost out east and the derelict.
    /// Returns the derelict, whose storage is stocked later.
    pub(crate) fn add_neighbours(&mut self) -> GridId {
        let levels = near::outpost_levels();
        let grids = self.grids_mut();
        let outpost = grids.spawn_grid(levels, near::OUTPOST_TRANSFORM, true);
        self.settle_grid(outpost, GridOwner::Neutral, "Outpost");
        self.add_reactor(outpost, near::OUTPOST_REACTOR, 0);
        self.spawn_derelict()
    }

    /// The derelict ([`near::DERELICT_PLAN`]): a neutral grid, still, with
    /// air but for its breached store, a reactor out of fuel and a raider
    /// waiting.
    fn spawn_derelict(&mut self) -> GridId {
        use crate::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
        use crate::game::sector::{hulks::WRECKS, SectorId};
        let hulk = &WRECKS[0];
        crate::game::schedule::with_grids(&mut self.ecs, |world, grids| {
            let at = (SectorId::HOME, near::DERELICT_TRANSFORM);
            let id = hulk.place(world, grids, at, "Derelict", false);
            for at in hulk.posts_on(id) {
                spawn_raider(world, at, RAIDER_FACTION);
            }
            id
        })
    }

    /// Mark `zones` on level `z` of `grid` as stockpiles.
    pub(crate) fn mark_zones(&mut self, grid: GridId, z: i16, zones: &[Zone]) {
        for &(a, b, filter) in zones {
            let at = |(x, y): (u16, u16)| Position::new(grid, x, y, z);
            self.mark_stockpile(at(a), at(b), Some(filter));
        }
    }

    /// Fill the station with air between the corners `from` and `to`, on
    /// every level: its hull only, not the space round it. Then its pipes,
    /// as if its air supplies had run for long, and work out power and light.
    pub(crate) fn start_station(&mut self, from: (u16, u16), to: (u16, u16)) {
        for (_, level) in self.grids_mut().primary_mut().levels.iter_mut() {
            level.atmos = Atmosphere::new_filled_in(&level.tile_map, from, to);
        }
        crate::game::schedule::with_grids(&mut self.ecs, |world, grids| {
            for grid in grids.iter_mut() {
                crate::game::pipes::charge(world.resource::<crate::game::Defs>(), grid);
            }
        });
        self.rebuild_power_status();
        self.rebuild_light_map();
    }
}
