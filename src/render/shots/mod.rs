//! Shots on screen (`docs/design/projectiles.md`, decision 15): bolts with
//! their tracers ([`bolt`]), muzzle flashes that light the room ([`light`]),
//! what hits throw off ([`burst`]), and the holes, scorches and blood
//! they leave for a while ([`marks`]).
//!
//! The window tells [`ShotEffects`] of every tick ([`ShotEffects::tick`]),
//! which reads the simulation's [`ShotTrace`]s, and puts what shows now on
//! each frame's snapshot ([`ShotEffects::apply`]). Presentation only: none
//! of it is simulated or saved.

mod bolt;
pub(super) mod burst;
pub(super) mod light;
pub(super) mod look;
mod marks;
pub(super) mod place;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use burst::{mix, BurstKind};
use look::{Hit, ShotLook, PX};
use marks::{Mark, MARK_TIME};
use place::{angle_on, layer_of, light_at, lit, middle, place, point_on, seen_from};

use crate::game::guns::{ShotEnd, ShotTrace};
use crate::game::trig::rotate;
use crate::game::world::Position;
use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::snapshot::{Dab, RenderSnapshot};
use crate::render::sprite_registry::SpriteRegistry;

/// How long a muzzle flash lasts.
const FLASH_TIME: Duration = Duration::from_millis(90);
/// The most holes and stains kept; the oldest go first.
const MAX_MARKS: usize = 128;

/// Something on a grid since a moment: `tile` says which grid and level,
/// `at` where in its tile space.
#[derive(Debug, Clone, Copy)]
struct Placed<T> {
    what: T,
    tile: Position,
    at: (i64, i64),
    angle: u16,
    seed: u32,
    start: Instant,
}

impl<T> Placed<T> {
    /// How old it is, while it has begun and is younger than `life`.
    fn age(&self, now: Instant, life: Duration) -> Option<Duration> {
        let age = now.checked_duration_since(self.start)?;
        (age < life).then_some(age)
    }

    fn over(&self, now: Instant, life: Duration) -> bool {
        now.saturating_duration_since(self.start) >= life
    }
}

/// Everything shots show now.
#[derive(Debug, Default)]
pub struct ShotEffects {
    /// The last tick's shots.
    flying: Vec<(ShotTrace, ShotLook)>,
    flashes: Vec<Placed<ShotLook>>,
    bursts: Vec<Placed<BurstKind>>,
    marks: Vec<Placed<Mark>>,
    /// Counts what was made, to vary it.
    made: u32,
}

impl ShotEffects {
    /// Take in the tick `engine` just ran, which is shown from `now` over
    /// the next `tick`.
    pub fn tick(&mut self, engine: &GameEngine, now: Instant, tick: Duration) {
        self.flashes.retain(|f| !f.over(now, FLASH_TIME));
        self.bursts.retain(|b| !b.over(now, b.what.life()));
        self.marks.retain(|m| !m.over(now, MARK_TIME));
        self.flying.clear();
        for trace in engine.shot_traces() {
            let Some(look) = ShotLook::of(engine.defs(), trace.weapon) else {
                continue;
            };
            self.flying.push((*trace, look));
            if let (Some(from), Some(_)) = (trace.fired, look.flash) {
                let way = angle_on(engine, from, trace);
                let (dx, dy) = rotate(TILE * 9 / 20, 0, way);
                let at = (middle(from.x) + dx, middle(from.y) + dy);
                // Pellets that leave together make one flash.
                let lit = |f: &Placed<ShotLook>| (f.tile, f.start, f.what) == (from, now, look);
                if !self.flashes.iter().any(lit) {
                    let flash = self.placed(look, from, at, way, now);
                    self.flashes.push(flash);
                }
            }
            let hit = now + tick.mul_f64(f64::from(trace.until) / 65536.0);
            match trace.end {
                Some(ShotEnd::Person(tile)) => self.hit_person(engine, trace, look, tile, hit),
                Some(ShotEnd::Adrift) => self.hit_adrift(engine, trace, look, hit),
                Some(ShotEnd::Tile(tile)) => self.hit_tile(engine, trace, look, tile, hit),
                Some(ShotEnd::Spent) | None => {}
            }
        }
        let extra = self.marks.len().saturating_sub(MAX_MARKS);
        self.marks.drain(..extra);
    }

