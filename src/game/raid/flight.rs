//! The raiders' craft on the move: coming in, cutting a way in, casting off
//! and flying away.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{raids, Raid, Stage};
use crate::game::allegiance::allegiance_of;
use crate::game::defs::Defs;
use crate::game::dock::{self, DockLink};
use crate::game::equipment::despawn_tree;
use crate::game::equipment::{Contents, Equipment};
use crate::game::grid::{
    GridId, GridTransform, GridVelocity, Grids, TRANSFORM_UNITS_PER_TILE as TILE,
};
use crate::game::people::people;
use crate::game::read;
use crate::game::systems::{put_down_near, settle_changed_tile, undock_ship};
use crate::game::trig::{angle_delta, rotate};
use crate::game::world::{Path, Position, TileKind};

/// Where the craft of `link` is when docked, moved `tiles` straight out.
pub(super) fn off(grids: &Grids, link: &DockLink, tiles: u16) -> Option<GridTransform> {
    let target = grids.get(link.parent.grid)?.transform;
    let docked = dock::compose(&target, &link.relative_transform());
    let (dx, dy) = outward(grids, link, i64::from(tiles) * TILE)?;
    Some(GridTransform {
        x: docked.x + dx,
        y: docked.y + dy,
        ..docked
    })
}

/// `far` straight out from the way in of `link`.
fn outward(grids: &Grids, link: &DockLink, far: i64) -> Option<(i64, i64)> {
    let angle = grids.get(link.parent.grid)?.transform.angle;
    let (nx, ny) = link.parent.normal;
    Some(rotate(i64::from(nx) * far, i64::from(ny) * far, angle))
}

/// Give the crafts on their way their velocity, at `speed`: straight for
/// where they dock, or straight away from it. The flight system moves them.
pub(crate) fn steer(world: &World, grids: &mut Grids) {
    let speed = world.resource::<Defs>().threats.raid.speed;
    for raid in raids(world) {
        if !together(grids, raid) {
            continue;
        }
        let way = match raid.stage {
            Stage::Coming { .. } => towards_dock(grids, raid, speed),
            Stage::Away { .. } => {
                outward(grids, &raid.link, speed).map(|(x, y)| GridVelocity { x, y, angle: 0 })
            }
            _ => None,
        };
        if let (Some(velocity), Some(ship)) = (way, grids.get_mut(raid.ship)) {
            ship.velocity = velocity;
        }
    }
}

fn towards_dock(grids: &Grids, raid: &Raid, speed: i64) -> Option<GridVelocity> {
    let to = off(grids, &raid.link, 0)?;
    let at = grids.get(raid.ship)?.transform;
    let (dx, dy) = (to.x - at.x, to.y - at.y);
    let far = (i128::from(dx).pow(2) + i128::from(dy).pow(2)).isqrt() as i64;
    let part = |d: i64| match far > speed {
        true => (i128::from(d) * i128::from(speed) / i128::from(far)) as i64,
        false => d,
    };
    Some(GridVelocity {
        x: part(dx),
        y: part(dy),
        angle: angle_delta(at.angle, to.angle),
    })
}

/// Whether the raid's craft and where it is going are in one sector still.
pub(super) fn together(grids: &Grids, raid: &Raid) -> bool {
    let (ship, target) = (raid.ship, raid.link.parent.grid);
    grids.get(ship).is_some()
        && grids.get(target).is_some()
        && grids.sector_of(ship) == grids.sector_of(target)
}

/// Whether the way in is a port the craft can dock at.
pub(super) fn is_port(grids: &Grids, raid: &Raid) -> bool {
    let at = raid.link.parent;
    grids
        .get(at.grid)
        .and_then(|g| g.level(at.z))
        .and_then(|l| dock::port_normal(&l.tile_map, at.tile.0, at.tile.1))
        == Some(at.normal)
}

/// Make an airlock of the wall at `at`: the hole they cut, sealed by theirs.
pub(super) fn cut(world: &mut World, grids: &mut Grids, at: Position) {
    let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) else {
        return;
    };
    let map = &mut level.tile_map;
    if map.set_tile(at.x, at.y, TileKind::Airlock).is_err() {
        return;
    }
    let fell = settle_changed_tile(world, map, at);
    put_down_near(world, map, at, fell);
    level.atmos.notify_tile_change();
}

/// Undock the craft, sealing both airlocks: whoever of the player's is in it
/// or in the way is put off, inside the station.
pub(super) fn cast_off(world: &mut World, grids: &mut Grids, raid: &Raid) {
    let port = raid.link.parent;
    let back = |v: u16, n: i8| v.saturating_add_signed(-i16::from(n));
    let inside = port.position().with_xy(
        back(port.tile.0, port.normal.0),
        back(port.tile.1, port.normal.1),
    );
    let mut off: Vec<(Entity, Position)> = Vec::new();
    for person in people(world) {
        let Some(&at) = person.get::<Position>() else {
            continue;
        };
        let raider = !allegiance_of(world, person.id()).is_player();
        if at == raid.link.child.position() && raider {
            off.push((person.id(), at.with_xy(at.x, at.y + 1)));
        } else if at == port.position() || (at.grid == raid.ship && !raider) {
            off.push((person.id(), inside));
        }
    }
    for (who, to) in off {
        world.entity_mut(who).insert(to);
        if let Some(mut path) = world.get_mut::<Path>(who) {
            path.0.clear();
        }
    }
    undock_ship(world, grids, raid.ship);
}

/// The craft and all in it are gone.
pub(super) fn vanish(world: &mut World, grids: &mut Grids, ship: GridId) {
    let mut aboard: Vec<Entity> = read::with::<Position>(world)
        .filter(|(_, at)| at.grid == ship)
        .map(|(e, _)| e.id())
        .collect();
    aboard.sort_unstable();
    for e in aboard {
        let worn: Vec<Entity> = world
            .get::<Equipment>(e)
            .map_or(Vec::new(), |q| q.filled().map(|(_, item)| item).collect());
        for item in worn {
            despawn_tree(world, item);
        }
        if world.get::<Contents>(e).is_some() {
            despawn_tree(world, e);
        } else {
            world.despawn(e);
        }
    }
    grids.remove(ship);
}
