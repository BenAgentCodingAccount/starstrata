//! Raids: a ship full of armed people comes for one of the player's
//! stations, docks at a free airlock or cuts through the outer wall, and
//! they come aboard (`docs/design/raids.md`). Numbers: `threats.ron`.
//!
//! [`launch`] picks the way in ([`entry`]) and puts the ship ([`craft`]) out
//! in space, straight off it. Each tick [`steer`], called by the flight
//! system before anything moves, gives it its velocity, so it stops at
//! contact as any ship does; then [`raid_system`] docks it once it is
//! there. Once aboard, the raiders are the combat AI's
//! ([`crate::game::ai`]), like any others.

use bevy_ecs::system::Resource;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::activity::other as news;
use crate::game::ai::raiders::RAIDER_FACTION;
use crate::game::defs::Defs;
use crate::game::dock::{self, DockLink};
use crate::game::grid::{GridId, GridOwner, GridTransform, GridVelocity, Grids};
use crate::game::medical::is_downed;
use crate::game::persist_index::by_id;
use crate::game::rng::SimRng;
use crate::game::schedule::with_grids;
use crate::game::systems::{put_down_near, settle_changed_tile};
use crate::game::trig::angle_delta;
use crate::game::world::{Position, TileKind};

mod craft;
mod entry;

pub use craft::{CRAFT_NAME, MOST};

/// The raids under way, oldest first. Saved.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raids(pub Vec<Raid>);

/// One raid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raid {
    /// Its ship.
    pub ship: GridId,
    /// How the ship docks: `link.parent` is the way in, an airlock or a wall
    /// that will be one.
    pub link: DockLink,
    /// The raiders, by `PersistId`.
    pub crew: Vec<u64>,
    pub stage: Stage,
}

/// How far a raid is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    /// On its way; for how many ticks something has been in its way.
    Coming { stuck: u16 },
    /// At the wall, cutting: ticks left.
    Cutting { left: u16 },
    /// Docked.
    Aboard,
}

/// Something in the way this long, and the raiders give up.
const GIVE_UP_TICKS: u16 = 300;

/// The raids under way.
pub fn raids(world: &World) -> &[Raid] {
    world.get_resource::<Raids>().map_or(&[], |r| &r.0)
}

/// Send a raid of `people` against `target`. Returns its ship, or `None`
/// when there is no way in.
pub fn launch(world: &mut World, grids: &mut Grids, target: GridId, people: u16) -> Option<GridId> {
    let mut rng = world.remove_resource::<SimRng>()?;
    let found = entry::choose(world, grids, target, &mut rng);
    world.insert_resource(rng);
    let port = found?;
    let def = world.resource::<Defs>().threats.raid;
    let link = DockLink::new(port, craft::port(grids.next_id()));
    let from = off(grids, &link, def.from_tiles)?;
    let sector = grids.sector_of(target);
    let (ship, crew) = craft::spawn(world, grids, (sector, from), RAIDER_FACTION, people);
    let stage = Stage::Coming { stuck: 0 };
    let raid = Raid {
        ship,
        link,
        crew,
        stage,
    };
    world
        .get_resource_or_insert_with(Raids::default)
        .0
        .push(raid);
    news::raid_coming(world, grids, ship, target);
    Some(ship)
}

/// Where the ship of `link` is when docked, moved `tiles` straight out.
fn off(grids: &Grids, link: &DockLink, tiles: u16) -> Option<GridTransform> {
    let target = grids.get(link.parent.grid)?.transform;
    let docked = dock::compose(&target, &link.relative_transform());
    let (nx, ny) = link.parent.normal;
    let far = i64::from(tiles) * crate::game::grid::TRANSFORM_UNITS_PER_TILE;
    let (dx, dy) =
        crate::game::trig::rotate(i64::from(nx) * far, i64::from(ny) * far, target.angle);
    Some(GridTransform {
        x: docked.x + dx,
        y: docked.y + dy,
        ..docked
    })
}

