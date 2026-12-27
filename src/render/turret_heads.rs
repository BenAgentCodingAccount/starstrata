//! The turning heads of laser turrets. A turret's tile is drawn as its base;
//! its head is a picture of its own over it, pointing east, turned about the
//! middle of the tile to exactly where the turret aims.
//!
//! Every snapshot has the heads at rest, pointing the way their turrets
//! face ([`with_resting`]). The window keeps [`TurretHeads`], told of every
//! tick, which swing towards what each turret aims at, and points them so on
//! each frame. Presentation only: none of it is simulated or saved.

use std::time::{Duration, Instant};

use crate::game::guns::Weapon;
use crate::game::world::{Heading, Position, TileKind};
use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::shots::place::{angle_of, angle_on, light_at, lit, middle};
use crate::render::snapshot::{Dab, RenderSnapshot, SpriteId};
use crate::render::sprite_registry::{Effect, SpriteRegistry};

/// How far a head swings a second, as a binary angle: twice round.
const SWING: u64 = 2 * 65536;
/// The longest swing drawn at once: the last frame may be long ago.
const LONGEST_STEP: Duration = Duration::from_millis(50);

/// A head: where it points and where it is to point, in its grid's space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Head {
    at: Position,
    angle: u16,
    goal: u16,
}

/// The heads that have turned since the window opened.
#[derive(Debug, Default)]
pub struct TurretHeads {
    heads: Vec<Head>,
    drawn: Option<Instant>,
}

impl TurretHeads {
    /// Take in the tick `engine` just ran: each turret's head is to point
    /// at what it aims at, or stays as it is with nobody there. One that
    /// fired points the way its shot went, at once.
    pub fn tick(&mut self, engine: &GameEngine) {
        self.heads.retain(|h| facing(engine, h.at).is_some());
        for aim in engine.turret_aims() {
            if let Some((x, y)) = aim.way {
                self.head(engine, aim.at).goal = angle_of(x, y);
            }
        }
        for trace in engine.shot_traces() {
            if let (Some(at), Weapon::LaserTurret) = (trace.fired, trace.weapon) {
                let way = angle_on(engine, at, trace);
                let head = self.head(engine, at);
                (head.angle, head.goal) = (way, way);
            }
        }
    }

    /// The head of the turret at `at`, at rest if it has not turned yet.
    fn head(&mut self, engine: &GameEngine, at: Position) -> &mut Head {
        let i = self.heads.iter().position(|h| h.at == at);
        let i = i.unwrap_or_else(|| {
            let angle = resting(facing(engine, at).unwrap_or_default());
            let goal = angle;
            self.heads.push(Head { at, angle, goal });
            self.heads.len() - 1
        });
        &mut self.heads[i]
    }

    /// Whether any head is swinging, so frames must keep coming.
    pub fn animating(&self) -> bool {
        self.heads.iter().any(|h| h.angle != h.goal)
    }

    /// Swing the heads on to `now` and point those on `snapshot`, which is
    /// of `engine`, so, in the light there is.
    pub fn apply(&mut self, snapshot: &mut RenderSnapshot, engine: &GameEngine, now: Instant) {
        let before = self.drawn.replace(now).unwrap_or(now);
        let passed = now.saturating_duration_since(before).min(LONGEST_STEP);
        let most = (passed.as_micros() as u64 * SWING / 1_000_000) as u16;
        for head in &mut self.heads {
            head.angle = swung(head.angle, head.goal, most);
        }
        let picture = SpriteRegistry::new(engine.defs()).effect(Effect::TurretHead);
        let top = engine.view_grid().transform.level + engine.view_z();
        let on = |l: &RenderSnapshot| l.marks.iter().any(|m| m.picture == Some(picture));
        let point = |layer: &mut RenderSnapshot, id| {
            let Some(grid) = engine.grids().get(id) else {
                return;
            };
            let z = top - grid.transform.level;
            self.point(layer, picture, |x, y| Position::new(id, x, y, z));
            if !layer.below.iter().any(on) {
                return;
            }
            for below in &mut layer.below {
                let z = z - i16::from(below.depth);
                self.point(below, picture, |x, y| Position::new(id, x, y, z));
            }
        };
        let id = snapshot.grids.id;
        point(snapshot, id);
        // A layer no head is on is left alone: it is shared with the last
        // frame's for as long as nothing changes it.
        let has = |l: &RenderSnapshot| on(l) || l.below.iter().any(on);
        for other in snapshot.grids.others.iter_mut() {
            if !has(&other.snapshot) {
                continue;
            }
            point(&mut other.snapshot, other.id);
        }
    }

    /// Point the heads (marks with `picture`) on one layer, whose tiles are
    /// at `place`.
    fn point(
        &self,
        layer: &mut RenderSnapshot,
        picture: SpriteId,
        place: impl Fn(u16, u16) -> Position,
    ) {
        for i in 0..layer.marks.len() {
            let mark = layer.marks[i];
            if mark.picture != Some(picture) {
                continue;
            }
            let at = place((mark.at.0 / TILE) as u16, (mark.at.1 / TILE) as u16);
            let turned = self.heads.iter().find(|h| h.at == at);
            let angle = turned.map_or(mark.angle, |h| h.angle);
            layer.marks[i] = lit(head_dab(at.xy(), angle, picture), light_at(layer, at));
        }
    }
}

