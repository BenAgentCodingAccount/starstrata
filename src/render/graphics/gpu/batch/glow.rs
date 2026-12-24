// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Glow: the parts of a sprite that give off light (its glow mask, see
//! [`crate::render::graphics::heading_images`]) drawn again over it,
//! unlit, so a screen or a lamp stays bright in the dark. The post pass
//! blooms them (`gpu/post`).
//!
//! Only the viewer's own level glows, and windows in the roofs seen from
//! above; and only what is on: a machine
//! switched off or unpowered, a dark lamp ([`crate::render::snapshot::PowerView::dark_lights`])
//! and a wall light switched off (its off sprite has no mask) do not.

use super::{ImageKey, Quad};
use crate::game::heading::Heading;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics::tilemap_renderer::SpriteSlot;
use crate::render::snapshot::SpriteId;

/// The glow mask of tile image `slot`, when it has one.
pub fn tile_glow(assets: &RenderAssets, slot: SpriteSlot) -> Option<ImageKey> {
    let tilemap = &assets.tilemap;
    match slot {
        SpriteSlot::Tile(visual, heading) => {
            tilemap.tile_images(visual)?.glow(heading)?;
            Some(ImageKey::TileGlow(visual.index() as u8, heading))
        }
        SpriteSlot::Joined(visual, mask) => {
            tilemap.joined_images(visual).glow(mask)?;
            Some(ImageKey::JoinedGlow(visual.index() as u8, mask))
        }
        SpriteSlot::Laid(..) | SpriteSlot::Ledge(_) => None,
    }
}

/// The glow mask of sprite `id`'s image for `heading`, when it has one.
pub fn entity_glow(assets: &RenderAssets, id: SpriteId, heading: Heading) -> Option<ImageKey> {
    assets.sprites.images(id)?.0.glow(heading)?;
    Some(ImageKey::EntityGlow(id, heading))
}

/// The glow of `quad` (drawn as it is: same place, turn and mirroring,
/// and its fade), image `glow`, untinted. It keeps the quad's light, which
/// `quad.wgsl` does not light a glow with but reads to make it falter while
/// that light flickers.
pub fn glow_quad(quad: &Quad, glow: ImageKey) -> Quad {
    Quad {
        image: glow,
        mul: [255, 255, 255, quad.mul[3]],
        tint: [0; 4],
        ..*quad
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Defs;
    use crate::render::graphics::gpu::batch::Space;
    use crate::render::graphics::tilemap_renderer::TileVisual;

    fn assets() -> RenderAssets {
        let mut assets = RenderAssets::new();
        assets.load_from(std::path::Path::new("assets"), Defs::builtin());
        assets
    }

    #[test]
    fn a_lamp_glows_and_a_floor_does_not() {
        let assets = assets();
        assert_eq!(
            tile_glow(&assets, SpriteSlot::Tile(TileVisual::Lamp, Heading::S)),
            Some(ImageKey::TileGlow(
                TileVisual::Lamp.index() as u8,
                Heading::S
            ))
        );
        let floor = SpriteSlot::Tile(TileVisual::Floor, Heading::S);
        assert_eq!(tile_glow(&assets, floor), None);
    }

    /// The demo's frame round its reactor, and the snapshot it is of.
    fn reactor_frame(
        assets: &mut RenderAssets,
        edit: impl FnOnce(&mut crate::render::snapshot::RenderSnapshot),
    ) -> super::super::FrameBatch {
        let mut engine = crate::game::GameEngine::new_demo_scene();
        // Their tints are not what is looked at here.
        crate::game::test_support::clear_stockpiles(&mut engine);
        engine.tick();
        let r = engine.generators(crate::game::GridId::PRIMARY, 0)[0];
        let mut snapshot = crate::render::snapshot::build_snapshot(&engine);
        edit(&mut snapshot);
        let mut camera = crate::render::graphics::camera::Camera::new(1280, 960);
        camera.set_zoom(16.0);
        camera.set_position(f32::from(r.x), f32::from(r.y));
        super::super::build_frame(assets, &snapshot, &camera, &|_| false).unwrap()
    }

    fn glows(batch: &super::super::FrameBatch) -> Vec<ImageKey> {
        batch
            .quads
            .iter()
            .map(|q| q.image)
            .filter(|k| k.is_glow())
            .collect()
    }

    #[test]
    fn what_is_on_glows_and_the_frame_blooms() {
        let mut assets = assets();
        let batch = reactor_frame(&mut assets, |_| {});
        let glows = glows(&batch);
        assert!(
            glows.iter().any(|k| matches!(k, ImageKey::EntityGlow(..))),
            "the reactor"
        );
        assert!(
            glows.iter().any(|k| matches!(k, ImageKey::TileGlow(..))),
            "lit tiles"
        );
        assert!(batch.effects.glow);
        // Each glow comes straight after the sprite it lights.
        for (i, q) in batch
            .quads
            .iter()
            .enumerate()
            .filter(|(_, q)| q.image.is_glow())
        {
            assert_eq!(batch.quads[i - 1].rect, q.rect);
        }
    }

    #[test]
    fn nothing_glows_with_effects_off_or_its_light_dark() {
        let mut assets = assets();
        assets.no_effects = true;
        let batch = reactor_frame(&mut assets, |_| {});
        assert!(glows(&batch).is_empty() && !batch.effects.glow);
        // Every tile light on the station dark: none of its tiles glows
        // (the reactor still does; the docked shuttle is another grid).
        assets.no_effects = false;
        let batch = reactor_frame(&mut assets, |s| {
            let h = s.height as u16;
            s.power.dark_lights = (0..s.width as u16)
                .flat_map(|x| (0..h).map(move |y| (x, y)))
                .collect();
        });
        let station_tile_glow = batch.quads.iter().any(|q| {
            matches!(q.image, ImageKey::TileGlow(..)) && q.pose == super::super::Pose::IDENTITY
        });
        assert!(!station_tile_glow);
        assert!(glows(&batch)
            .iter()
            .any(|k| matches!(k, ImageKey::EntityGlow(..))));
    }

    #[test]
    fn a_glow_sits_on_its_sprite_untinted_and_keeps_its_fade_and_light() {
        let mut quad = Quad::image(Space::World, [1.0, 2.0, 3.0, 4.0], ImageKey::White);
        quad.mul = [40, 50, 60, 128];
        quad.tint = [1, 2, 3, 4];
        quad.flip_x = true;
        let g = glow_quad(&quad, ImageKey::TileGlow(1, Heading::S));
        assert_eq!(g.rect, quad.rect);
        assert!(g.flip_x);
        assert_eq!(g.mul, [255, 255, 255, 128]);
        assert_eq!(g.tint, [0; 4]);
        assert_eq!(g.light, quad.light);
    }
}