/// Give the ships on their way their velocity: straight for where they dock,
/// at `speed`. The flight system moves them.
pub(crate) fn steer(world: &World, grids: &mut Grids) {
    let speed = world.resource::<Defs>().threats.raid.speed;
    for raid in raids(world) {
        if !matches!(raid.stage, Stage::Coming { .. }) || !together(grids, raid) {
            continue;
        }
        let Some(to) = off(grids, &raid.link, 0) else {
            continue;
        };
        if let Some(ship) = grids.get_mut(raid.ship) {
            let at = ship.transform;
            let (dx, dy) = (to.x - at.x, to.y - at.y);
            let far = (i128::from(dx).pow(2) + i128::from(dy).pow(2)).isqrt() as i64;
            let part = |d: i64| match far > speed {
                true => (i128::from(d) * i128::from(speed) / i128::from(far)) as i64,
                false => d,
            };
            ship.velocity = GridVelocity {
                x: part(dx),
                y: part(dy),
                angle: angle_delta(at.angle, to.angle),
            };
        }
    }
}

/// Whether the raid's ship and where it is going are in one sector still.
fn together(grids: &Grids, raid: &Raid) -> bool {
    let (ship, target) = (raid.ship, raid.link.parent.grid);
    grids.get(ship).is_some() && grids.sector_of(ship) == grids.sector_of(target)
}

/// Raids go on: ships that are there dock, cut their way in first if they
/// must; raids that are over are forgotten.
pub fn raid_system(world: &mut World) {
    if raids(world).is_empty() {
        return;
    }
    with_grids(world, |world, grids| {
        let mut all = std::mem::take(&mut world.resource_mut::<Raids>().0);
        all.retain_mut(|raid| match go_on(world, grids, raid) {
            Some(stage) => {
                raid.stage = stage;
                true
            }
            None => false,
        });
        world.resource_mut::<Raids>().0 = all;
    });
}

/// The next stage of `raid`; `None` when it is over.
fn go_on(world: &mut World, grids: &mut Grids, raid: &Raid) -> Option<Stage> {
    match raid.stage {
        Stage::Coming { stuck } => {
            if !together(grids, raid) || stuck >= GIVE_UP_TICKS {
                return None;
            }
            let ship = grids.get(raid.ship)?;
            if Some(ship.transform) != off(grids, &raid.link, 0) {
                let moving = ship.velocity != GridVelocity::default();
                return Some(Stage::Coming {
                    stuck: if moving { 0 } else { stuck + 1 },
                });
            }
            if is_port(grids, raid) {
                return board(world, grids, raid);
            }
            let ticks = world.resource::<Defs>().threats.raid.cut_ticks;
            news::raid_cutting(world, grids, raid.link.parent.position());
            Some(Stage::Cutting { left: ticks })
        }
        Stage::Cutting { left: 0 } => {
            cut(world, grids, raid.link.parent.position());
            board(world, grids, raid)
        }
        Stage::Cutting { left } => Some(Stage::Cutting { left: left - 1 }),
        Stage::Aboard => {
            let up = |&id: &u64| by_id(world, id).is_some_and(|who| !is_downed(world, who));
            if raid.crew.iter().any(up) {
                return Some(Stage::Aboard);
            }
            taken(world, grids, raid.ship);
            None
        }
    }
}

/// Whether the way in is a port the ship can dock at.
fn is_port(grids: &Grids, raid: &Raid) -> bool {
    let at = raid.link.parent;
    grids
        .get(at.grid)
        .and_then(|g| g.level(at.z))
        .and_then(|l| dock::port_normal(&l.tile_map, at.tile.0, at.tile.1))
        == Some(at.normal)
}

/// Dock the ship: they come aboard. Over when it can't after all.
fn board(world: &mut World, grids: &mut Grids, raid: &Raid) -> Option<Stage> {
    if !is_port(grids, raid) || dock::join(grids, raid.link).is_err() {
        return None;
    }
    news::raid_aboard(world, grids, raid.link.parent.position());
    Some(Stage::Aboard)
}

/// Make an airlock of the wall at `at`: the hole they cut, sealed by theirs.
fn cut(world: &mut World, grids: &mut Grids, at: Position) {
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

/// None of them is left standing: their ship is the player's.
fn taken(world: &mut World, grids: &mut Grids, ship: GridId) {
    let Some(grid) = grids.get_mut(ship) else {
        return;
    };
    grid.owner = GridOwner::Player;
    news::raid_beaten(world);
}

#[cfg(test)]
mod tests;