/// `layer` with the head of each of the `turrets` shown on it, at rest.
pub(super) fn with_resting(
    engine: &GameEngine,
    mut layer: RenderSnapshot,
    turrets: &[usize],
) -> RenderSnapshot {
    let picture = SpriteRegistry::new(engine.defs()).effect(Effect::TurretHead);
    let width = layer.width as usize;
    for &i in turrets {
        let (x, y) = ((i % width) as u16, (i / width) as u16);
        let angle = resting(layer.heading_at(u32::from(x), u32::from(y)));
        let light = light_at(&layer, Position::primary(x, y));
        let head = lit(head_dab((x, y), angle, picture), light);
        layer.marks.push(head);
    }
    layer
}

fn head_dab((x, y): (u16, u16), angle: u16, picture: SpriteId) -> Dab {
    Dab {
        at: (middle(x), middle(y)),
        size: (TILE, TILE),
        angle,
        picture: Some(picture),
        color: (255, 255, 255, 255),
        glow: false,
    }
}

/// The way the turret at `at` faces; `None` when there is none any more.
fn facing(engine: &GameEngine, at: Position) -> Option<Heading> {
    let map = &engine.grids().get(at.grid)?.level(at.z)?.tile_map;
    let turret = map.tile(at.x, at.y) == Some(TileKind::LaserTurret);
    turret.then(|| map.heading(at.x, at.y))
}

/// Which way a head points on a turret facing `facing`.
fn resting(facing: Heading) -> u16 {
    angle_of(i64::from(facing.dx()), i64::from(facing.dy()))
}

/// `angle` turned towards `goal`, the short way round, by at most `most`.
fn swung(angle: u16, goal: u16, most: u16) -> u16 {
    let off = goal.wrapping_sub(angle) as i16;
    if off.unsigned_abs() <= most {
        goal
    } else if off > 0 {
        angle.wrapping_add(most)
    } else {
        angle.wrapping_sub(most)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
    use crate::game::grid::GridOwner;
    use crate::game::world::{Decoration, SubfloorKind, TileMap};
    use crate::render::snapshot::build_snapshot;

    const TURRET: (u16, u16) = (4, 4);

    /// A hall of the player's with a turret by a reactor, facing south.
    fn engine() -> (GameEngine, Position) {
        let mut map = TileMap::filled(24, 12, TileKind::Floor);
        for x in 2..=6 {
            map.lay(x, 5, SubfloorKind::Cable).unwrap();
        }
        let at = Position::primary(TURRET.0, TURRET.1);
        map.set_tile(at.x, at.y, TileKind::LaserTurret).unwrap();
        let mut engine = GameEngine::new(map);
        engine.grids_mut().primary_mut().owner = GridOwner::Player;
        engine.spawn_with_id((Position::primary(4, 6), Decoration { kind: 1 }));
        engine.tick();
        (engine, at)
    }

    /// The angle of the one head on `snapshot`.
    fn drawn(engine: &GameEngine, snapshot: &RenderSnapshot) -> u16 {
        let picture = SpriteRegistry::new(engine.defs()).effect(Effect::TurretHead);
        let heads = snapshot.marks.iter();
        let heads: Vec<_> = heads.filter(|m| m.picture == Some(picture)).collect();
        assert_eq!(heads.len(), 1);
        assert_eq!(heads[0].at, (middle(TURRET.0), middle(TURRET.1)));
        heads[0].angle
    }

    #[test]
    fn a_head_rests_the_way_its_turret_faces() {
        let (mut engine, at) = engine();
        assert_eq!(drawn(&engine, &build_snapshot(&engine)), 0x4000, "south");
        let map = engine.tile_map_mut();
        map.set_heading(at.x, at.y, Heading::W).unwrap();
        assert_eq!(drawn(&engine, &build_snapshot(&engine)), 0x8000, "west");
    }

    #[test]
    fn a_head_points_exactly_the_way_its_turret_fires() {
        let (mut engine, at) = engine();
        let foe = Position::primary(at.x + 7, at.y + 1);
        spawn_raider(&mut engine.ecs, foe, RAIDER_FACTION);
        let mut heads = TurretHeads::default();
        let mut fired = None;
        for _ in 0..20 {
            engine.tick();
            heads.tick(&engine);
            let mut traces = engine.shot_traces().iter();
            fired = traces
                .find(|t| t.weapon == Weapon::LaserTurret && t.fired == Some(at))
                .map(|t| angle_of(t.to.0 - t.from.0, t.to.1 - t.from.1));
            if fired.is_some() {
                break;
            }
        }
        let mut snapshot = build_snapshot(&engine);
        heads.apply(&mut snapshot, &engine, Instant::now());
        assert_eq!(Some(drawn(&engine, &snapshot)), fired);
        assert!(!matches!(fired, Some(0 | 0x4000 | 0x8000 | 0xC000)));
    }

    #[test]
    fn a_head_swings_the_short_way_and_stops_on_its_goal() {
        assert_eq!(swung(100, 300, 50), 150);
        assert_eq!(swung(300, 100, 50), 250);
        assert_eq!(swung(100, 65500, 50), 50, "back over east");
        assert_eq!(swung(20, 65500, 50), 65506);
        assert_eq!(swung(100, 120, 50), 120);
    }
}
