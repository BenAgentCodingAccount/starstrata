//! A shot in the air: its bolt and the tracer behind it.

use super::look::{ShotLook, PX};
use super::place::{angle, place};
use crate::game::guns::ShotTrace;
use crate::game::trig::rotate;
use crate::game::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::render::snapshot::Dab;

/// How far from the middle of the shooter's tile a shot comes into view.
const MUZZLE: i64 = TILE * 2 / 5;

/// The tracer and bolt of `trace` at `blend` of the tick, in world space,
/// the bolt last: nothing once it has ended, or before it leaves the
/// muzzle.
pub(super) fn dabs(trace: &ShotTrace, look: &ShotLook, blend: u32) -> Vec<Dab> {
    let Some(at) = place(trace, blend) else {
        return Vec::new();
    };
    let room = room(trace, at, blend);
    if room <= 0 {
        return Vec::new();
    }
    let angle = angle(trace);
    let tail = look.tracer.min(room);
    let (dx, dy) = rotate(-tail / 2, 0, angle);
    let behind = (at.0 + dx, at.1 + dy);
    let (long, wide) = look.size;
    let (r, g, b, a) = look.bolt;
    let dab = |at, size, color, glow| Dab {
        at,
        size,
        angle,
        picture: None,
        color,
        glow,
    };
    let mut out = Vec::new();
    if let Some(edge) = look.edge {
        out.push(dab(behind, (tail, wide), edge, false));
        out.push(dab(at, (long + 2 * PX, wide + 2 * PX), edge, false));
    }
    if tail > 0 {
        let thin = (tail, wide * 2 / 3);
        out.push(dab(behind, thin, (r, g, b, a / 3), look.glow));
    }
    out.push(dab(at, look.size, look.bolt, look.glow));
    out
}

/// How much room there is for a tracer behind the shot, which is at `at`:
/// one fired this tick has only what it flew since the muzzle.
fn room(trace: &ShotTrace, at: (i64, i64), blend: u32) -> i64 {
    if trace.fired.is_none() {
        return i64::MAX;
    }
    let drifted = |v: i64| v * i64::from(blend) / 65536;
    let x = at.0 - trace.from.0 - drifted(trace.drift.0);
    let y = at.1 - trace.from.1 - drifted(trace.drift.1);
    (x as f64).hypot(y as f64) as i64 - MUZZLE
}
