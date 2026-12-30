//! What is laid over tiles ([`TileCoat`]: a material's frame colour,
//! glass, damage) as quads, for both renderers.

use super::tiles::{slot_quad, tile_light};
use super::{tinted, visible_tiles, DrawLayer, ImageKey, Quad};
use crate::game::world::Heading;
use crate::render::graphics::camera::Camera;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics::tilemap_renderer::{runs_upright, turn_mask, SpriteSlot, TileSource};
use crate::render::snapshot::{SpriteId, TileCoat};

/// The coats of `l`'s tiles in view, each lit and stood up as its tile is.
/// They go over every tile of the layer and under its marks.
pub fn push_coats(assets: &RenderAssets, l: &DrawLayer, camera: &Camera, quads: &mut Vec<Quad>) {
    if l.layer.coats.is_empty() {
        return;
    }
    let (x0, y0, x1, y1) = visible_tiles(camera, l.pose);
    let turns = l.pose.turns_to(l.up.tiles);
    // Coats say nothing about power.
    let unpowered = Default::default();
    for coat in &l.layer.coats {
        let (tx, ty) = (u32::from(coat.x), u32::from(coat.y));
        let seen = (x0..x1).contains(&(tx as i32)) && (y0..y1).contains(&(ty as i32));
        let idx = ty as usize * l.layer.width as usize + tx as usize;
        if !seen || !l.layer.drawn_at(idx) || l.layer.roof_at(idx) {
            continue;
        }
        let tilemap = &assets.tilemap;
        let mut look = tilemap.tile_look_turned(l.layer, tx, ty, &unpowered, turns);
        let light = tile_light(l.light, &mut look, turns);
        let (x, y) = (tx as f32, ty as f32);
        let rect = [x, y, x + 1.0, y + 1.0];
        // Any slot does for a sprite: only its image is replaced.
        let slot = match (coat.picture, look.source) {
            (None, TileSource::Sprite(slot)) => slot,
            (None, _) => continue,
            (Some(_), _) => SpriteSlot::Ledge(0),
        };
        let flip = coat.picture.is_none() && look.flip_x;
        let mut quad = slot_quad(slot, &look, l.layer.atmos_overlay, rect, flip);
        if let Some(first) = coat.picture {
            let sides = coat.goes_on.map_or(0, |sides| turn_mask(sides, turns));
            let id = first + SpriteId::from(sides);
            // A pane in a wall going north and south is seen from the side.
            let heading = match look.source {
                TileSource::Sprite(SpriteSlot::Joined(_, m)) if runs_upright(m) => Heading::E,
                _ => Heading::S,
            };
            let images = assets.sprites.images(id);
            let heading = images.map_or(Heading::S, |(images, _)| images.pick(heading).image);
            quad.image = ImageKey::Entity(id, heading);
        }
        quad.mul = coloured(quad.mul, coat);
        quad.light = light;
        quad.pose = match turns {
            0 => l.pose,
            _ => l.pose.upright_about(l.up.tiles, x + 0.5, y + 0.5),
        };
        quads.push(quad);
    }
}

/// `mul` in the colour and opacity of `coat`.
fn coloured(mul: [u8; 4], coat: &TileCoat) -> [u8; 4] {
    let (r, g, b, a) = coat.color;
    let [r, g, b, _] = tinted(mul, [r, g, b]);
    [r, g, b, a]
}
