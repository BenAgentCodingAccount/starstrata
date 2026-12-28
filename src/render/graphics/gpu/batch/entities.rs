//! Entity sprites of a grid, as quads. Both renderers use these for every
//! grid but the one the player is on while nothing turns it (the CPU one
//! then draws that grid with its sprite renderer, which never turns).

use super::glow::{entity_glow, glow_quad};
use super::{light_mul, tinted, ImageKey, Pose, Quad, Space};
use crate::game::heading::Heading;
use crate::render::graphics::camera::Camera;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics::framebuffer::Color;
use crate::render::graphics::heading_images::Pick;
use crate::render::graphics::sprite_loader::Sprite;
use crate::render::graphics::sprite_renderer::SpriteDef;
use crate::render::lighting::drawn_level;
use crate::render::snapshot::RenderEntity;
use crate::render::snapshot::{RenderSnapshot, SpriteId};

/// Entities of a grid at `pose`, sorted by layer then by how low their foot
/// is along their "up" (lower in front). Entities with no registered sprite
/// draw a magenta tile.
/// A character draws its sprite layers (body and gear,
/// [`RenderEntity::sprites`]) bottom to top on the same foot; a layer with
/// no images is skipped.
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
///
/// Each sprite is lit by its tile's light level, in its light's colour
/// ([`RenderSnapshot::light_hue`]) when `shine.coloured`, and its glow mask
/// goes over it when `shine.glow` ([`super::glow`]).
pub fn push_entities(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    pose: Pose,
    up: Pose,
    shine: Shine,
    quads: &mut Vec<Quad>,
) {
    let coloured = shine.coloured;
    let turns = (pose.quarter_turns() + 4 - up.quarter_turns()) % 4;
    let foot = |e: &RenderEntity| foot_point(e, pose, up);
    // How low a foot is along "up": lower draws in front.
    let low = |(x, y): (f32, f32)| up.unapply(x, y).1;
    // Entities whose own sprite is registered; each draws its layers.
    let mut drawn: Vec<_> = snapshot
        .entities
        .iter()
        .filter(|e| assets.sprites.images(e.sprite).is_some())
        .map(|e| (e, foot(e)))
        .collect();
    drawn.sort_by(|a, b| {
        a.0.layer
            .cmp(&b.0.layer)
            .then_with(|| low(a.1).total_cmp(&low(b.1)))
            .then_with(|| a.0.position.cmp(&b.0.position))
    });

    let view = camera.view_rect();
    for (entity, foot) in drawn {
        // Lying down they turn with the grid itself, as the bed does.
        let heading = match entity.lying {
            Some(_) => entity.heading,
            None => entity.heading.turned(turns),
        };
        // Body and gear, bottom to top; a layer with no images is skipped.
        for &id in entity.sprites() {
            if let Some((images, def)) = assets.sprites.images(id) {
                let (sprite, _) = images.sprite_for(heading);
                let pick = images.pick(heading);
                let at = Placed {
                    snapshot,
                    view,
                    pose,
                    up,
                    foot,
                    coloured,
                };
                if let Some(quad) = at.quad(entity, id, sprite, def, pick) {
                    quads.push(quad);
                    let glow = shine.glow.then(|| entity_glow(assets, id, pick.image));
                    if let Some(key) = glow.flatten() {
                        quads.push(glow_quad(&quad, key));
                    }
                }
            }
        }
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

/// How a layer's entities are lit.
#[derive(Debug, Clone, Copy, Default)]
pub struct Shine {
    /// Light each in its tile's light colour.
    pub coloured: bool,
    /// Draw glow masks over them.
    pub glow: bool,
}

/// Where an entity's sprites go this frame.
struct Placed<'a> {
    snapshot: &'a RenderSnapshot,
    /// The camera's view rect `(l, t, r, b)`.
    view: (f32, f32, f32, f32),
    /// The grid's, and that of the way its people stand.
    pose: Pose,
    up: Pose,
    /// The entity's foot point ([`foot_point`]).
    foot: (f32, f32),
    /// Light it in its tile's light colour.
    coloured: bool,
}

impl Placed<'_> {
    /// The quad of sprite `id` (its image `sprite` for the pick `pick`,
    /// drawn as `def`) on `entity`, or `None` when it is off screen.
    fn quad(
        &self,
        entity: &RenderEntity,
        id: SpriteId,
        sprite: &Sprite,
        def: SpriteDef,
        pick: Pick,
    ) -> Option<Quad> {
        let (l, t, r, b) = self.view;
        let (foot_x, foot_y) = self.foot;
        // Uniform scale that fits the sprite in its size in tiles.
        let (sw, sh) = (sprite.width() as f32, sprite.height() as f32);
        let scale = (def.size_tiles.0 / sw).min(def.size_tiles.1 / sh);
        let (w, h) = (sw * scale, sh * scale);
        // Off screen whatever its turn: the foot is further than its size.
        let reach = w.max(h * def.anchor.1.max(1.0));
        if foot_x + reach <= l || foot_x - reach >= r || foot_y + reach <= t || foot_y - reach >= b
        {
            return None;
        }
        // The sprite around its foot, turned by `up` about it.
        let left = -w * def.anchor.0;
        let top = -h * def.anchor.1;
        let snapshot = self.snapshot;
        let idx = entity.position.1 as usize * snapshot.width as usize + entity.position.0 as usize;
        let level = drawn_level(snapshot, idx);
        let image = ImageKey::Entity(id, pick.image);
        let mut quad = Quad::image(Space::World, [left, top, left + w, top + h], image);
        quad.flip_x = pick.flip_x;
        quad.mul = light_mul(level);
        if self.coloured {
            if let Some(hue) = snapshot.light_hue.get(idx) {
                quad.mul = tinted(quad.mul, *hue);
            }
        }
        quad.pose = at_foot(self.up, foot_x, foot_y);
        if let Some(head) = entity.lying {
            let middle = middle_over(self.up, (foot_x, foot_y));
            lay(&mut quad, self.pose, head, middle, (w, h));
        }
        Some(quad)
    }
}

