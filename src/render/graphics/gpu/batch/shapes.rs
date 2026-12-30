//! Walls and windows that fill only part of their tile, and the roofs over
//! them, as quads: over the floor that [`super::push_tiles`] drew there.
//! Their pictures are half a tile taller than a tile: a front that ends in
//! a slant reaches up over the wall behind it.

use super::tiles::{slot_quad, tile_light};
use super::{visible_tiles, ImageKey, Quad, TilesAt};
use crate::game::world::{Heading, TileKind, TileShape};
use crate::render::graphics::camera::Camera;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics::tilemap_renderer::{is_drawn, turn_mask, SpriteSlot};
use crate::render::snapshot::RenderSnapshot;
use crate::render::sprite_registry::ShapedPart;

/// How far a shaped tile's picture goes up over the tile behind it, in
/// tiles.
pub(super) const ABOVE: f32 = 0.5;

/// The part a shaped tile of `kind` is drawn as.
pub(super) fn part_of(kind: TileKind) -> ShapedPart {
    match kind {
        TileKind::Window => ShapedPart::Window,
        TileKind::BrokenWindow => ShapedPart::BrokenWindow,
        TileKind::AsteroidRock => ShapedPart::Rock,
        _ => ShapedPart::Wall,
    }
}

/// The quad of `part` of the shaped tile `(tx, ty)`, lit and stood up as
/// its tile is.
pub(super) fn shaped_quad(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    at: TilesAt,
    (tx, ty): (u32, u32),
    shape: TileShape,
    part: ShapedPart,
) -> Option<Quad> {
    let turns = at.pose.turns_to(at.up);
    let unpowered = Default::default();
    let tilemap = &assets.tilemap;
    let mut look = tilemap.tile_look_turned(snapshot, tx, ty, &unpowered, turns);
    // Turned, the shader would light what is above from the wrong tile.
    let light = match turns {
        0 => tile_light(at.light, &mut look, turns),
        _ => None,
    };
    let mask = turn_mask(tilemap.shape_mask(snapshot, (tx, ty), shape), turns);
    let ends = (mask & 1) | (mask >> 2 & 1) << 1;
    let id = assets.shaped.picture(part, shape.turned(turns), ends);
    assets.sprites.images(id)?;
    let (x, y) = (tx as f32, ty as f32);
    let rect = [x, y - ABOVE, x + 1.0, y + 1.0];
    // Any slot does for a picture: only its image is replaced.
    let mut quad = slot_quad(
        SpriteSlot::Ledge(0),
        &look,
        snapshot.atmos_overlay,
        rect,
        false,
    );
    quad.image = ImageKey::Entity(id, Heading::S);
    quad.light = light;
    quad.pose = match turns {
        0 => at.pose,
        _ => at.pose.upright_about(at.up, x + 0.5, y + 0.5),
    };
    Some(quad)
}

/// The shaped tiles of `snapshot` in view, right after its tiles and paint
/// with the same `at`.
pub fn push_shapes(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    at: TilesAt,
    quads: &mut Vec<Quad>,
) {
    if snapshot.shapes.is_empty() {
        return;
    }
    let (x0, y0, x1, y1) = visible_tiles(camera, at.pose);
    let unpowered = Default::default();
    // One row more below: its pictures reach up into view.
    for ty in y0.max(0) as u32..(y1.max(0) as u32 + 1).min(snapshot.height) {
        for tx in x0.max(0) as u32..(x1.max(0) as u32).min(snapshot.width) {
            let idx = ty as usize * snapshot.width as usize + tx as usize;
            let Some(shape) = snapshot.shape_at(idx).filter(|_| snapshot.drawn_at(idx)) else {
                continue;
            };
            let kind = snapshot.tiles[idx];
            let mut part = part_of(kind);
            if snapshot.roof_at(idx) {
                let look = assets.tilemap.tile_look(snapshot, tx, ty, &unpowered);
                // Over a floor the whole tile is roofed.
                if is_drawn(snapshot, tx, ty, &look) {
                    continue;
                }
                part = match kind {
                    TileKind::Window => ShapedPart::RoofWindow,
                    _ => ShapedPart::Roof,
                };
            }
            quads.extend(shaped_quad(assets, snapshot, at, (tx, ty), shape, part));
        }
    }
}