    fn placed<T>(
        &mut self,
        what: T,
        tile: Position,
        at: (i64, i64),
        angle: u16,
        start: Instant,
    ) -> Placed<T> {
        self.made = self.made.wrapping_add(1);
        Placed {
            what,
            tile,
            at,
            angle,
            seed: mix(0x5EED, self.made),
            start,
        }
    }

    fn hit_person(
        &mut self,
        engine: &GameEngine,
        trace: &ShotTrace,
        look: ShotLook,
        tile: Position,
        when: Instant,
    ) {
        let at = point_on(engine, tile, trace);
        let way = angle_on(engine, tile, trace);
        let kind = match look.hit {
            Hit::Bullet => BurstKind::Blood,
            Hit::Zap => BurstKind::Zap,
            Hit::Soft => return,
        };
        let burst = self.placed(kind, tile, at, way, when);
        self.bursts.push(burst);
        if look.hit == Hit::Bullet {
            // On the floor by their feet, a little past them.
            let (dx, dy) = rotate(TILE / 2, 0, way);
            let at = (middle(tile.x) + dx, middle(tile.y) + TILE / 4 + dy);
            let stain = self.placed(Mark::Blood, tile, at, way, when);
            self.marks.push(stain);
        }
    }

    /// Someone on no grid: shown on the one in view, off its map or not.
    fn hit_adrift(
        &mut self,
        engine: &GameEngine,
        trace: &ShotTrace,
        look: ShotLook,
        when: Instant,
    ) {
        let view = engine.view_grid();
        if (trace.sector, trace.level) != (view.sector, place::view_level(engine)) {
            return;
        }
        let kind = match look.hit {
            Hit::Bullet => BurstKind::Blood,
            Hit::Zap => BurstKind::Zap,
            Hit::Soft => return,
        };
        let tile = Position::new(view.id, 0, 0, engine.view_z());
        let at = point_on(engine, tile, trace);
        let way = angle_on(engine, tile, trace);
        let burst = self.placed(kind, tile, at, way, when);
        self.bursts.push(burst);
    }

    fn hit_tile(
        &mut self,
        engine: &GameEngine,
        trace: &ShotTrace,
        look: ShotLook,
        tile: Position,
        when: Instant,
    ) {
        let at = point_on(engine, tile, trace);
        let way = angle_on(engine, tile, trace);
        let kinds: &[BurstKind] = match look.hit {
            Hit::Bullet => &[BurstKind::Dust, BurstKind::Sparks],
            Hit::Zap => &[BurstKind::Zap],
            Hit::Soft => &[],
        };
        for &kind in kinds {
            // Back the way it came.
            let burst = self.placed(kind, tile, at, way.wrapping_add(0x8000), when);
            self.bursts.push(burst);
        }
        let kind = engine
            .grids()
            .get(tile.grid)
            .and_then(|g| g.level(tile.z))
            .and_then(|l| l.tile_map.tile(tile.x, tile.y))
            .filter(|&kind| engine.defs().tile(kind).stops_shots);
        let mark = match (look.hit, kind) {
            (Hit::Bullet, Some(kind)) => Some(Mark::Hole(kind)),
            (Hit::Zap, Some(kind)) => Some(Mark::Scorch(kind)),
            _ => None,
        };
        if let Some(mark) = mark {
            // A little way into the tile, and whole on it.
            let (dx, dy) = rotate(TILE / 6, 0, way);
            let on = |v: i64, t: u16| {
                let low = i64::from(t) * TILE;
                v.clamp(low + 5 * PX, low + TILE - 5 * PX)
            };
            let at = (on(at.0 + dx, tile.x), on(at.1 + dy, tile.y));
            let mark = self.placed(mark, tile, at, 0, when);
            self.marks.push(mark);
        }
    }

    /// Whether anything moves between ticks, so frames must keep coming.
    pub fn animating(&self, now: Instant) -> bool {
        !self.flying.is_empty()
            || self.flashes.iter().any(|f| !f.over(now, FLASH_TIME))
            || self.bursts.iter().any(|b| !b.over(now, b.what.life()))
    }

