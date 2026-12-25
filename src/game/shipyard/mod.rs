//! The player's own ships (see docs/design/ships.md): built at a dock, out
//! of a frame, and launched.
//!
//! A **ship frame** ([`TileKind::ShipFrame`]) is planned and built like
//! anything else, on the Space tile outside a free airlock of the player's
//! ([`fits`]). Once built, [`shipyard_system`] turns it into a grid of its
//! own ([`frame`]), docked there: an airlock between two walls with floor
//! behind it, on a map of space with room for the rest. From then on it is
//! built on as any grid is.
//!
//! Until it is launched ([`launch`]) it is `unfinished`
//! ([`crate::game::grid::Grid::unfinished`]): it can't undock or fly. Taken
//! down to the last tile, it is gone.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::activity::other as news;
use crate::game::allegiance::allegiance_of;
use crate::game::atmosphere::Atmosphere;
use crate::game::collapse::ChangedTiles;
use crate::game::defs::Defs;
use crate::game::dock::{self, port_normal, DockLink, PortRef};
use crate::game::grid::{GridId, GridOwner, GridTransform, Grids};
use crate::game::level::{Level, Levels};
use crate::game::people::people;
use crate::game::schedule::with_grids;
use crate::game::spacewalk::is_outside;
use crate::game::systems::settle_changed_tile;
use crate::game::visitors::vanish;
use crate::game::world::{Path, Position, TileKind, TileMap, TileState, Underlay};

pub mod launch;

/// Why a ship being built doesn't leave.
pub const NOT_LAUNCHED: &str = "Not launched yet";

/// The space a ship's map has round what can be built, as the shuttle's
/// does: room to go outside.
const MARGIN: u16 = 2;

/// How deep a frame is, and how far it reaches to either side of its
/// airlock.
const DEPTH: i32 = 2;
const SIDE: i32 = 1;

/// How near the airlock someone outside stands to be taken aboard when the
/// frame closes it.
const NEAR: u16 = 4;

/// The free airlock a frame at `at` would dock to: one it is outside of,
/// with nothing where the frame goes.
fn port_for(grids: &Grids, at: Position) -> Option<PortRef> {
    let map = &grids.get(at.grid)?.level(at.z)?.tile_map;
    let beside = crate::game::heading::Heading::ALL.into_iter();
    let port = beside.filter_map(|way| at.faced(way)).find_map(|(x, y)| {
        let normal = port_normal(map, x, y)?;
        let port = PortRef {
            grid: at.grid,
            tile: (x, y),
            z: at.z,
            normal,
        };
        (step((x, y), normal, 1, 0) == Some(at.xy())).then_some(port)
    })?;
    let free = grids.docks.link_at(port.position()).is_none();
    let clear = (1..=DEPTH).all(|out| {
        (-SIDE..=SIDE).all(|side| {
            let to = step(port.tile, port.normal, out, side);
            to.is_some_and(|(x, y)| map.tile(x, y) == Some(TileKind::Space))
        })
    });
    (free && clear).then_some(port)
}

/// The tile `out` out from `from` along `normal` and `side` to its side.
fn step(from: (u16, u16), normal: (i8, i8), out: i32, side: i32) -> Option<(u16, u16)> {
    let (nx, ny) = (i32::from(normal.0), i32::from(normal.1));
    let x = i32::from(from.0) + nx * out - ny * side;
    let y = i32::from(from.1) + ny * out + nx * side;
    Some((u16::try_from(x).ok()?, u16::try_from(y).ok()?))
}

/// Whether a ship frame can go on `at`: outside a free airlock of the
/// player's, with room for it, and no other ship there.
pub fn fits(grids: &Grids, defs: &Defs, at: Position) -> bool {
    let ours = grids.get(at.grid).is_some_and(|g| g.owner.is_player());
    ours && port_for(grids, at).is_some() && !crate::game::spacewalk::covered(grids, defs, at)
}

/// Shipyard system: makes a ship of every frame built this tick, and takes
/// away the ships that were taken down whole. Runs after `work_system`.
pub fn shipyard_system(world: &mut World) {
    let changed = world.get_resource::<ChangedTiles>();
    let changed: Vec<Position> = changed.map_or(Vec::new(), |c| c.0.clone());
    if changed.is_empty() {
        return;
    }
    with_grids(world, |world, grids| {
        for &at in &changed {
            let kind = tile(grids, at);
            if kind == Some(TileKind::ShipFrame) {
                put_out(world, grids, at);
            }
        }
        let mut on: Vec<GridId> = changed.iter().map(|at| at.grid).collect();
        on.sort_unstable();
        on.dedup();
        for id in on {
            if grids.get(id).is_some_and(|g| g.unfinished && is_bare(g)) {
                grids.docks.remove(id);
                vanish(world, grids, id);
            }
        }
    });
}

fn tile(grids: &Grids, at: Position) -> Option<TileKind> {
    grids.get(at.grid)?.level(at.z)?.tile_map.tile(at.x, at.y)
}

/// Whether nothing of `grid` is left.
fn is_bare(grid: &crate::game::grid::Grid) -> bool {
    let gone = |k: &TileKind| matches!(k, TileKind::Space | TileKind::Open);
    let mut levels = grid.levels.iter();
    levels.all(|(_, l)| l.tile_map.cells().0.iter().all(gone))
}

