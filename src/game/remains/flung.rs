//! Things thrown into space, the dead and whatever else: on no grid, in
//! nobody's way, they fly straight for the edge of the sector, sinking away
//! below everything as they go, and are gone there.
//!
//! [`Flung`] takes the place of a `Position`, as `Drifting` does for the
//! living. An enemy or whoever went out through a chute alive drifts first
//! (`Drifting::ejected`), and flies off like this once they are dead.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::activity::{tell, Known, News, Tone, Topic};
use crate::game::defs::Defs;
use crate::game::grid::{GridTransform, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::heading::Heading;
use crate::game::medical::Body;
use crate::game::names::full_name;
use crate::game::read;
use crate::game::sector::SectorId;
use crate::game::spacewalk::drift::Drifting;
use crate::game::trig::{cos_q30, rotate, sin_q30, ONE_Q30};
use crate::game::world::{PersistId, Position};

/// Something on its way out of the sector. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flung {
    pub sector: SectorId,
    /// Its middle in the sector, in 1/65536 tiles.
    pub x: i64,
    pub y: i64,
    /// How far it goes each tick.
    pub vx: i64,
    pub vy: i64,
    /// The way it is turned, and by how much more each tick.
    pub angle: u16,
    pub spin: i16,
    /// The ticks it has flown, of those it takes.
    pub flown: u32,
    pub of: u32,
}

impl Flung {
    /// Something at `(x, y)` of `sector` going by `(vx, vy)` a tick, which
    /// is not nothing.
    fn new(
        defs: &Defs,
        id: u64,
        sector: SectorId,
        (x, y): (i64, i64),
        (vx, vy): (i64, i64),
    ) -> Self {
        let edge = defs.spacewalk.sector_edge_tiles * TILE;
        let ticks = |from: i64, v: i64| match v {
            0 => i64::MAX,
            v => (edge - from * v.signum()).max(0) / v.abs() + 1,
        };
        let of = ticks(x, vx).min(ticks(y, vy)).clamp(1, 100_000);
        // Each its own way round, and none quite still.
        let most = i64::from(defs.bodies.fling_spin).max(1);
        let spin = (id.wrapping_mul(7919) % (most as u64) + 1) as i16;
        Self {
            sector,
            x,
            y,
            vx,
            vy,
            angle: 0,
            spin: if id.is_multiple_of(2) { spin } else { -spin },
            flown: 0,
            of: of as u32,
        }
    }

    /// How far it is on its way, in thousandths.
    pub fn permille(&self) -> u32 {
        (u64::from(self.flown) * 1000 / u64::from(self.of.max(1))).min(1000) as u32
    }

    /// Where it is `t` (0 to 65536) of the way through the last tick, and
    /// its size in thousandths: as a grid of the one tile it fills, the size
    /// about that tile's middle.
    pub fn pose(&self, t: u32, sinks_to: u8) -> (GridTransform, u32) {
        let left = 65536 - i64::from(t.min(65536));
        let turned = i64::from(self.spin) * left / 65536;
        let size = 1000 - (1000 - u32::from(sinks_to) * 10) * self.permille() / 1000;
        let middle = GridTransform {
            x: self.x - self.vx * left / 65536,
            y: self.y - self.vy * left / 65536,
            angle: self.angle.wrapping_sub(turned as u16),
            level: 0,
        };
        let half = TILE / 2 * i64::from(size) / 1000;
        let (x, y) = middle.to_parent(-half, -half);
        (GridTransform { x, y, ..middle }, size)
    }
}

/// `what` flies off from the middle of the tile `at`, which it need not be
/// on, `towards` a side of that grid. It leaves its place, and whoever is
/// pulling it lets go by themselves.
pub(crate) fn fling(
    world: &mut World,
    grids: &Grids,
    what: Entity,
    at: Position,
    towards: Heading,
) {
    let Some(grid) = grids.get(at.grid) else {
        return;
    };
    let defs = world.resource::<Defs>();
    let speed = defs.bodies.fling_speed;
    let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
    let from = grid.transform.to_parent(middle(at.x), middle(at.y));
    let (dx, dy) = towards.offset();
    let way = (i64::from(dx) * speed, i64::from(dy) * speed);
    let way = rotate(way.0, way.1, grid.transform.angle);
    let id = world.get::<PersistId>(what).map_or(0, |p| p.0);
    let flung = Flung::new(defs, id, grid.sector, from, way);
    super::holder::lift(world, what);
    world.entity_mut(what).insert(flung);
}

/// Everything flung flies on, by `PersistId`; who died drifting after a
/// chute shot them out is flung from then on.
pub fn flung_system(world: &mut World) {
    let mut dead: Vec<(u64, Entity, Drifting)> = read::with_both::<Drifting, Body>(world)
        .filter(|(_, drifting, body)| drifting.ejected && body.dead)
        .filter_map(|(e, drifting, _)| Some((e.get::<PersistId>()?.0, e.id(), *drifting)))
        .collect();
    dead.sort_unstable_by_key(|d| d.0);
    for (id, who, body) in dead {
        let defs = world.resource::<Defs>();
        let speed = defs.bodies.fling_speed;
        let way = match (body.vx, body.vy) {
            (vx, vy) if vx.abs().max(vy.abs()) > speed / 8 => (vx, vy),
            // Hardly moving: out, the way their head points.
            _ => {
                let part = |v: i32| i64::from(v) * speed / i64::from(ONE_Q30);
                let up = body.heading_angle;
                (part(sin_q30(up)), -part(cos_q30(up)))
            }
        };
        let mut flung = Flung::new(defs, id, body.sector, (body.x, body.y), way);
        flung.angle = body.heading_angle;
        world.entity_mut(who).remove::<Drifting>().insert(flung);
    }
    let mut all: Vec<(u64, Entity)> = read::with::<Flung>(world)
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    all.sort_unstable();
    for (_, what) in all {
        let Some(mut flung) = world.get_mut::<Flung>(what) else {
            continue;
        };
        flung.x += flung.vx;
        flung.y += flung.vy;
        flung.angle = flung.angle.wrapping_add(flung.spin as u16);
        flung.flown += 1;
        if flung.flown >= flung.of {
            lost(world, what);
        }
    }
}

/// `what` is at the edge, and nobody will see it again.
fn lost(world: &mut World, what: Entity) {
    if world.get::<Body>(what).is_some() {
        let text = format!("{} is lost in deep space", full_name(world, what));
        let news = News {
            topic: Topic::Other,
            tone: Tone::Plain,
            text,
            at: Vec::new(),
            known: Known::Always,
            aloud: false,
        };
        tell(world, news);
    }
    super::gone(world, what);
}
