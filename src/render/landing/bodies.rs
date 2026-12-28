//! The bodies of those who catch hold of a hull, the possessed and everyone
//! else: turned and slid from where they drifted onto their tile, as the
//! camera of the possessed glides, instead of standing there at once.
//!
//! While one glides they are drawn as those adrift are, on a layer of their
//! own ([`GridLayers::adrift`]), and not on their grid.
//!
//! [`GridLayers::adrift`]: crate::render::snapshot::GridLayers::adrift

use std::collections::BTreeMap;
use std::time::Instant;

use bevy_ecs::entity::Entity;

use super::{centre_of, left, FARTHEST, LAND_TIME};
use crate::game::trig::QUARTER_TURN;
use crate::game::world::{Heading, Position};
use crate::game::{GameEngine, GridId, GridTransform, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::snapshot::{person_layer, GridLayers, RenderSnapshot, SpriteLayers};

/// Someone adrift, as last shown: their middle and where their head points,
/// in their sector.
#[derive(Debug, Clone, Copy)]
struct Loose {
    who: Entity,
    at: (i64, i64),
    angle: u16,
}

/// Someone on their way onto their tile of `grid`.
#[derive(Debug, Clone, Copy)]
struct Glide {
    who: Entity,
    grid: GridId,
    /// How far off they were, in the grid's space, and how far turned from
    /// its up.
    off: (i64, i64),
    turn: i16,
    start: Instant,
}

/// Kept by the window between frames.
#[derive(Debug, Default)]
pub(super) struct Bodies {
    loose: BTreeMap<u64, Loose>,
    glides: Vec<Glide>,
}

/// The pose of grid `id` in the frame and the up of what stands on it.
fn frame_of(grids: &GridLayers, id: GridId) -> Option<(GridTransform, u16)> {
    if grids.id == id {
        return Some((GridTransform::IDENTITY, grids.sprite_up));
    }
    let layer = grids.others.iter().find(|l| l.id == id)?;
    Some((layer.pose, layer.sprite_up))
}

impl Bodies {
    pub fn apply(&mut self, snapshot: &mut RenderSnapshot, engine: &GameEngine, now: Instant) {
        self.note(&snapshot.grids, engine, now);
        self.glides
            .retain(|g| now.saturating_duration_since(g.start) < LAND_TIME);
        self.glides
            .retain(|glide| draw(glide, snapshot, engine, now).is_some());
    }

    pub fn gliding(&self) -> bool {
        !self.glides.is_empty()
    }

    /// Note where everyone adrift is, and who of them landed since.
    fn note(&mut self, grids: &GridLayers, engine: &GameEngine, now: Instant) {
        let shown = engine.adrift_in_view();
        let loose = shown.iter().zip(&grids.adrift).map(|(them, layer)| {
            let (x, y) = layer.pose.to_parent(TILE / 2, TILE / 2);
            let body = Loose {
                who: them.who,
                at: grids.world_pose.from_parent(x, y),
                angle: layer.pose.angle.wrapping_sub(grids.world_pose.angle),
            };
            (them.id, body)
        });
        let before = std::mem::replace(&mut self.loose, loose.collect());
        for (id, body) in before {
            if !self.loose.contains_key(&id) {
                self.glides.extend(landed(&body, grids, engine, now));
            }
        }
    }
}

/// The glide of `body`, who is adrift no more, if they took hold near by.
fn landed(body: &Loose, grids: &GridLayers, engine: &GameEngine, now: Instant) -> Option<Glide> {
    let at = *engine.ecs.get::<Position>(body.who)?;
    let (pose, up) = frame_of(grids, at.grid)?;
    let (x, y) = grids.world_pose.to_parent(body.at.0, body.at.1);
    let (x, y) = pose.from_parent(x, y);
    let centre = centre_of(at);
    let off = (x - centre.0, y - centre.1);
    let angle = body.angle.wrapping_add(grids.world_pose.angle);
    (off.0.abs().max(off.1.abs()) <= FARTHEST).then(|| Glide {
        who: body.who,
        grid: at.grid,
        off,
        turn: angle.wrapping_sub(up) as i16,
        start: now,
    })
}

/// Take them off their tile and put them where they are on their way; `None`
/// when they are not to be seen there any more.
fn draw(
    glide: &Glide,
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    now: Instant,
) -> Option<()> {
    let at = *engine.ecs.get::<Position>(glide.who)?;
    let (pose, up) = frame_of(&snapshot.grids, at.grid).filter(|_| at.grid == glide.grid)?;
    let tile = (u32::from(at.x), u32::from(at.y));
    let grids = &mut snapshot.grids;
    let entities = match grids.others.iter_mut().find(|l| l.id == at.grid) {
        Some(layer) => &mut layer.snapshot.entities,
        None => &mut snapshot.entities,
    };
    let mut there = entities.iter();
    let stands = there.position(|e| e.position == tile && e.layers != SpriteLayers::NONE)?;
    entities.remove(stands);

    let part = |v: i64| left(v, glide.start, now);
    let centre = centre_of(at);
    let middle = (centre.0 + part(glide.off.0), centre.1 + part(glide.off.1));
    let angle = up.wrapping_add(part(glide.turn.into()) as u16);
    // Their picture is the one for the nearest quarter turn from the grid.
    let turned = angle.wrapping_sub(pose.angle);
    let turns = turned.wrapping_add(QUARTER_TURN / 2) / QUARTER_TURN;
    let facing = engine.ecs.get::<Heading>(glide.who).copied();
    let facing = facing.unwrap_or_default().turned(4 - (turns % 4) as u8);
    let thing = engine.person_alone(glide.who, facing)?;
    let (x, y) = pose.to_parent(middle.0, middle.1);
    let about = GridTransform {
        x,
        y,
        angle,
        level: 0,
    };
    let (x, y) = about.to_parent(-TILE / 2, -TILE / 2);
    let mut layer = person_layer(engine, thing);
    layer.pose = GridTransform { x, y, ..about };
    (layer.sprite_up, layer.tile_up) = (angle, angle);
    snapshot.grids.adrift.push(layer);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::spacewalk::drift::Drifting;
    use crate::game::spacewalk::test_kit::{pushed_off, HOLD};
    use crate::render::snapshot::build_snapshot;
    use std::time::Duration;

    /// The one body drawn off the grids: its middle in tiles, and its turn.
    fn body(s: &RenderSnapshot) -> Option<((f64, f64), u16)> {
        let layer = s.grids.adrift.last()?;
        let (x, y) = layer.pose.to_parent(TILE / 2, TILE / 2);
        let tiles = |v: i64| v as f64 / TILE as f64;
        Some(((tiles(x), tiles(y)), layer.pose.angle))
    }

    fn near(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01
    }

    #[test]
    fn whoever_lands_turns_and_slides_onto_their_tile_possessed_or_not() {
        for possessed in [true, false] {
            let (mut engine, who) = pushed_off(false);
            if !possessed {
                engine.release_player();
            }
            engine.ecs.get_mut::<Drifting>(who).unwrap().heading_angle = 0x5000;
            engine.ecs.entity_mut(who).insert(Heading::S);
            let mut bodies = Bodies::default();
            let t0 = Instant::now();
            let mut frame = |engine: &GameEngine, ms| {
                let mut s = build_snapshot(engine);
                bodies.apply(&mut s, engine, t0 + Duration::from_millis(ms));
                (s, bodies.gliding())
            };
            let before = body(&frame(&engine, 0).0).unwrap();
            assert_eq!(before.1, 0x5000);
            let to = Position::primary(HOLD.0, HOLD.1 + 1);
            let mut them = engine.ecs.entity_mut(who);
            them.remove::<Drifting>().insert((to, Heading::W));
            let stands = |s: &RenderSnapshot| {
                let at = (u32::from(to.x), u32::from(to.y));
                let mut there = s.entities.iter();
                there.any(|e| e.position == at && e.layers != SpriteLayers::NONE)
            };
            let (s, on) = frame(&engine, 10);
            assert!(on && !stands(&s), "not on the tile yet");
            let (at, turn) = body(&s).unwrap();
            assert!(near(at, before.0) && turn == before.1, "no jump");
            let first = s.grids.adrift.last().unwrap().snapshot.entities[0].heading;
            assert_eq!(first, Heading::S, "the same picture");
            let (s, _) = frame(&engine, 10 + LAND_TIME.as_millis() as u64 / 2);
            let half = body(&s).unwrap();
            assert!((0x2700..0x2900).contains(&half.1), "{:x}", half.1);
            let (s, on) = frame(&engine, 20 + LAND_TIME.as_millis() as u64);
            assert!(!on && stands(&s));
            assert_eq!(body(&s), None);
        }
    }
}