    /// Put what shows `now`, `blend` (0 to 65536) of the way through the
    /// tick, on `snapshot`, which is of `engine`.
    pub fn apply(
        &self,
        snapshot: &mut RenderSnapshot,
        engine: &GameEngine,
        blend: u32,
        now: Instant,
    ) {
        let sprites = &SpriteRegistry::new(engine.defs());
        self.shine(snapshot, engine, blend, now);
        for mark in &self.marks {
            let Some(age) = mark.age(now, MARK_TIME) else {
                continue;
            };
            if let Some((layer, _)) = layer_of(snapshot, engine, mark.tile) {
                marks::push_mark(layer, mark, age, sprites);
            }
        }
        let mut shown = Vec::new();
        for burst in &self.bursts {
            let Some(age) = burst.age(now, burst.what.life()) else {
                continue;
            };
            let Some((layer, pose)) = layer_of(snapshot, engine, burst.tile) else {
                continue;
            };
            let light = light_at(layer, burst.tile);
            let pieces = burst::pieces(burst.what, burst.at, burst.angle, burst.seed, age);
            let heart = burst::heart(burst.what, burst.at, age, sprites);
            let dabs = heart.into_iter().chain(pieces);
            shown.extend(dabs.map(|dab| seen_from(pose, lit(dab, light))));
        }
        for flash in &self.flashes {
            let Some(age) = flash.age(now, FLASH_TIME) else {
                continue;
            };
            if let Some((_, pose)) = layer_of(snapshot, engine, flash.tile) {
                shown.extend(flash_dabs(flash, age).map(|dab| seen_from(pose, dab)));
            }
        }
        for (trace, look) in self.flying_here(engine) {
            let dabs = bolt::dabs(trace, look, blend);
            shown.extend(
                dabs.into_iter()
                    .map(|dab| seen_from(snapshot.grids.world_pose, dab)),
            );
        }
        snapshot.shots = shown;
    }

    /// The shots in the sector and on the world level the player sees.
    fn flying_here<'a>(
        &'a self,
        engine: &GameEngine,
    ) -> impl Iterator<Item = &'a (ShotTrace, ShotLook)> {
        let level = place::view_level(engine);
        let sector = engine.view_grid().sector;
        let here = move |t: &ShotTrace| (t.sector, t.level) == (sector, level);
        self.flying.iter().filter(move |(t, _)| here(t))
    }

    /// Light the drawn layers with the flashes and shining bolts.
    fn shine(&self, snapshot: &mut RenderSnapshot, engine: &GameEngine, blend: u32, now: Instant) {
        let defs = engine.defs();
        for flash in &self.flashes {
            let (Some(age), Some((level, hue))) = (flash.age(now, FLASH_TIME), flash.what.flash)
            else {
                continue;
            };
            let level = (f32::from(level) * (0.4 + 0.6 * left(age))).round() as u8;
            if let Some((layer, _)) = layer_of(snapshot, engine, flash.tile) {
                let from = (i64::from(flash.tile.x), i64::from(flash.tile.y));
                light::light_up(layer, defs, from, (level, hue));
            }
        }
        let tile = |(x, y): (i64, i64)| (x.div_euclid(TILE), y.div_euclid(TILE));
        for (trace, look) in self.flying_here(engine) {
            let (Some(shine), Some(at)) = (look.light, place(trace, blend)) else {
                continue;
            };
            let at = snapshot.grids.world_pose.to_parent(at.0, at.1);
            light::light_up(snapshot, defs, tile(at), shine);
            for other in &mut snapshot.grids.others {
                let on = other.pose.from_parent(at.0, at.1);
                light::light_up(&mut other.snapshot, defs, tile(on), shine);
            }
        }
    }
}

/// How much of a flash `age` old is left, 1 to 0.
fn left(age: Duration) -> f32 {
    1.0 - age.as_secs_f32() / FLASH_TIME.as_secs_f32()
}

/// The flash at a muzzle: a bright core in a wider glow.
fn flash_dabs(flash: &Placed<ShotLook>, age: Duration) -> impl Iterator<Item = Dab> {
    let (at, angle) = (flash.at, flash.angle);
    let [r, g, b] = flash.what.flash.map_or([255; 3], |(_, hue)| hue);
    let alpha = |a: f32| (a * left(age)) as u8;
    let outer = (r, g, b, alpha(170.0));
    let core = (255, 255, 240, alpha(255.0));
    [((11 * PX, 5 * PX), outer), ((6 * PX, 2 * PX), core)]
        .into_iter()
        .map(move |(size, color)| Dab {
            at,
            size,
            angle,
            picture: None,
            color,
            glow: true,
        })
}
