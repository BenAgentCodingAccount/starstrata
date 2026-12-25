//! Hulls standing or drifting at a site: derelicts, and the empty shells of
//! beacons and outposts. Each is one level from a floor plan, cold, with a
//! reactor out of fuel. They all have their port on the east side, where a
//! shuttle docks unturned, as at the station.

use bevy_ecs::world::World;

use super::SectorId;
use crate::game::atmosphere::{Atmosphere, GasMix};
use crate::game::demo_scene::plan::Plan;
use crate::game::demo_scene::{
    DERELICT_BREACH, DERELICT_PLAN, DERELICT_RAIDER, DERELICT_REACTOR, DERELICT_STORE,
};
use crate::game::grid::{Grid, GridId, GridOwner, GridTransform, Grids};
use crate::game::level::{Level, Levels};
use crate::game::power::fuel::ReactorFuel;
use crate::game::spawn_with_id;
use crate::game::world::{Decoration, Position, TileKind, TileMap, Underlay};

type Tile = (u16, u16);

/// A hull: its plan and what stands in it.
pub struct Hulk {
    pub plan: Plan,
    /// A hole in the hull, and the room it empties, `(min, max)` corners
    /// included: vacuum from the start.
    pub breach: Option<(Tile, (Tile, Tile))>,
    /// Where its reactor, out of fuel, stands.
    pub reactor: Tile,
    /// Where a raider waits, if one does.
    pub raider: Tile,
}

const fn plan(rows: &'static [&'static str]) -> Plan {
    Plan {
        origin: (0, 0),
        rows,
    }
}

/// The derelicts there are; the first is the demo's.
pub const WRECKS: [Hulk; 3] = [
    Hulk {
        plan: DERELICT_PLAN,
        breach: Some((DERELICT_BREACH, DERELICT_STORE)),
        reactor: DERELICT_REACTOR,
        raider: DERELICT_RAIDER,
    },
    // A freighter: its cabin west, one big hold.
    Hulk {
        plan: plan(&[
            "##############",
            "#=^==#==^====#",
            "#=..=#=..S..=#",
            "#=..=+=..S..=#",
            "#=..=#=.....=A",
            "#====#=..S..=#",
            "#=..=#=..S..=#",
            "#=v==#==v====#",
            "##############",
        ]),
        breach: None,
        reactor: (3, 6),
        raider: (2, 3),
    },
    // A courier: holed in its cabin, a small hold.
    Hulk {
        plan: plan(&[
            "###########",
            "#=^=#=^===#",
            "#=..#=..S=#",
            "#=S.+=...=A",
            "#=..#=..S=#",
            "#=v=#=v===#",
            "###########",
        ]),
        breach: Some(((0, 3), ((1, 1), (3, 5)))),
        reactor: (6, 4),
        raider: (7, 2),
    },
];

/// What calls for help: nobody aboard, yet.
pub const BEACON: Hulk = Hulk {
    plan: plan(&["#######", "#=^===#", "#=...=A", "#==v==#", "#######"]),
    breach: None,
    reactor: (2, 2),
    raider: (3, 2),
};

/// An enemy's base: nobody there, yet.
pub const OUTPOST: Hulk = Hulk {
    plan: plan(&[
        "#############",
        "#=^===#=^===#",
        "#=...=#=...=#",
        "#=...=+=...=#",
        "#=...=#=...=A",
        "#=...=#=...=#",
        "#=...=#=...=#",
        "#==v==#==v==#",
        "#############",
    ]),
    breach: None,
    reactor: (2, 4),
    raider: (3, 3),
};

impl Hulk {
    /// Its tiles.
    pub fn build(&self) -> TileMap {
        let rows = self.plan.rows;
        let mut map = TileMap::filled(rows[0].len() as u16, rows.len() as u16, TileKind::Floor);
        map.set_underlay(Underlay::Space);
        self.plan.draw(&mut map);
        if let Some(((x, y), _)) = self.breach {
            let _ = map.set_tile(x, y, TileKind::Space);
        }
        map
    }

    /// Its one level: full of air but for what its breach empties.
    fn level(&self) -> Level {
        let mut level = Level::new(self.build());
        level.atmos = Atmosphere::new_filled(&level.tile_map);
        if let Some((_, ((x0, y0), (x1, y1)))) = self.breach {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let _ = level.atmos.set_mix(x, y, GasMix::empty());
                }
            }
        }
        level
    }

    /// Put it at `transform` in `sector`, nobody's, called `name`, with its
    /// reactor and its (empty) storage units; `anchored` or drifting.
    pub fn place(
        &self,
        world: &mut World,
        grids: &mut Grids,
        (sector, transform): (SectorId, GridTransform),
        name: &str,
        anchored: bool,
    ) -> GridId {
        let id = grids.spawn_grid(Levels::single(self.level()), transform, anchored);
        let reactor = Position::new(id, self.reactor.0, self.reactor.1, 0);
        spawn_with_id(world, (reactor, Decoration { kind: 1 }, ReactorFuel(0)));
        if let Some(grid) = grids.get_mut(id) {
            grid.sector = sector;
            grid.owner = GridOwner::Neutral;
            grid.name = name.to_string();
            fit_out(world, grid);
        }
        id
    }

    /// Where its raider waits, on grid `id`.
    pub fn raider_at(&self, id: GridId) -> Position {
        Position::new(id, self.raider.0, self.raider.1, 0)
    }
}

/// Turn what is on `grid` to where it can be used from, and give its
/// storage tiles their units.
pub(crate) fn fit_out(world: &mut World, grid: &mut Grid) {
    crate::game::front::turn_grid_to_open(world.resource(), grid);
    crate::game::storage::spawn_units_on(world, grid);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hulk_is_whole_with_its_port_east_and_room_for_what_is_in_it() {
        for hulk in WRECKS.iter().chain([&BEACON, &OUTPOST]) {
            let rows = hulk.plan.rows;
            assert!(rows.iter().all(|r| r.len() == rows[0].len()), "{rows:?}");
            let map = hulk.build();
            let ports: Vec<_> = (0..map.height())
                .filter(|&y| map.tile(map.width() - 1, y) == Some(TileKind::Airlock))
                .collect();
            assert_eq!(ports.len(), 1, "{rows:?}");
            for (x, y) in [hulk.reactor, hulk.raider] {
                assert_eq!(map.tile(x, y), Some(TileKind::Floor), "{rows:?}");
            }
            assert_ne!(hulk.reactor, hulk.raider);
        }
    }
}
