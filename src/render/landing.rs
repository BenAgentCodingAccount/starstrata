//! Landing: when the possessed person catches hold of a hull after drifting,
//! the view swings from the up they drifted by to the hull's, and glides
//! from where they were onto their tile, instead of jumping.
//!
//! The same time and easing as a dock's ([`crate::render::reorient`]).
//! Presentation only: the simulation never sees any of this.

use std::time::Instant;

use bevy_ecs::entity::Entity;

use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::reorient::{eased, REORIENT_TIME};
use crate::render::snapshot::{Afloat, RenderSnapshot};

/// Farther than anyone reaches for a hold, they were put there: no glide.
const FARTHEST: i64 = 4 * TILE;

/// Someone adrift, as last shown.
#[derive(Debug, Clone, Copy)]
struct Seen {
    who: Entity,
    /// The up of the screen and their middle, in their sector.
    up: u16,
    at: (i64, i64),
}

/// What is left to make up at the start of a swing.
#[derive(Debug, Clone, Copy)]
struct Swing {
    who: Entity,
    turn: i16,
    off: (i64, i64),
    start: Instant,
}

/// Kept by the window between frames.
#[derive(Debug, Default)]
pub struct Landing {
    adrift: Option<Seen>,
    swing: Option<Swing>,
}

impl Landing {
    /// Note where someone adrift is, or swing the view of someone who just
    /// landed. After [`crate::render::reorient::Reorient::apply`].
    pub fn apply(&mut self, snapshot: &mut RenderSnapshot, engine: &GameEngine, now: Instant) {
        let Some(who) = engine.player() else {
            self.clear();
            return;
        };
        let grids = &mut snapshot.grids;
        // The world's turn in the frame is the view grid's, the other way.
        let up_of = |turn: u16| grids.world_pose.angle.wrapping_add(turn).wrapping_neg();
        if let Some(afloat) = grids.afloat {
            let (x, y) = afloat.middle;
            self.swing = None;
            self.adrift = Some(Seen {
                who,
                up: up_of(afloat.turn),
                at: grids.world_pose.from_parent(x, y),
            });
            return;
        }
        let Some(at) = engine.player_position() else {
            self.clear();
            return;
        };
        let centre = |v: u16| i64::from(v) * TILE + TILE / 2;
        let centre = (centre(at.x), centre(at.y));
        let turn = grids.view_turn();
        if let Some(seen) = self.adrift.take().filter(|s| s.who == who) {
            let was = grids.world_pose.to_parent(seen.at.0, seen.at.1);
            let off = (was.0 - centre.0, was.1 - centre.1);
            let near = off.0.abs().max(off.1.abs()) <= FARTHEST;
            self.swing = near.then(|| Swing {
                who,
                // As the camera turns: against the up.
                turn: up_of(turn).wrapping_sub(seen.up) as i16,
                off,
                start: now,
            });
        }
        let Some(swing) = self.swing.filter(|s| s.who == who) else {
            self.swing = None;
            return;
        };
        let age = now.saturating_duration_since(swing.start);
        let left = 1.0 - eased(age);
        let part = |v: i64| (v as f64 * f64::from(left)).round() as i64;
        grids.afloat = Some(Afloat {
            middle: (centre.0 + part(swing.off.0), centre.1 + part(swing.off.1)),
            turn: turn.wrapping_add(part(swing.turn.into()) as u16),
        });
        if age >= REORIENT_TIME {
            self.swing = None;
        }
    }

    /// Whether the view still swings: the window keeps drawing frames until
    /// this is false.
    pub fn swinging(&self) -> bool {
        self.swing.is_some()
    }

    /// Forget everyone, as when another game is loaded.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::spacewalk::drift::Drifting;
    use crate::game::spacewalk::test_kit::{pushed_off, HOLD};
    use crate::game::world::Position;
    use crate::render::snapshot::build_snapshot;

    /// The engine's frame `ms` after `t0`: the camera's turn and place.
    fn frame(l: &mut Landing, engine: &GameEngine, t0: Instant, ms: u64) -> (u16, (f32, f32)) {
        let mut s = build_snapshot(engine);
        l.apply(&mut s, engine, t0 + std::time::Duration::from_millis(ms));
        let place = s.grids.afloat.map_or((0.0, 0.0), |a| a.camera());
        (s.grids.view_turn(), place)
    }

    /// Adrift with their up `up`, near the hull.
    fn adrift(up: u16) -> GameEngine {
        let (mut engine, who) = pushed_off(false);
        engine.ecs.get_mut::<Drifting>(who).unwrap().camera_angle = up;
        engine
    }

    fn land(engine: &mut GameEngine) {
        let who = engine.player().unwrap();
        let at = Position::primary(HOLD.0, HOLD.1 + 1);
        engine.ecs.entity_mut(who).remove::<Drifting>().insert(at);
    }

    #[test]
    fn the_view_swings_and_glides_from_drifting_to_the_hull() {
        for up in [0x1555_u16, 0xE000] {
            let mut engine = adrift(up);
            let mut landing = Landing::default();
            let t0 = Instant::now();
            let (turn, place) = frame(&mut landing, &engine, t0, 0);
            assert_eq!(turn, up.wrapping_neg());
            land(&mut engine);
            assert_eq!(
                frame(&mut landing, &engine, t0, 10),
                (turn, place),
                "no jump"
            );
            assert!(landing.swinging());
            let (half, at) = frame(&mut landing, &engine, t0, 210);
            let gone = i32::from(half as i16) * 2 - i32::from(turn as i16);
            assert!(gone.abs() < 4, "half way, the short way round");
            assert!(place.1 < at.1 && at.1 < f32::from(HOLD.1) + 1.5);
            let (turn, at) = frame(&mut landing, &engine, t0, 450);
            assert_eq!(turn, 0);
            assert_eq!(at, (f32::from(HOLD.0) + 0.5, f32::from(HOLD.1) + 1.5));
            assert!(!landing.swinging());
        }
    }

    #[test]
    fn another_person_or_a_far_place_starts_no_swing() {
        let mut engine = adrift(0x2000);
        let mut landing = Landing::default();
        let t0 = Instant::now();
        frame(&mut landing, &engine, t0, 0);
        engine.release_player();
        frame(&mut landing, &engine, t0, 10);
        assert!(!landing.swinging());
        let mut engine = adrift(0x2000);
        frame(&mut landing, &engine, t0, 0);
        let who = engine.player().unwrap();
        let far = Position::primary(HOLD.0 + 30, HOLD.1);
        engine.ecs.entity_mut(who).remove::<Drifting>().insert(far);
        assert_eq!(frame(&mut landing, &engine, t0, 10).0, 0);
        assert!(!landing.swinging());
    }

    #[test]
    fn adrift_the_view_does_not_turn_with_the_grid_they_left() {
        let mut engine = adrift(0x1000);
        let up = |engine: &GameEngine| {
            let s = build_snapshot(engine);
            let turn = s.grids.view_turn();
            s.grids.world_pose.angle.wrapping_add(turn).wrapping_neg()
        };
        assert_eq!(up(&engine), 0x1000);
        let grid = engine.grids_mut().primary_mut();
        grid.transform.angle = 0x3210;
        grid.previous_transform = grid.transform;
        assert_eq!(up(&engine), 0x1000);
        assert_ne!(build_snapshot(&engine).grids.view_turn(), 0xF000);
    }
}
