//! Entity sprites of a grid, as quads. Both renderers use these for every
//! grid but the one the player is on (the CPU one draws that grid with its
//! sprite renderer, which never turns).

use super::{light_mul, ImageKey, Pose, Quad, Space};
use crate::render::graphics::camera::Camera;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics::framebuffer::Color;
use crate::render::lighting::drawn_level;
use crate::render::snapshot::RenderSnapshot;

/// Entities of a grid at `pose`, sorted by layer then by how low their foot
/// is along their "up" (lower in front). Entities with no registered sprite
/// draw a magenta tile.
///
/// Each sprite stands on its foot point (bottom centre of its tile), which
/// moves with the grid, and is turned by `up`: the angle of the root of the
/// grid's dock tree in the frame ([`crate::render::snapshot::GridLayer::sprite_up`]).
/// So a free-flying ship's crew turn with the ship at any angle, and a ship
/// docked a quarter turn round keeps its crew upright to its root. The
/// heading that picks the image is turned by the quarter turns between the
/// grid and its up, so a crew member walking "east" on a ship docked a
/// quarter turn round shows its south-facing image.
pub fn push_entities(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    pose: Pose,
    up: Pose,
    quads: &mut Vec<Quad>,
) {
    let turns = (pose.quarter_turns() + 4 - up.quarter_turns()) % 4;
    let foot = |position: (u32, u32)| pose.apply(position.0 as f32 + 0.5, position.1 as f32 + 1.0);
    // How low a foot is along "up": lower draws in front.
    let low = |(x, y): (f32, f32)| up.unapply(x, y).1;
    let mut drawn: Vec<_> = snapshot
        .entities
        .iter()
        .filter_map(|e| {
            assets.sprites.images(e.sprite).map(|(images, d)| {
                let heading = e.heading.turned(turns);
                let (sprite, _) = images.sprite_for(heading);
                (e, foot(e.position), sprite, d, images.pick(heading))
            })
        })
        .collect();
    drawn.sort_by(|a, b| {
        a.0.layer
            .cmp(&b.0.layer)
            .then_with(|| low(a.1).total_cmp(&low(b.1)))
            .then_with(|| a.0.position.cmp(&b.0.position))
    });

    let (l, t, r, b) = camera.view_rect();
    for (entity, (foot_x, foot_y), sprite, def, pick) in drawn {
        // Uniform scale that fits the sprite in its size in tiles.
        let (sw, sh) = (sprite.width() as f32, sprite.height() as f32);
        let scale = (def.size_tiles.0 / sw).min(def.size_tiles.1 / sh);
        let (w, h) = (sw * scale, sh * scale);
        // Off screen whatever its turn: the foot is further than its size.
        let reach = w.max(h);
        if foot_x + reach <= l || foot_x - reach >= r || foot_y + reach <= t || foot_y - reach >= b
        {
            continue;
        }
        // The sprite around its foot, turned by `up` about it.
        let left = -w * def.anchor.0;
        let top = -h * def.anchor.1;
        let idx = entity.position.1 as usize * snapshot.width as usize + entity.position.0 as usize;
        let level = drawn_level(snapshot, idx);
        let image = ImageKey::Entity(entity.sprite, pick.image);
        let mut quad = Quad::image(Space::World, [left, top, left + w, top + h], image);
        quad.flip_x = pick.flip_x;
        quad.mul = light_mul(level);
        quad.pose = at_foot(up, foot_x, foot_y);
        quads.push(quad);
    }

    let magenta = Color {
        r: 255,
        g: 0,
        b: 255,
        a: 255,
    };
    for entity in &snapshot.entities {
        if assets.sprites.sprite(entity.sprite).is_some() {
            continue;
        }
        // A tile-sized square standing on the foot point.
        let (x, y) = foot(entity.position);
        let mut quad = Quad::solid(Space::World, [-0.5, -1.0, 0.5, 0.0], magenta);
        quad.pose = at_foot(up, x, y);
        quads.push(quad);
    }
}

/// `up`'s turn, moved to the foot point `(x, y)`.
fn at_foot(up: Pose, x: f32, y: f32) -> Pose {
    Pose { dx: x, dy: y, ..up }
}
