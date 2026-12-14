//! Entity sprites of a grid, as quads. Both renderers use these for every
//! grid but the one the player is on while nothing turns it (the CPU one
//! then draws that grid with its sprite renderer, which never turns).

use super::{light_mul, ImageKey, Pose, Quad, Space};
use crate::render::graphics::camera::Camera;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics::framebuffer::Color;
use crate::render::lighting::drawn_level;
use crate::render::snapshot::RenderEntity;
use crate::render::snapshot::RenderSnapshot;

/// Entities of a grid at `pose`, sorted by layer then by how low their foot
/// is along their "up" (lower in front). Entities with no registered sprite
/// draw a magenta tile.
///
/// Each sprite stands on its foot point, which moves with the grid, and is
/// turned by `up`: the angle of the root of the grid's dock tree in the
/// frame ([`crate::render::snapshot::GridLayer::sprite_up`]). The foot is
/// the bottom of the tiles the entity covers as seen along `up`, half a
/// tile in from their left ([`foot_point`]), so a sprite always stands on
/// its own tiles: on a ship docked upside down too, and a reactor's sprite
/// over its 2 x 2 wherever the turn puts it.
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
    let foot = |e: &RenderEntity| foot_point(e, pose, up);
    // How low a foot is along "up": lower draws in front.
    let low = |(x, y): (f32, f32)| up.unapply(x, y).1;
    let mut drawn: Vec<_> = snapshot
        .entities
        .iter()
        .filter_map(|e| {
            assets.sprites.images(e.sprite).map(|(images, d)| {
                let heading = e.heading.turned(turns);
                let (sprite, _) = images.sprite_for(heading);
                (e, foot(e), sprite, d, images.pick(heading))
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
        let (x, y) = foot(entity);
        let mut quad = Quad::solid(Space::World, [-0.5, -1.0, 0.5, 0.0], magenta);
        quad.pose = at_foot(up, x, y);
        quads.push(quad);
    }
}

/// Where `entity` stands, in the frame: the bottom of the tiles it covers
/// (its footprint, right of and up from its tile) as seen along `up`, half
/// a tile in from their left. For a one-tile entity that is the bottom
/// centre of its tile along `up`; unturned, `(x + 0.5, y + 1)`.
///
/// The foot is a fixed offset from the footprint's middle, turned by `up`,
/// so as `up` swings (`render::reorient`) a sprite pivots about the middle
/// of its tiles and lands on their new bottom. The footprint's sides along
/// `up` are those of the nearest quarter turn.
pub fn foot_point(entity: &RenderEntity, pose: Pose, up: Pose) -> (f32, f32) {
    let (x, y) = (entity.position.0 as f32, entity.position.1 as f32);
    let (w, h) = (
        f32::from(entity.footprint.0.max(1)),
        f32::from(entity.footprint.1.max(1)),
    );
    let (cx, cy) = pose.apply(x + w / 2.0, y + 1.0 - h / 2.0);
    // Its width and height as seen along `up`.
    let (w, h) = match pose.turns_to(up) % 2 {
        0 => (w, h),
        _ => (h, w),
    };
    let (ox, oy) = up.apply(0.5 - w / 2.0, h / 2.0);
    let (zx, zy) = up.apply(0.0, 0.0);
    (cx + ox - zx, cy + oy - zy)
}

/// `up`'s turn, moved to the foot point `(x, y)`.
fn at_foot(up: Pose, x: f32, y: f32) -> Pose {
    Pose { dx: x, dy: y, ..up }
}
