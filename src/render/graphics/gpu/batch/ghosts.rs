//! [`Ghost`]s as quads, for both renderers: each building's picture stood
//! upright along the dock tree's up like the tiles, its edge, and the mark
//! on the side it faces.

use super::{ImageKey, Pose, Quad, Space};
use crate::game::heading::Heading;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics::framebuffer::Color as Rgba;
use crate::render::snapshot::{Color, RenderSnapshot, SpriteId};

/// The edge's width, in tiles.
const EDGE: f32 = 1.0 / 16.0;

/// Draw the ghosts of `layer`, on a grid at `pose` whose pictures stand along `up`.
pub fn push_ghosts(
    assets: &RenderAssets,
    layer: &RenderSnapshot,
    pose: Pose,
    up: Pose,
    quads: &mut Vec<Quad>,
) {
    let turns = pose.turns_to(up);
    for ghost in &layer.ghosts {
        let first = quads.len();
        let (x, y) = (f32::from(ghost.at.0), f32::from(ghost.at.1));
        let (w, h) = (f32::from(ghost.size.0), f32::from(ghost.size.1));
        let (top, right) = (y + 1.0 - h, x + w);
        let tile = [x, top, right, y + 1.0];
        let facing = ghost.facing.unwrap_or_default().turned(turns);
        if let Some(fill) = ghost.fill {
            quads.push(solid(tile, fill));
        }
        let (r, g, b, a) = ghost.color;
        let laid = ghost
            .laid
            .and_then(|kind| assets.tilemap.planned_slot(layer, kind, ghost.at, turns));
        if let Some((kind, mask)) = laid {
            let key = ImageKey::Laid(kind as u8, mask);
            let mut quad = Quad::image(Space::World, tile, key);
            quad.mul = [r, g, b, a];
            quads.push(quad);
        }
        if let Some((part, shape)) = ghost.shaped {
            let id = assets.shaped.picture(part, shape.turned(turns), 0);
            if assets.sprites.images(id).is_some() {
                let mut quad = shaped_quad(tile, id);
                quad.mul = blueprint((r, g, b, a));
                quads.push(quad);
            }
        }
        let drawn = laid.is_some() || ghost.shaped.is_some();
        let picture = ghost.picture.filter(|_| !drawn);
        let images = picture.and_then(|id| assets.sprites.images(id));
        if let Some((id, (images, _))) = picture.zip(images) {
            let pick = images.pick(facing);
            let mut quad = Quad::image(Space::World, tile, ImageKey::Entity(id, pick.image));
            quad.flip_x = pick.flip_x;
            quad.mul = [r, g, b, a];
            quads.push(quad);
        }
        for rect in [
            [x, top, right, top + EDGE],
            [x, y + 1.0 - EDGE, right, y + 1.0],
            [x, top + EDGE, x + EDGE, y + 1.0 - EDGE],
            [right - EDGE, top + EDGE, right, y + 1.0 - EDGE],
        ] {
            quads.extend(ghost.edge.map(|edge| solid(rect, edge)));
        }
        if let (Some(color), Some(_)) = (ghost.front, ghost.facing) {
            // An arrow head on the front edge, in three steps.
            let (dx, dy) = facing.offset();
            let (dx, dy) = (f32::from(dx), f32::from(dy));
            for (out, half) in [(0.36, 0.2), (0.42, 0.13), (0.48, 0.06)] {
                let (cx, cy) = (x + 0.5 + dx * out, y + 0.5 + dy * out);
                let (w, h) = (dy.abs() * half + 0.03, dx.abs() * half + 0.03);
                quads.push(solid([cx - w, cy - h, cx + w, cy + h], color));
            }
        }
        let own = match turns {
            0 => pose,
            _ => pose.upright_about(up, x + 0.5, y + 0.5),
        };
        for quad in &mut quads[first..] {
            quad.pose = own;
        }
        let art = ghost
            .art
            .map(|art| super::paint::art_quads(&art, (x, y), pose));
        quads.extend(art.into_iter().flatten().flatten());
    }
}

