//! Engines: how fast those of a ship push what it weighs.
//!
//! An engine ([`TileKind::Engine`]) hangs on the outside of a hull as a
//! mining module does ([`crate::game::mining::mount`]) and takes its power
//! the same way. All those of a ship with power push together, whichever way
//! they face: they are taken to turn their thrust, so a ship flies, strafes
//! and turns with the same share of full speed ([`Push::permille`]). Its
//! numbers are in `flight.ron`.

use crate::game::defs::{Defs, PLAIN};
use crate::game::grid::{Grid, GridId, Grids};
use crate::game::world::{Position, TileKind};

/// What a ship's engines have to push, and with what.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Push {
    /// The engines it has, and those of them with power.
    pub fitted: u32,
    pub working: u32,
    /// What those with power push.
    pub thrust: u32,
    /// What it weighs, with all that is docked to it.
    pub weight: u32,
}

impl Push {
    /// How fast it flies, in thousandths of full speed: full speed takes
    /// thrust to match the weight.
    pub fn permille(&self) -> u32 {
        let share = u64::from(self.thrust) * 1000 / u64::from(self.weight.max(1));
        share.min(1000) as u32
    }
}

/// The engines of `ship`, and whether each has power, by level and tile.
pub fn engines(ship: &Grid) -> impl Iterator<Item = (Position, bool)> + '_ {
    ship.levels.iter().flat_map(move |(z, level)| {
        let map = &level.tile_map;
        let tiles = (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y)));
        tiles
            .filter(|&(x, y)| map.tile(x, y) == Some(TileKind::Engine))
            .map(move |at| {
                let powered = level.power.powered.contains(&at);
                (Position::new(ship.id, at.0, at.1, z), powered)
            })
    })
}

/// How `ship`'s own engines push it and all that flies along with it: what
/// is docked to it, not what it is docked to.
pub fn push(grids: &Grids, defs: &Defs, ship: GridId) -> Push {
    let mut push = Push::default();
    let Some(grid) = grids.get(ship) else {
        return push;
    };
    for (_, powered) in engines(grid) {
        push.fitted += 1;
        push.working += u32::from(powered);
    }
    push.thrust = push.working * defs.flight.engine_thrust;
    let along = match grids.docks.parent_link(ship) {
        Some(_) => vec![ship],
        None => grids.docks.tree(ship),
    };
    let along = along.into_iter().filter_map(|id| grids.get(id));
    push.weight = along.map(|g| weight(defs, g)).sum();
    push
}

/// What `grid` weighs: each tile by what stands on it, and what metal that
/// is of.
fn weight(defs: &Defs, grid: &Grid) -> u32 {
    let maps = grid.levels.iter().map(|(_, level)| &level.tile_map);
    let each = maps.flat_map(|map| {
        let tiles = (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y)));
        tiles.filter_map(move |(x, y)| {
            let plain = defs.flight.weight(map.tile(x, y)?);
            Some(match map.made_top(x, y) {
                Some(made) => (plain * defs.make(Some(made)).weight + PLAIN / 2) / PLAIN,
                None => plain,
            })
        })
    });
    each.sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::defs::Defs;
    use crate::game::demo_scene::{SHUTTLE_ENGINES, SHUTTLE_HELM};
    use crate::game::sector::{transit_check, SectorId, NO_ENGINE};
    use crate::game::world::{Piloting, PlayerCommand};
    use crate::game::GameEngine;

    const SHIP: GridId = GridId(1);

    /// The demo with the player at the helm of the undocked shuttle, only
    /// the first `left` of its engines still there.
    fn with_engines(left: usize) -> GameEngine {
        let mut engine = GameEngine::new_demo_scene();
        let player = engine.player().unwrap();
        let (x, y) = SHUTTLE_HELM;
        engine.ecs.entity_mut(player).insert((
            Position::new(SHIP, x, y + 1, 0),
            Piloting::new(SHIP, 0, SHUTTLE_HELM),
        ));
        let ship = engine.grids_mut().get_mut(SHIP).unwrap();
        let map = &mut ship.level_mut(0).unwrap().tile_map;
        for &(_, (x, y)) in &SHUTTLE_ENGINES[left..] {
            map.set_tile(x, y, TileKind::Space).unwrap();
        }
        engine.enqueue(PlayerCommand::Undock);
        engine.tick();
        engine
    }

    fn pushed(engine: &GameEngine) -> Push {
        push(engine.grids(), Defs::builtin(), SHIP)
    }

    /// How far a tick of thrust to the east takes the ship.
    fn strafe(engine: &mut GameEngine) -> i64 {
        let from = engine.grids().get(SHIP).unwrap().transform.x;
        engine.enqueue(PlayerCommand::Helm {
            forward: 0,
            strafe: 1,
            turn: 0,
        });
        engine.tick();
        engine.grids().get(SHIP).unwrap().transform.x - from
    }

    #[test]
    fn the_shuttle_has_thrust_for_full_speed_and_some_to_spare() {
        let push = pushed(&with_engines(4));
        assert_eq!((push.fitted, push.working), (4, 4));
        assert_eq!(push.permille(), 1000);
        assert!(push.thrust > push.weight, "{push:?}");
        assert!(push.thrust < push.weight * 5 / 4, "{push:?}");
    }

    #[test]
    fn fewer_engines_fly_slower_and_none_not_at_all() {
        let (all, two) = (strafe(&mut with_engines(4)), strafe(&mut with_engines(2)));
        assert_eq!(all, crate::game::systems::FLIGHT_SPEED);
        assert!(two > all * 4 / 10 && two < all * 6 / 10, "{two} of {all}");
        assert_eq!(strafe(&mut with_engines(0)), 0);
    }

    #[test]
    fn an_engine_without_power_pushes_nothing() {
        let mut engine = with_engines(4);
        let ship = engine.grids_mut().get_mut(SHIP).unwrap();
        ship.level_mut(0).unwrap().power.powered.clear();
        let push = pushed(&engine);
        assert_eq!((push.fitted, push.working, push.thrust), (4, 0, 0));
    }

    #[test]
    fn a_ship_without_engines_can_not_go_to_another_site() {
        let to = SectorId(1);
        let mut engine = with_engines(0);
        let ship = engine.grids_mut().get_mut(SHIP).unwrap();
        ship.transform.x += 4000 * crate::game::TRANSFORM_UNITS_PER_TILE;
        let check = |e: &GameEngine| transit_check(&e.ecs, e.grids(), SHIP, to);
        assert_eq!(check(&engine), Err(NO_ENGINE));
    }

    #[test]
    fn a_heavier_ship_flies_slower() {
        let mut engine = with_engines(4);
        let ship = engine.grids_mut().get_mut(SHIP).unwrap();
        let map = &mut ship.level_mut(0).unwrap().tile_map;
        let before = Defs::builtin().flight.weight(TileKind::Wall);
        for y in 0..20 {
            map.set_tile(0, y, TileKind::Wall).unwrap();
            map.set_tile(14, y, TileKind::Wall).unwrap();
        }
        let push = pushed(&engine);
        assert!(push.weight >= 40 * before);
        assert!(push.permille() < 1000, "{push:?}");
    }
}
