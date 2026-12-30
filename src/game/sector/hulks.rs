//! Hulls standing or drifting at a site: derelicts, outposts and beacons.
//! Each is one level from a floor plan, with a reactor; it
//! has fuel only where somebody lives. They all have their port on the east side, where a
//! shuttle docks unturned, as at the station.

use bevy_ecs::world::World;

use super::SectorId;
use crate::game::atmosphere::{Atmosphere, GasMix};
use crate::game::defs::Defs;
use crate::game::demo_scene::plan::Plan;
use crate::game::demo_scene::{
    slant_hull, DERELICT_BREACH, DERELICT_PLAN, DERELICT_RAIDER, DERELICT_REACTOR, DERELICT_STORE,
};
use crate::game::farming::{grown, Tray};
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
    /// Where its reactor stands.
    pub reactor: Tile,
    /// The fuel in that.
    pub fuel: u32,
    /// Where the people in it are, if any, the first of them first.
    pub posts: &'static [Tile],
    /// What a wreck of it always holds, besides what chance puts there:
    /// `(item kind, count)`.
    pub cargo: &'static [(u16, u16)],
    /// The crops in its hydroponics trays, ripe, one after another.
    pub crops: &'static [u16],
}

const fn plan(rows: &'static [&'static str]) -> Plan {
    Plan {
        origin: (0, 0),
        rows,
    }
}

/// The derelicts there are; the first is the demo's.
pub const WRECKS: [Hulk; 6] = [
    Hulk {
        plan: DERELICT_PLAN,
        breach: Some((DERELICT_BREACH, DERELICT_STORE)),
        reactor: DERELICT_REACTOR,
        fuel: 0,
        posts: &[DERELICT_RAIDER],
        cargo: &[],
        crops: &[],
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
        fuel: 0,
        posts: &[(2, 3)],
        cargo: &[],
        crops: &[],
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
        fuel: 0,
        posts: &[(7, 2)],
        cargo: &[],
        crops: &[],
    },
    // A hospital ship: its engine room west, the ward, its stores by the port.
    Hulk {
        plan: plan(&[
            "##################",
            "#=^==%=^====%=^==#",
            "#=..=#=.B.B=#=..=#",
            "#=...+=.....+=..=#",
            "#=..=#=.i.i=#=..=A",
            "#====#=.X.Q=#=.S=#",
            "#=..=#=.....#=.S=#",
            "#=..=#=Z.Z.=#=.S=#",
            "#=v==#=v====#=v==#",
            "##################",
        ]),
        breach: None,
        reactor: (2, 6),
        fuel: 0,
        posts: &[(8, 6)],
        cargo: &[(59, 1), (75, 1), (62, 2), (53, 5)],
        crops: &[],
    },
    // A mining barge: its ore hold is holed, between the port and the cabin.
    Hulk {
        plan: plan(&[
            "####################",
            "#=^==%=^=====%=^===#",
            "#=...#=.S..S.#=...=#",
            "#=...+=......+=...=#",
            "#=...#=.S..S.#=.N.=A",
            "#=b..#=......#=...=#",
            "#=b..#=.S..S.#=...=#",
            "#=v==#=v=====%=v===#",
            "####################",
        ]),
        breach: Some(((9, 0), ((6, 1), (12, 7)))),
        reactor: (2, 2),
        fuel: 0,
        posts: &[(16, 3)],
        cargo: &[(111, 1), (96, 12), (105, 20), (97, 4)],
        crops: &[],
    },
    // A farm ship: what was growing is still in its trays, for now.
    Hulk {
        plan: plan(&[
            "#################",
            "#=^==%==^====%^=#",
            "#=..=#=p.p.p=#=.#",
            "#=..=#=p.p.p=#=.#",
            "#=..=+=p.p.p=+=.A",
            "#=b.=#=p.p.p=#=.#",
            "#=b.=#=S....S#=S#",
            "#=v==%==v====%v=#",
            "#################",
        ]),
        breach: None,
        reactor: (2, 2),
        fuel: 0,
        posts: &[(8, 3)],
        cargo: &[(128, 4), (118, 10)],
        crops: &[1, 2, 3, 4],
    },
];

/// What calls for help: a lifeboat, its people waiting.
pub const BEACON: Hulk = Hulk {
    plan: plan(&[
        "##########",
        "#=^==%=^=#",
        "#=..b#=.=#",
        "#=...+=.=A",
        "#=..b#=.=#",
        "#=v==#=v=#",
        "##########",
    ]),
    breach: None,
    reactor: (2, 2),
    fuel: 1_000,
    posts: &[(4, 3), (3, 4), (3, 5)],
    cargo: &[],
    crops: &[],
};

