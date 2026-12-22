//! Where things shots show are: from the world they fly in to the grids
//! they hit and the frame being drawn.

use crate::game::guns::ShotTrace;
use crate::game::world::Position;
use crate::game::{GameEngine, GridTransform, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::lighting::{brightness, drawn_level};
use crate::render::snapshot::{Dab, RenderSnapshot};

/// The middle of tile `v` on one axis.
pub(in crate::render) fn middle(v: u16) -> i64 {
    i64::from(v) * TILE + TILE / 2
}

/// The world level the player sees.
pub(super) fn view_level(engine: &GameEngine) -> i16 {
    engine.view_grid().transform.level + engine.view_z()
}

/// The way `trace` flies, in world space, apart from the drift it shares
/// with the grid it was fired from.
pub(super) fn angle(trace: &ShotTrace) -> u16 {
    let part = |v: i64| v * i64::from(trace.until) / 65536;
    let x = trace.to.0 - trace.from.0 - part(trace.drift.0);
    let y = trace.to.1 - trace.from.1 - part(trace.drift.1);
    angle_of(x, y)
}

/// Which way `(x, y)` points, as a binary angle (0 is east, clockwise).
pub(in crate::render) fn angle_of(x: i64, y: i64) -> u16 {
    let turns = (y as f64).atan2(x as f64) / std::f64::consts::TAU;
    (turns * 65536.0).round() as i64 as u16
}

/// Where the grid of `tile` was when `trace` got where it ended.
fn pose_at(engine: &GameEngine, tile: Position, trace: &ShotTrace) -> GridTransform {
    let grid = engine.grids().get(tile.grid);
    grid.map_or(GridTransform::IDENTITY, |g| g.drawn_transform(trace.until))
}

/// Where `trace` ended, in the tile space of `tile`'s grid.
pub(super) fn point_on(engine: &GameEngine, tile: Position, trace: &ShotTrace) -> (i64, i64) {
    pose_at(engine, tile, trace).from_parent(trace.to.0, trace.to.1)
}

/// The way `trace` flies as `tile`'s grid sees it.
pub(in crate::render) fn angle_on(engine: &GameEngine, tile: Position, trace: &ShotTrace) -> u16 {
    angle(trace).wrapping_sub(pose_at(engine, tile, trace).angle)
}

/// Where `trace` is `blend` of the way through the tick, in world space;
/// `None` once it has ended.
pub(super) fn place(trace: &ShotTrace, blend: u32) -> Option<(i64, i64)> {
    if trace.end.is_some() && blend >= trace.until {
        return None;
    }
    let (t, until) = (i64::from(blend), i64::from(trace.until.max(1)));
    let on = |a: i64, b: i64| a + (b - a) * t.min(until) / until;
    Some((on(trace.from.0, trace.to.0), on(trace.from.1, trace.to.1)))
}

/// The drawn layer of the grid and level of `tile`, if it is in view, with
/// where its grid sits in the frame.
pub(in crate::render) fn layer_of<'a>(
    snapshot: &'a mut RenderSnapshot,
    engine: &GameEngine,
    tile: Position,
) -> Option<(&'a mut RenderSnapshot, GridTransform)> {
    let level = engine.grids().get(tile.grid)?.transform.level + tile.z;
    if level != view_level(engine) {
        return None;
    }
    if snapshot.grids.id == tile.grid {
        return Some((snapshot, GridTransform::IDENTITY));
    }
    let others = &mut snapshot.grids.others;
    let layer = others.iter_mut().find(|l| l.id == tile.grid)?;
    Some((&mut layer.snapshot, layer.pose))
}

/// How brightly the tile `tile` of `layer` is drawn.
pub(in crate::render) fn light_at(layer: &RenderSnapshot, tile: Position) -> u8 {
    let i = usize::from(tile.y) * layer.width as usize + usize::from(tile.x);
    brightness(drawn_level(layer, i))
}

/// `dab` in light of `light`, unless it shines.
pub(in crate::render) fn lit(dab: Dab, light: u8) -> Dab {
    if dab.glow {
        return dab;
    }
    let (r, g, b, a) = dab.color;
    let dim = |c: u8| (u16::from(c) * u16::from(light) / 255) as u8;
    Dab {
        color: (dim(r), dim(g), dim(b), a),
        ..dab
    }
}

/// `dab` of a grid at `pose`, in the frame.
pub(in crate::render) fn seen_from(pose: GridTransform, dab: Dab) -> Dab {
    Dab {
        at: pose.to_parent(dab.at.0, dab.at.1),
        angle: dab.angle.wrapping_add(pose.angle),
        ..dab
    }
}
