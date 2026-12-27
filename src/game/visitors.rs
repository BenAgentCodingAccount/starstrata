//! Ships of others that come to one of the player's stations, dock and fly
//! off again: raiders' crafts ([`crate::game::raid`]) and traders
//! ([`crate::game::trade`]). They come in straight off the airlock they dock
//! at, and leave the same way.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::allegiance::allegiance_of;
use crate::game::dock::{self, DockLink};
use crate::game::equipment::{despawn_tree, Contents, Equipment};
use crate::game::grid::{
    GridId, GridTransform, GridVelocity, Grids, TRANSFORM_UNITS_PER_TILE as TILE,
};
use crate::game::people::people;
use crate::game::read;
use crate::game::systems::undock_ship;
use crate::game::trig::{angle_delta, rotate};
use crate::game::world::{Path, Position};

/// Where a visitor flies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Course {
    /// To this many tiles straight out from where it docks; 0 is there.
    To(u16),
    /// Straight off from it.
    Away,
}

/// Give `ship` its velocity on its `course` by `link`, at `speed` at most.
/// The flight system moves it.
pub(crate) fn steer(
    grids: &mut Grids,
    ship: GridId,
    link: &DockLink,
    (course, speed): (Course, i64),
) {
    if !together(grids, ship, link) {
        return;
    }
    let way = match course {
        Course::To(tiles) => towards(grids, ship, off(grids, link, tiles), speed),
        Course::Away => outward(grids, link, speed).map(|(x, y)| GridVelocity { x, y, angle: 0 }),
    };
    if let (Some(velocity), Some(ship)) = (way, grids.get_mut(ship)) {
        ship.velocity = velocity;
    }
}

/// How long flying `tiles` away takes at `speed`, in ticks.
pub(crate) fn ticks_away(tiles: u16, speed: i64) -> u16 {
    let ticks = i64::from(tiles) * TILE / speed;
    u16::try_from(ticks).unwrap_or(u16::MAX).max(1)
}

/// Where the craft of `link` is when docked, moved `tiles` straight out.
pub(crate) fn off(grids: &Grids, link: &DockLink, tiles: u16) -> Option<GridTransform> {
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

/// The velocity that takes `ship` towards `to`, at most `speed`.
fn towards(
    grids: &Grids,
    ship: GridId,
    to: Option<GridTransform>,
    speed: i64,
) -> Option<GridVelocity> {
    let to = to?;
    let at = grids.get(ship)?.transform;
    let (x, y) = at_most((to.x - at.x, to.y - at.y), speed);
    Some(GridVelocity {
        x,
        y,
        angle: angle_delta(at.angle, to.angle),
    })
}

/// The way `(dx, dy)`, cut to `most` long.
pub(crate) fn at_most((dx, dy): (i64, i64), most: i64) -> (i64, i64) {
    let far = (i128::from(dx).pow(2) + i128::from(dy).pow(2)).isqrt() as i64;
    let part = |d: i64| match far > most {
        true => (i128::from(d) * i128::from(most) / i128::from(far)) as i64,
        false => d,
    };
    (part(dx), part(dy))
}

/// Whether `ship` and what it docks to by `link` are in one sector still.
pub(crate) fn together(grids: &Grids, ship: GridId, link: &DockLink) -> bool {
    let target = link.parent.grid;
    grids.get(ship).is_some()
        && grids.get(target).is_some()
        && grids.sector_of(ship) == grids.sector_of(target)
}

/// Whether the way in is a port a ship can dock at.
pub(crate) fn is_port(grids: &Grids, link: &DockLink) -> bool {
    let at = link.parent;
    grids
        .get(at.grid)
        .and_then(|g| g.level(at.z))
        .and_then(|l| dock::port_normal(&l.tile_map, at.tile.0, at.tile.1))
        == Some(at.normal)
}

/// Undock `ship`, sealing both airlocks: whoever of the player's is in it
/// or in the way is put off, inside the station.
pub(crate) fn cast_off(world: &mut World, grids: &mut Grids, ship: GridId, link: &DockLink) {
    let port = link.parent;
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
        if at == link.child.position() && raider {
            off.push((person.id(), at.with_xy(at.x, at.y + 1)));
        } else if at == port.position() || (at.grid == ship && !raider) {
            off.push((person.id(), inside));
        }
    }
    for (who, to) in off {
        world.entity_mut(who).insert(to);
        if let Some(mut path) = world.get_mut::<Path>(who) {
            path.0.clear();
        }
    }
    undock_ship(world, grids, ship);
}

/// `ship` and all in it are gone.
pub(crate) fn vanish(world: &mut World, grids: &mut Grids, ship: GridId) {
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
