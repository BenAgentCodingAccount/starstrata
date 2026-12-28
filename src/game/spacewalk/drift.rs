//! Drifting: people in free space, holding on to nothing.
//!
//! Whoever pushes off a hull ([`super::push_off`]) has no [`Position`], as
//! they are on no grid. [`Drifting`] says where they are instead: a point of
//! their sector in the grids' own fixed point, and how fast it moves. With
//! no [`Position`] nothing that works by tiles can reach them (nor they it):
//! the old place is empty for all of it.
//!
//! They keep their speed until a hull comes within reach
//! ([`super::catching`]) or they burn gas ([`super::drive`]).

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{catching, drive, push_off};
use crate::game::defs::Defs;
use crate::game::grid::{GridId, GridTransform, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::heading::Heading;
use crate::game::orders::take_commands;
use crate::game::read;
use crate::game::schedule::with_grids;
use crate::game::sector::SectorId;
use crate::game::systems::notify;
use crate::game::trig::{rotate, QUARTER_TURN};
use crate::game::world::{PersistId, PlayerCommand, Position};

/// Someone adrift. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drifting {
    pub sector: SectorId,
    /// The middle of their body in the sector, in 1/65536 tiles.
    pub x: i64,
    pub y: i64,
    /// How far they move each tick, in 1/65536 tiles.
    pub vx: i64,
    pub vy: i64,
    /// Their world level: a grid's level `z` is at `transform.level + z`.
    pub z: i16,
    /// Which way their head points, as a binary angle.
    pub heading_angle: u16,
    /// Their turn each tick, in binary-angle steps (clockwise).
    pub ang_vel: i16,
    /// The up of the screen while they drift: that of what they left, until
    /// something drives them. Then it is where their head points
    /// ([`Self::follows_head`]), and stays so when the drive goes off.
    pub camera_angle: u16,
    /// Whether their suit's thrusters are switched on.
    pub rcs_armed: bool,
    /// The grid they left, and the ticks until it may catch them again
    /// though they never got clear of it.
    pub left_grid: Option<(GridId, u16)>,
    /// Whether they have been out of reach of that grid's hull.
    pub left_cleared: bool,
    /// Whether a chute shot them out: once dead they fly off
    /// ([`crate::game::remains::flung`]). SAVE_VERSION 137+.
    pub ejected: bool,
}

impl Drifting {
    /// Where their body is `t` (0 to 65536) of the way through the last
    /// tick, as the transform of a grid of the one tile they fill.
    pub fn pose(&self, t: u32) -> GridTransform {
        let left = 65536 - i64::from(t.min(65536));
        let turned = i64::from(self.ang_vel) * left / 65536;
        let angle = self.heading_angle.wrapping_sub(turned as u16);
        let corner = GridTransform {
            x: self.x - self.vx * left / 65536,
            y: self.y - self.vy * left / 65536,
            angle,
            level: self.z,
        };
        let (x, y) = corner.to_parent(-TILE / 2, -TILE / 2);
        GridTransform { x, y, ..corner }
    }
}

impl Drifting {
    /// Whether the up of the screen turns with them now.
    pub fn follows_head(&self) -> bool {
        self.rcs_armed && self.camera_angle == self.heading_angle
    }

    /// The up of the screen `t` (0 to 65536) of the way through the last
    /// tick.
    pub fn up(&self, t: u32) -> u16 {
        match self.follows_head() {
            true => self.pose(t).angle,
            false => self.camera_angle,
        }
    }
}

/// Where to see someone drifting from: the grid they left and its level at
/// their height, else the nearest in their sector that has one. `None` in a
/// sector with no such grid.
pub fn seen_from(grids: &Grids, body: &Drifting) -> Option<(GridId, i16)> {
    let level = |id: GridId| {
        let grid = grids.get(id).filter(|g| g.sector == body.sector)?;
        let z = body.z.checked_sub(grid.transform.level)?;
        grid.levels.contains(z).then_some((id, z))
    };
    let left = body.left_grid.and_then(|(id, _)| level(id));
    left.or_else(|| {
        let near = grids.in_sector(body.sector).filter_map(|g| {
            let (dx, dy) = (g.transform.x - body.x, g.transform.y - body.y);
            let far = i128::from(dx).pow(2) + i128::from(dy).pow(2);
            Some((far, level(g.id)?))
        });
        near.min().map(|(_, at)| at)
    })
}

/// Drift system: the commands of those adrift, then everyone's motion, by
/// `PersistId`, then whoever pushes off this tick. Runs after flight and
/// transit, so every grid is where it ends the tick.
pub fn drift_system(world: &mut World) {
    let orders = take_commands(world, |c| {
        matches!(
            c,
            PlayerCommand::PushOff { .. }
                | PlayerCommand::ToggleSuitRcs { .. }
                | PlayerCommand::SteerDrift { .. }
        )
    });
    let mut adrift: Vec<(u64, Entity)> = read::with::<Drifting>(world)
        .map(|(e, _)| (e.get::<PersistId>().map_or(u64::MAX, |p| p.0), e.id()))
        .collect();
    if orders.is_empty() && adrift.is_empty() {
        return;
    }
    adrift.sort_unstable();
    with_grids(world, |world, grids| {
        for order in &orders {
            match order.command {
                PlayerCommand::ToggleSuitRcs { on } => {
                    let said = drive::arm_rcs(world, order.actor, on);
                    notify(world, order.actor, said);
                }
                PlayerCommand::SteerDrift {
                    thrust,
                    strafe,
                    turn,
                } => drive::steer(world, order.actor, (thrust, strafe, turn)),
                _ => {}
            }
        }
        for (_, who) in adrift {
            drift(world, grids, who);
        }
        for order in &orders {
            if let PlayerCommand::PushOff { dx, dy } = order.command {
                if push_off::push_off(world, grids, order.actor, (dx, dy)) {
                    notify(world, order.actor, "Pushed off");
                }
            }
        }
    });
}