/// Make a ship of the frame built at `at`, docked to the airlock there.
/// What it was built from is left there when that can't be any more.
fn put_out(world: &mut World, grids: &mut Grids, at: Position) {
    let map = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z));
    if let Some(level) = map {
        let _ = level.tile_map.set_tile(at.x, at.y, TileKind::Space);
        level.atmos.notify_tile_change();
        settle_changed_tile(world, &mut level.tile_map, at);
    }
    let docked = port_for(grids, at).is_some_and(|port| frame(world, grids, port).is_some());
    if !docked {
        let defs = world.resource::<Defs>();
        let cost = defs.structure_cost(crate::game::construction::Structure::ShipFrame);
        let cost = cost.to_vec();
        for (item, count) in cost {
            crate::game::equipment::stock::put_down(world, at, item, count);
        }
    }
}

/// Put a new ship's frame out, docked to `port`.
fn frame(world: &mut World, grids: &mut Grids, port: PortRef) -> Option<GridId> {
    let size = world.resource::<Defs>().flight.ship_size + 2 * MARGIN;
    let normal = (-port.normal.0, -port.normal.1);
    // Its airlock in the middle of the side towards the station.
    let edge = |n: i8| match n {
        1 => size - 1 - MARGIN,
        -1 => MARGIN,
        _ => size / 2,
    };
    let tile = (edge(normal.0), edge(normal.1));
    let map = draw(size, tile, port.normal)?;
    let mut level = Level::new(map);
    level.atmos = Atmosphere::new(size, size);
    let up = grids.get(port.grid)?;
    let (sector, at) = (up.sector, up.transform);
    let (name, pose) = (new_name(world, grids), GridTransform { ..at });
    let id = grids.spawn_grid(Levels::single(level), pose, false);
    let ship = grids.get_mut(id)?;
    ship.sector = sector;
    ship.owner = GridOwner::Player;
    ship.name.clone_from(&name);
    ship.unfinished = true;
    let child = PortRef {
        grid: id,
        tile,
        z: 0,
        normal,
    };
    if dock::join(grids, DockLink::new(port, child)).is_err() {
        grids.remove(id);
        return None;
    }
    if let Some(ship) = grids.get_mut(id) {
        ship.previous_transform = ship.transform;
    }
    take_aboard(world, grids, port, child);
    news::ship_begun(world, child.position(), &name);
    Some(id)
}

/// A frame's map: its airlock at `port`, sealed, a wall either side, and
/// floor behind them, going `inward`.
fn draw(size: u16, port: (u16, u16), inward: (i8, i8)) -> Option<TileMap> {
    let mut map = TileMap::filled(size, size, TileKind::Space);
    map.set_underlay(Underlay::Space);
    for y in 0..size {
        for x in 0..size {
            map.set_subfloor(x, y, false).ok()?;
        }
    }
    for depth in 0..DEPTH {
        for side in -SIDE..=SIDE {
            let (x, y) = step(port, inward, depth, side)?;
            let kind = match (depth, side) {
                (0, 0) => TileKind::Airlock,
                (0, _) => TileKind::Wall,
                _ => TileKind::Floor,
            };
            map.set_tile(x, y, kind).ok()?;
            map.set_subfloor(x, y, true).ok()?;
        }
    }
    let sealed = TileState::Airlock { sealed: true };
    map.set_state(port.0, port.1, sealed).ok()?;
    Some(map)
}

/// Whoever of the player's is out on the hull `port` is in and would have no
/// way back in goes aboard the new ship: those near the airlock, and all of
/// them when it was the last free one.
fn take_aboard(world: &mut World, grids: &Grids, port: PortRef, child: PortRef) {
    let Some(grid) = grids.get(port.grid) else {
        return;
    };
    let last = !grid.levels.iter().any(|(z, level)| {
        let mut ports = dock::ports(&level.tile_map).into_iter();
        ports.any(|((x, y), _)| {
            let at = Position::new(port.grid, x, y, z);
            grids.docks.link_at(at).is_none()
        })
    });
    let near = |at: Position| {
        at.z == port.z && at.x.abs_diff(port.tile.0).max(at.y.abs_diff(port.tile.1)) <= NEAR
    };
    let out: Vec<Entity> = people(world)
        .filter(|who| allegiance_of(world, who.id()).is_player())
        .filter(|who| {
            let at = who.get::<Position>();
            at.is_some_and(|&at| {
                at.grid == port.grid && is_outside(grids, at) && (last || near(at))
            })
        })
        .map(|who| who.id())
        .collect();
    let floor = |side: i32| step(child.tile, port.normal, 1, side);
    let places: Vec<(u16, u16)> = [0, 1, -1].into_iter().filter_map(floor).collect();
    for (who, &(x, y)) in out.into_iter().zip(places.iter().cycle()) {
        world.entity_mut(who).insert(child.position().with_xy(x, y));
        if let Some(mut path) = world.get_mut::<Path>(who) {
            path.0.clear();
        }
    }
}

/// The first name of `flight.ron` no ship has; numbered once they run out.
fn new_name(world: &World, grids: &Grids) -> String {
    let names = &world.resource::<Defs>().flight.ship_names;
    let taken = |name: &str| grids.iter().any(|g| g.name == name);
    let free = names.iter().find(|n| !taken(n)).cloned();
    free.unwrap_or_else(|| {
        let numbered = (1..).map(|n| format!("Ship {n}"));
        numbered.into_iter().find(|n| !taken(n)).unwrap_or_default()
    })
}

#[cfg(test)]
mod tests;
