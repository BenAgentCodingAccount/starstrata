//! The sensor console: who sits at one, for how long, and what that is
//! worth to the sensors of its grid.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{heard, powered, Powered, NO_POWER};
use crate::game::defs::{Defs, Work};
use crate::game::grid::{Grid, Grids};
use crate::game::jobs::is_bleeding;
use crate::game::orders::take_commands;
use crate::game::pawn_orders::{OrderQueue, PawnOrder};
use crate::game::schedule::{with_grids, TickCount};
use crate::game::sector::{IntelLevel, SectorMap};
use crate::game::skills::{self, Amount};
use crate::game::systems::notify;
use crate::game::workplace::{faced, has_site, let_go, level_of, workers};
use crate::game::world::{PlayerCommand, Position, TileKind, WorkingOn};

/// Whether the sensors of `grid` hear something nobody knows the kind of: a
/// reason to sit at its consoles by oneself.
pub fn has_work(map: &SectorMap, defs: &Defs, grid: &Grid) -> bool {
    let mut contacts = map
        .sites
        .iter()
        .filter(|s| s.intel == IntelLevel::Blip)
        .peekable();
    if contacts.peek().is_none() {
        return false;
    }
    let on: Vec<Powered> = powered(grid).collect();
    contacts.any(|site| heard(map, defs, &on, grid.sector, site) > 0)
}

/// Whether someone could be at the sensor console at `at` now: it has
/// power and is the player's. With nothing to work out they keep watch.
pub fn is_ready(grids: &Grids, at: Position) -> bool {
    let grid = grids.get(at.grid).filter(|g| g.owner.is_player());
    is_console(grids, at) && grid.is_some()
}

/// Whether there is a sensor console with power at `at`.
fn is_console(grids: &Grids, at: Position) -> bool {
    level_of(grids, at).is_some_and(|l| {
        l.tile_map.tile(at.x, at.y) == Some(TileKind::SensorConsole)
            && l.power.powered.binary_search(&at.xy()).is_ok()
    })
}

/// The sensor consoles of `grid` that have power, by level and tile.
pub fn working_consoles(grid: &Grid) -> impl Iterator<Item = Position> + '_ {
    let consoles = powered(grid).filter(|p| p.kind == TileKind::SensorConsole);
    consoles.map(|p| p.at)
}

/// The consoles of the player's with something to do at them, by grid,
/// level and tile.
pub fn ready_consoles(world: &World, grids: &Grids) -> Vec<Position> {
    let (map, defs) = (world.resource::<SectorMap>(), world.resource::<Defs>());
    let mut found = Vec::new();
    for grid in grids.iter().filter(|g| g.owner.is_player()) {
        let consoles: Vec<Position> = working_consoles(grid).collect();
        if !consoles.is_empty() && has_work(map, defs, grid) {
            found.extend(consoles);
        }
    }
    found
}

/// `who` sits down at the sensor console they face. Whether there was
/// anything to do there; if not, they are told why.
pub fn tend(world: &mut World, grids: &Grids, who: Entity) -> bool {
    let Some(at) = faced(world, grids, who, TileKind::SensorConsole) else {
        return false;
    };
    let why = if !is_console(grids, at) {
        NO_POWER
    } else if has_site(world, at) || !is_ready(grids, at) {
        "It can't be used now"
    } else {
        world.entity_mut(who).insert(WorkingOn(at));
        notify(world, who, "At the sensor console");
        return true;
    };
    notify(world, who, why);
    false
}

/// Carries out [`PlayerCommand::ManSensors`]. Runs with the other uses of
/// what is ahead, before anyone's work.
pub fn tend_system(world: &mut World) {
    let orders = take_commands(world, |c| matches!(c, PlayerCommand::ManSensors));
    for order in orders {
        with_grids(world, |world, grids| tend(world, grids, order.actor));
    }
}

/// How good the best of those at the consoles among `on` is at it, in
/// percent; `None` with nobody there.
pub(super) fn best_at_consoles(world: &World, on: &[Powered]) -> Option<u32> {
    let consoles = on.iter().filter(|p| p.kind == TileKind::SensorConsole);
    let crew = consoles.flat_map(|p| workers(world, p.at));
    let rates = crew.map(|who| skills::rate(world, who, Work::Sensors));
    rates.max()
}

/// Everyone at a console learns. Those who came by themselves get up at the
/// end of a shift or with nothing left to work out, everyone with no power.
pub(super) fn staff(world: &mut World, grids: &Grids, map: &SectorMap) {
    let consoles: Vec<Position> = crate::game::read::with::<WorkingOn>(world)
        .map(|(_, on)| on.0)
        .filter(|&at| {
            let level = level_of(grids, at);
            level.is_some_and(|l| l.tile_map.tile(at.x, at.y) == Some(TileKind::SensorConsole))
        })
        .collect();
    if consoles.is_empty() {
        return;
    }
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let defs = world.resource::<Defs>();
    let shift_over = (tick + 1).is_multiple_of(defs.sensors.shift_ticks);
    let learns = (tick + 1).is_multiple_of(defs.sensors.practice_ticks);
    let mut consoles: Vec<(Position, bool, bool)> = consoles
        .into_iter()
        .map(|at| {
            let grid = grids.get(at.grid).filter(|g| g.owner.is_player());
            let busy = grid.is_some_and(|g| has_work(map, defs, g));
            (at, is_ready(grids, at), busy)
        })
        .collect();
    consoles.sort_unstable_by_key(|(at, ..)| (at.grid, at.z, at.y, at.x));
    consoles.dedup();
    for (at, works, busy) in consoles {
        if has_site(world, at) {
            continue;
        }
        if learns {
            for who in workers(world, at) {
                skills::practise(world, who, Work::Sensors, Amount::Done);
            }
        }
        if !works {
            let_go(world, at);
        } else {
            for who in workers(world, at) {
                if gets_up(world, who, at, (shift_over, busy)) {
                    world.entity_mut(who).remove::<WorkingOn>();
                }
            }
        }
    }
}

/// Whether `who`, at the console at `at`, has something better to do: orders
/// to be elsewhere, or, if they came by themselves or have more orders after
/// this, the end of a shift. Those who came by themselves also go once there
/// is nothing to be `busy` with. A wound too, unless
/// they were sent. Only the possessed stay as long as they like: someone
/// whose job was dropped, or whom the player let go of, came by themselves.
fn gets_up(world: &World, who: Entity, at: Position, (shift_over, busy): (bool, bool)) -> bool {
    if let Some(queue) = world.get::<OrderQueue>(who) {
        let sent = queue.orders.front() == Some(&PawnOrder::ManSensors(at));
        return !sent || (shift_over && queue.orders.len() > 1);
    }
    !crate::game::sleep::is_possessed(world, who)
        && (shift_over || !busy || is_bleeding(world, who))
}
