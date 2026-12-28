//! Reorienting: when a dock or an undock gives a grid a new "up", the
//! window swings it there over [`REORIENT_TIME`] instead of jumping.
//!
//! Every grid of a dock tree stands its images up along the tree's root
//! ([`GridLayer::sprite_up`]). Docking a ship upside down, or undocking it,
//! changes that up by quarter turns in one tick. Nothing physical changes
//! (positions, facings and tiles stay as they were), so only the drawing
//! moves:
//!
//! - **Sprites** (crew, items, the player, objects) pivot about the middle
//!   of the tiles they cover from the old up to the new, eased; their image
//!   is the one for the nearest quarter turn, so a half turn shows the side
//!   view half way.
//! - **Tiles** stay whole quarter turns: the new picture is drawn, with the
//!   old one over it fading out ([`TileFade`]).
//! - **The screen**, aboard, follows the player's grid's eased up
//!   ([`GridLayers::view_turn`]), so the view swings round the player, who
//!   stays upright.
//!
//! A grid's up is tracked against its own frame (the tree's up less the
//! grid's own turn), which only a dock or an undock changes: flying,
//! turning and the player crossing a port start no swing. A grid seen for
//! the first time, or again after leaving the view, starts settled.
//! Presentation only: the simulation never sees any of this (AGENTS.md
//! Rule #1).
//!
//! [`GridLayer::sprite_up`]: crate::render::snapshot::GridLayer::sprite_up
//! [`GridLayers::view_turn`]: crate::render::snapshot::GridLayers::view_turn

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::game::GridId;
use crate::render::snapshot::{RenderSnapshot, TileFade};

/// How long a swing to a new up takes.
pub const REORIENT_TIME: Duration = Duration::from_millis(400);

/// A quarter turn as a binary angle.
const QUARTER: u16 = 0x4000;

/// How far through a swing `age` old is that takes `time`: 0 at its start, 1
/// once settled.
pub(super) fn eased(age: Duration, time: Duration) -> f32 {
    let t = (age.as_secs_f32() / time.as_secs_f32()).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One grid's up, against its own frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Swing {
    /// The up it is swinging to (whole quarter turns).
    target: u16,
    /// The up it was shown at when the swing began.
    from: u16,
    /// The quarter turn its tiles stood at before.
    from_tiles: u16,
    /// When the swing began; `None` once settled.
    start: Option<Instant>,
}

impl Swing {
    fn settled(up: u16) -> Self {
        Swing {
            target: up,
            from: up,
            from_tiles: up,
            start: None,
        }
    }

    /// How far through the swing, eased: 0 at its start, 1 once settled.
    fn eased(&self, now: Instant) -> f32 {
        let Some(start) = self.start else { return 1.0 };
        eased(now.saturating_duration_since(start), REORIENT_TIME)
    }

    /// The up shown now.
    fn shown(&self, now: Instant) -> u16 {
        let e = self.eased(now);
        let mut delta = i32::from(self.target.wrapping_sub(self.from) as i16);
        // A half turn goes clockwise.
        if delta == i32::from(i16::MIN) {
            delta = -delta;
        }
        self.from
            .wrapping_add((delta as f32 * e).round() as i32 as u16)
    }

    /// Start swinging to `up` from wherever it is shown now; the tiles fade
    /// from whichever picture showed more.
    fn retarget(&mut self, up: u16, now: Instant) {
        let tiles = if self.eased(now) < 0.5 {
            self.from_tiles
        } else {
            self.target
        };
        *self = Swing {
            target: up,
            from: self.shown(now),
            from_tiles: tiles,
            start: Some(now),
        };
    }
}

/// The swings in progress, by grid. Kept by the window between frames.
#[derive(Debug, Default)]
pub struct Reorient {
    grids: BTreeMap<GridId, Swing>,
}

impl Reorient {
    /// Ease every grid in `snapshot` that is swinging to a new up: its
    /// `sprite_up` (and so, aboard, the view) and its `tile_fade`.
    pub fn apply(&mut self, snapshot: &mut RenderSnapshot, now: Instant) {
        let grids = &mut snapshot.grids;
        let mut seen = vec![grids.id];
        self.ease(grids.id, 0, &mut grids.sprite_up, &mut grids.tile_fade, now);
        for layer in &mut grids.others {
            seen.push(layer.id);
            self.ease(
                layer.id,
                layer.pose.angle,
                &mut layer.sprite_up,
                &mut layer.tile_fade,
                now,
            );
        }
        self.grids.retain(|id, _| seen.contains(id));
    }

    /// Whether any grid is still swinging: the window keeps drawing frames
    /// until this is false (one more after the last swing ends, to settle).
    pub fn swinging(&self) -> bool {
        self.grids.values().any(|s| s.start.is_some())
    }

    /// Forget every grid, as when another game is loaded: nothing swings
    /// on the first frame of a different world.
    pub fn clear(&mut self) {
        self.grids.clear();
    }

    /// One grid at `turn` in the frame, its up `sprite_up` in the frame.
    fn ease(
        &mut self,
        id: GridId,
        turn: u16,
        sprite_up: &mut u16,
        tile_fade: &mut Option<TileFade>,
        now: Instant,
    ) {
        // Against its own frame, to whole quarter turns (a docked grid's up
        // is one; blending a moving tree's poses can leave a hair over).
        let up = sprite_up.wrapping_sub(turn).wrapping_add(QUARTER / 2) & !(QUARTER - 1);
        let swing = self.grids.entry(id).or_insert(Swing::settled(up));
        if swing.target != up {
            swing.retarget(up, now);
        }
        let e = swing.eased(now);
        if e >= 1.0 {
            swing.start = None;
            return;
        }
        *sprite_up = turn.wrapping_add(swing.shown(now));
        if swing.from_tiles != swing.target {
            *tile_fade = Some(TileFade {
                from_up: turn.wrapping_add(swing.from_tiles),
                alpha: ((1.0 - e) * 255.0).round() as u8,
            });
        }
    }
}

#[cfg(test)]
mod tests;