/// Enemies' bases: powered, with their stores and those who hold them.
pub const OUTPOSTS: [Hulk; 3] = [
    // Its reactor and bunks west, the store south, a hall to the port.
    Hulk {
        plan: plan(&[
            "#################",
            "#=^===%=^===%=^=#",
            "#=...=#b...=#=.=#",
            "#=...=#b...=#=.=#",
            "#=...=+=...=+=.=#",
            "#=...=#b...=#=.=A",
            "#%#+###b...=#=.=#",
            "#=...=####+%#=.=#",
            "#=S.S=#S...=#=.=#",
            "#=S.S=#S..S=#=v=#",
            "#==v==#==v==#####",
            "#################",
        ]),
        breach: None,
        reactor: (2, 2),
        fuel: OUTPOST_FUEL,
        posts: &[(14, 3), (9, 3), (10, 5), (14, 8), (9, 8), (3, 7)],
        cargo: &[],
        crops: &[],
    },
    // One long store, the bunks behind it.
    Hulk {
        plan: plan(&[
            "###############",
            "#=^==%=^====^=#",
            "#=...#=......=#",
            "#=...+=.S.S..=#",
            "#=...#=.S.S..=#",
            "#=b..#=......=A",
            "#=b..#=.S.S..=#",
            "#=b..+=.S.S..=#",
            "#==v=#====v===#",
            "###############",
        ]),
        breach: None,
        reactor: (2, 2),
        fuel: OUTPOST_FUEL,
        posts: &[(12, 3), (12, 7), (9, 5), (7, 2), (3, 6), (4, 3)],
        cargo: &[],
        crops: &[],
    },
    // A stronghold: a guarded hall, and two doors to anything worth having.
    Hulk {
        plan: plan(&[
            "###################",
            "#=^===%=^====%=^==#",
            "#=....#=bbb..#=..=#",
            "#=....+=.....+=..=#",
            "#=....#=.TT..#=..=#",
            "#%##+##%##+###%#+##",
            "#=....#=.....#=..=#",
            "#=S.S.#=S.S..+=..=A",
            "#=....+=.....#=..=#",
            "#=S.S.#=S.S..#=..=#",
            "#=v===%=v====%=v==#",
            "###################",
        ]),
        breach: None,
        reactor: (2, 2),
        fuel: OUTPOST_FUEL,
        posts: &[(15, 7), (15, 3), (9, 6), (11, 8), (9, 3), (3, 8)],
        cargo: &[],
        crops: &[],
    },
];

/// What is in an outpost's reactor: about half of what it takes.
const OUTPOST_FUEL: u32 = 18_000;

impl Hulk {
    /// Its tiles.
    pub fn build(&self) -> TileMap {
        let rows = self.plan.rows;
        let mut map = TileMap::filled(rows[0].len() as u16, rows.len() as u16, TileKind::Floor);
        map.set_underlay(Underlay::Space);
        self.plan.draw(&mut map);
        slant_hull(&mut map);
        if let Some(((x, y), _)) = self.breach {
            let _ = map.set_tile(x, y, TileKind::Space);
        }
        map
    }

    /// Its one level: full of air but for what its breach empties, its
    /// trays planted.
    fn level(&self, defs: &Defs) -> Level {
        let mut level = Level::new(self.build());
        level.atmos = Atmosphere::new_filled(&level.tile_map);
        if let Some((_, ((x0, y0), (x1, y1)))) = self.breach {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let _ = level.atmos.set_mix(x, y, GasMix::empty());
                }
            }
        }
        let trays = self.plan.tiles().filter(|&(_, _, c)| c == 'p');
        for ((x, y, _), &crop) in trays.zip(self.crops.iter().cycle()) {
            let tray = Tray {
                sow: Some(crop),
                plant: grown(&defs.crops, crop, 1000),
                water: defs.crops.tray.holds_ml,
                done: 0,
            };
            level.trays.insert((x, y), tray);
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
        let id = grids.spawn_grid(
            Levels::single(self.level(world.resource())),
            transform,
            anchored,
        );
        let reactor = Position::new(id, self.reactor.0, self.reactor.1, 0);
        spawn_with_id(
            world,
            (reactor, Decoration { kind: 1 }, ReactorFuel(self.fuel)),
        );
        if let Some(grid) = grids.get_mut(id) {
            grid.sector = sector;
            grid.owner = GridOwner::Neutral;
            grid.name = name.to_string();
            fit_out(world, grid);
        }
        id
    }

    /// Where its people are, on grid `id`.
    pub fn posts_on(&self, id: GridId) -> impl Iterator<Item = Position> {
        self.posts
            .iter()
            .map(move |&(x, y)| Position::new(id, x, y, 0))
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
    use crate::game::GameEngine;

    /// Every light where somebody lives, or did till lately, is on the
    /// reactor's power.
    #[test]
    fn outposts_and_beacons_are_lit_in_every_room() {
        for hulk in OUTPOSTS.iter().chain([&BEACON]).chain(&WRECKS[3..]) {
            let mut engine = GameEngine::new_with_test_room();
            let id = crate::game::schedule::with_grids(&mut engine.ecs, |world, grids| {
                let at = (SectorId(3), GridTransform::at_tile(0, 0, 0));
                let id = hulk.place(world, grids, at, "Outpost", true);
                let mut reactors = world.query::<&mut ReactorFuel>();
                reactors.iter_mut(world).for_each(|mut f| f.0 = 1_000);
                id
            });
            engine.tick();
            engine.tick();
            let light = &engine.grids().get(id).unwrap().level(0).unwrap().light;
            for (y, row) in (0..).zip(hulk.plan.rows) {
                for (x, _) in (0..).zip(row.chars()).filter(|&(_, c)| c == '.') {
                    assert!(!light.light(x, y).is_dark(), "dark at {x}, {y}");
                }
            }
        }
    }

    #[test]
    fn every_hulk_is_whole_with_its_port_east_and_room_for_what_is_in_it() {
        for hulk in WRECKS.iter().chain([&BEACON]).chain(&OUTPOSTS) {
            let rows = hulk.plan.rows;
            assert!(rows.iter().all(|r| r.len() == rows[0].len()), "{rows:?}");
            let map = hulk.build();
            let ports: Vec<_> = (0..map.height())
                .filter(|&y| map.tile(map.width() - 1, y) == Some(TileKind::Airlock))
                .collect();
            assert_eq!(ports.len(), 1, "{rows:?}");
            let places = hulk.posts.iter().chain([&hulk.reactor]);
            for &(x, y) in places {
                assert_eq!(map.tile(x, y), Some(TileKind::Floor), "{rows:?}");
            }
            assert!(!hulk.posts.contains(&hulk.reactor));
        }
    }
}