/// Half a tile "up" from the foot of a tile, along `up`: its middle.
fn middle_over(up: Pose, foot: (f32, f32)) -> (f32, f32) {
    (foot.0 + 0.5 * up.sin, foot.1 - 0.5 * up.cos)
}

/// Turn `quad` (a `w` by `h` sprite) about `middle` so that its top, the
/// head, is toward `head` on a grid at `pose`: a person lying down.
fn lay(quad: &mut Quad, pose: Pose, head: Heading, middle: (f32, f32), (w, h): (f32, f32)) {
    let (x, y) = (f32::from(head.dx()), f32::from(head.dy()));
    let (x, y) = (x * pose.cos - y * pose.sin, x * pose.sin + y * pose.cos);
    quad.rect = [-w / 2.0, -h / 2.0, w / 2.0, h / 2.0];
    quad.pose = Pose {
        cos: -y,
        sin: x,
        dx: middle.0,
        dy: middle.1,
    };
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
    let (x, y) = (
        entity.position.0 as f32 + entity.spot.in_tiles().0,
        entity.position.1 as f32 + entity.spot.in_tiles().1,
    );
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

#[cfg(test)]
mod lying_tests {
    use super::*;

    /// Where the top of a sprite laid with its head toward `head` lands,
    /// from the middle of its tile.
    fn top(pose: Pose, head: Heading) -> (i32, i32) {
        let mut quad = Quad::image(Space::World, [0.0; 4], ImageKey::White);
        let middle = middle_over(Pose::IDENTITY, (3.5, 5.0));
        assert_eq!(middle, (3.5, 4.5));
        lay(&mut quad, pose, head, middle, (1.0, 1.0));
        assert_eq!(quad.rect, [-0.5, -0.5, 0.5, 0.5]);
        let (x, y) = quad.pose.apply(0.0, -0.5);
        let from = |v: f32, m: f32| ((v - m) * 2.0).round() as i32;
        (from(x, middle.0), from(y, middle.1))
    }

    #[test]
    fn a_head_lies_where_it_points_and_turns_with_the_grid() {
        let quarter = Pose {
            cos: 0.0,
            sin: 1.0,
            ..Pose::IDENTITY
        };
        for head in Heading::ALL {
            let (x, y) = (i32::from(head.dx()), i32::from(head.dy()));
            assert_eq!(top(Pose::IDENTITY, head), (x, y));
            assert_eq!(top(quarter, head), (-y, x), "a quarter clockwise");
        }
    }
}