/// One tick of `who`'s drifting: on by their speed, unless a hull stops them.
fn drift(world: &mut World, grids: &Grids, who: Entity) {
    let Some(mut body) = world.get::<Drifting>(who).copied() else {
        return;
    };
    let defs = world.resource::<Defs>();
    if let Some((_, wait)) = &mut body.left_grid {
        *wait = wait.saturating_sub(1);
    }
    let from = (body.x, body.y);
    let edge = defs.spacewalk.sector_edge_tiles * TILE;
    // Whoever left a ship beyond the edge is not pulled back to it.
    let within = |from: i64, v: i64| {
        let most = edge.max(from.abs());
        from.saturating_add(v).clamp(-most, most)
    };
    let to = (within(from.0, body.vx), within(from.1, body.vy));
    let at_edge = to
        != (
            from.0.saturating_add(body.vx),
            from.1.saturating_add(body.vy),
        );
    body.heading_angle = body.heading_angle.wrapping_add(body.ang_vel as u16);
    match catching::along(defs, grids, &mut body, from, to) {
        Some(catching::Met::Hold(at)) => {
            catch_hold(world, grids, who, &body, at);
            return;
        }
        // Up against a hull with nothing to hold: along with it.
        Some(catching::Met::Hull { at, velocity }) => {
            (body.x, body.y) = at;
            (body.vx, body.vy) = velocity;
        }
        None => {
            (body.x, body.y) = to;
            if at_edge {
                (body.vx, body.vy) = (0, 0);
            }
        }
    }
    // Flown, they stay feet down on the screen, so the keys push and turn
    // them the way it shows.
    if drive::active_drive(world, who, defs) != drive::DriveKind::None {
        body.camera_angle = body.heading_angle;
    }
    face_travel(world, grids, who, &body);
    world.entity_mut(who).insert(body);
    if at_edge && (body.x, body.y) == to {
        on_sector_edge(world, who, body.sector, body.x, body.y, body.z);
    }
}

/// Turn `who` about when they go mostly backwards, so nobody glides along
/// back to front. Their way is the one seen: past the hull they are near, not
/// through the sector. Slower than `face_travel_speed` counts for nothing,
/// and turned about, only as fast a way back turns them again.
pub(super) fn face_travel(world: &mut World, grids: &Grids, who: Entity, body: &Drifting) {
    let Some(facing) = world.get::<Heading>(who).copied() else {
        return;
    };
    let least = world.resource::<Defs>().spacewalk.face_travel_speed;
    let hull = seen_from(grids, body).and_then(|(id, _)| grids.get(id));
    let (hx, hy) = hull.map_or((0, 0), |grid| {
        push_off::carried(grid, grid.transform.from_parent(body.x, body.y))
    });
    let own_up = body.heading_angle.wrapping_neg();
    let (x, y) = rotate(body.vx - hx, body.vy - hy, own_up);
    let (fx, fy) = facing.offset();
    let (fx, fy) = (i64::from(fx), i64::from(fy));
    let ahead = x * fx + y * fy;
    let aside = x * fy - y * fx;
    if -ahead > least && -ahead > aside.abs() {
        world.entity_mut(who).insert(facing.turned(2));
    }
}

/// `who` takes hold of the hull at `at`: on its grid again, facing as near
/// as they did.
fn catch_hold(world: &mut World, grids: &Grids, who: Entity, body: &Drifting, at: Position) {
    let hull = grids.get(at.grid).map_or(0, |g| g.transform.angle);
    let turned = body.heading_angle.wrapping_sub(hull);
    let turns = turned.wrapping_add(QUARTER_TURN / 2) / QUARTER_TURN;
    let facing = world.get::<Heading>(who).copied().unwrap_or_default();
    world
        .entity_mut(who)
        .remove::<Drifting>()
        .insert((at, facing.turned(turns as u8)));
    notify(world, who, "Caught hold of the hull");
}

/// STUB: `entity` came to the edge of `sector` at `(x, y)`, level `z`, and
/// stopped there. They are told, and nothing more happens to them yet: they stay adrift at the
/// edge. Later this moves them onto a rescue grid of their own on the
/// `SectorMap`, where someone can come for them.
pub(crate) fn on_sector_edge(
    world: &mut World,
    entity: Entity,
    sector: SectorId,
    x: i64,
    y: i64,
    z: i16,
) {
    let _ = (sector, x, y, z);
    notify(world, entity, "The edge of the sector: you stop here");
}
