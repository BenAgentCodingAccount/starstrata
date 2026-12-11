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
/// is in the frame (lower in front). Entities with no registered sprite
/// draw a magenta tile.
///
/// Sprites are drawn standing up in the frame whatever the grid's turn:
/// the foot point (bottom centre of the entity's tile) moves with the
/// grid, the sprite is not turned, and the heading that picks its image is
/// turned by the grid's quarter turns, so a crew member walking "east" on
/// a ship docked a quarter turn round shows its south-facing image. The
/// quads carry no pose: their rectangles are already in the frame.
pub fn push_entities(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    pose: Pose,
    quads: &mut Vec<Quad>,
) {
    let turns = pose.quarter_turns();
    let foot = |position: (u32, u32)| pose.apply(position.0 as f32 + 0.5, position.1 as f32 + 1.0);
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
            .then_with(|| a.1 .1.total_cmp(&b.1 .1))
            .then_with(|| a.0.position.cmp(&b.0.position))
    });

    let (l, t, r, b) = camera.view_rect();
    for (entity, (foot_x, foot_y), sprite, def, pick) in drawn {
        // Uniform scale that fits the sprite in its size in tiles.
        let (sw, sh) = (sprite.width() as f32, sprite.height() as f32);
        let scale = (def.size_tiles.0 / sw).min(def.size_tiles.1 / sh);
        let (w, h) = (sw * scale, sh * scale);
        let left = foot_x - w * def.anchor.0;
        let top = foot_y - h * def.anchor.1;
        let rect = [left, top, left + w, top + h];
        if rect[2] <= l || rect[0] >= r || rect[3] <= t || rect[1] >= b {
            continue;
        }
        let idx = entity.position.1 as usize * snapshot.width as usize + entity.position.0 as usize;
        let level = drawn_level(snapshot, idx);
        let image = ImageKey::Entity(entity.sprite, pick.image);
        let mut quad = Quad::image(Space::World, rect, image);
        quad.flip_x = pick.flip_x;
        quad.mul = light_mul(level);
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
        let rect = [x - 0.5, y - 0.5, x + 0.5, y + 0.5];
        quads.push(Quad::solid(Space::World, rect, magenta));
    }
}