/// The picture `id` of a shaped piece on `tile`: half a tile taller.
fn shaped_quad([x0, y0, x1, y1]: [f32; 4], id: SpriteId) -> Quad {
    let rect = [x0, y0 - super::shapes::ABOVE, x1, y1];
    Quad::image(Space::World, rect, ImageKey::Entity(id, Heading::S))
}

/// `color` as blue as other blueprints' pictures, which are tinted as they
/// load ([`crate::render::graphics::blueprint_tint`]).
fn blueprint((r, g, b, a): Color) -> [u8; 4] {
    let part = |v: u8, of: u32| (u32::from(v) * of / 255) as u8;
    [part(r, 160), part(g, 205), b, part(a, 205)]
}

fn solid(rect: [f32; 4], (r, g, b, a): Color) -> Quad {
    Quad::solid(Space::World, rect, Rgba { r, g, b, a })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::construction::{SiteAction, Structure};
    use crate::game::heading::Heading;
    use crate::game::{Defs, GameEngine};
    use crate::render::snapshot::Ghost;
    use crate::render::sprite_registry::SpriteRegistry;

    /// On a grid docked a quarter turn round, a bunk facing south there
    /// shows the picture of the way it faces on screen.
    #[test]
    fn a_ghost_is_the_real_picture_the_way_it_faces_on_screen() {
        let defs = Defs::builtin();
        let mut assets = RenderAssets::new();
        assets.load_from(std::path::Path::new("assets"), defs);
        let bunk = SiteAction::Build(Structure::Bunk);
        let id = SpriteRegistry::new(defs).ghost(bunk).unwrap();
        let mut layer = crate::render::build_snapshot(&GameEngine::new_with_test_room());
        layer.ghosts = vec![Ghost::planned(defs, (2, 3), bunk, Some(Heading::S))];
        let picture = |pose| {
            let mut quads = Vec::new();
            push_ghosts(&assets, &layer, pose, Pose::IDENTITY, &mut quads);
            let quad = quads
                .iter()
                .find(|q| matches!(q.image, ImageKey::Entity(..)));
            quad.map(|q| (q.image, q.flip_x)).unwrap()
        };
        assert_eq!(
            picture(Pose::IDENTITY),
            (ImageKey::Entity(id, Heading::S), false)
        );
        assert_eq!(
            picture(Pose::turn(0x4000)),
            (ImageKey::Entity(id, Heading::E), true),
            "west is the east picture mirrored"
        );
    }

    /// A run of cable planned beside one that is laid joins up with it and
    /// with itself.
    #[test]
    fn a_planned_run_is_one_line() {
        use crate::game::world::{Position, SubfloorKind::Cable2};
        let mut assets = RenderAssets::new();
        assets.load_from(std::path::Path::new("assets"), Defs::builtin());
        let mut engine = GameEngine::new_with_test_room();
        for y in 2..5 {
            engine.tile_map_mut().set_subfloor(3, y, true).unwrap();
        }
        engine.tile_map_mut().lay(3, 2, Cable2).unwrap();
        let (from, to) = (Position::primary(3, 3), Position::primary(3, 4));
        assert_eq!(
            engine.place_line(from, to, SiteAction::Lay(Cable2), None, &[]),
            2
        );
        let layer = crate::render::build_snapshot(&engine);
        let mut quads = Vec::new();
        push_ghosts(&assets, &layer, Pose::IDENTITY, Pose::IDENTITY, &mut quads);
        let masks: Vec<u8> = quads
            .iter()
            .filter_map(|q| match q.image {
                ImageKey::Laid(_, mask) => Some(mask),
                _ => None,
            })
            .collect();
        assert_eq!(masks, [5, 1], "north and south, then its end");
    }
}
