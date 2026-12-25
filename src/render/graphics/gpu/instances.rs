// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Quads as `quad.wgsl` reads them: one instance of little-endian words
//! each.

use super::atlas::AtlasLayout;
use super::batch::{ImageKey, Quad, Space};

/// Words per quad instance: rect 4, uv 4, mul 1, tint 1, flags 1, pose 4,
/// light 1. Attributes are packed tightly, in this order (see
/// `quad.wgsl`). The flags word holds the space in bit 0, [`LIT_FLAG`] and
/// the light's quarter turns from bit [`TURNS_SHIFT`], [`GLOW_FLAG`],
/// [`SCREEN_FLAG`], [`STARS_FLAG`], [`SHAPE_FLAG`], and
/// the atlas page from bit [`PAGE_SHIFT`]. The light word is the light region's texel
/// column in its low half and row in its high half.
pub(super) const INSTANCE_WORDS: usize = 16;
/// Bytes per quad instance.
pub(super) const INSTANCE_BYTES: usize = INSTANCE_WORDS * 4;

/// Flags bit: the quad is lit per pixel from the light texture.
const LIT_FLAG: u32 = 1 << 1;
/// Where the light's quarter turns (two bits) start in the flags word.
const TURNS_SHIFT: u32 = 2;
/// Flags bit: the quad is a glow mask (drawn unlit, and bloomed).
const GLOW_FLAG: u32 = 1 << 4;
/// Flags bit: the quad is a working screen's glow, which comes to life
/// ([`ImageKey::is_screen`]).
const SCREEN_FLAG: u32 = 1 << 5;
/// Flags bit: the quad is open space, with far stars drawn over it
/// ([`ImageKey::is_space`]).
const STARS_FLAG: u32 = 1 << 6;
/// Flags bit: the quad is one of the UI's shapes ([`Quad::shape`]): its uv
/// words are its box's pixels, and its pose and light words its numbers.
const SHAPE_FLAG: u32 = 1 << 7;
/// Where the atlas page starts in an instance's flags word.
const PAGE_SHIFT: u32 = 8;

/// Pack quads into `out` as instance bytes (little-endian words, see
/// `quad.wgsl`), replacing what it held and keeping its allocation. The
/// first `same` quads are there already, one instance each, and stay.
/// Quads whose image is missing from the atlas are skipped. Returns how
/// many instances the first `split` quads became (the world's, drawn before
/// the post pass).
pub(super) fn pack_instances(
    quads: &[Quad],
    same: usize,
    split: usize,
    layout: &AtlasLayout,
    out: &mut Vec<u8>,
) -> usize {
    out.truncate(same * INSTANCE_BYTES);
    out.reserve((quads.len() - same) * INSTANCE_BYTES);
    let mut split_at = None;
    let mut last = None;
    for (i, q) in quads.iter().enumerate().skip(same) {
        if i == split {
            split_at = Some(out.len() / INSTANCE_BYTES);
        }
        // Neighbouring tiles are mostly of one kind.
        if last.is_none_or(|(image, _)| image != q.image) {
            // A shape is on no page: any will do.
            let on = match q.image {
                ImageKey::Shape => ImageKey::White,
                image => image,
            };
            last = Some((q.image, layout.spot(on)));
        }
        let Some((_, Some(spot))) = last else {
            continue;
        };
        let mut words = [0u32; INSTANCE_WORDS];
        let mut at = 0;
        let mut word = |w: u32| {
            words[at] = w;
            at += 1;
        };
        let mut uv = spot.uv;
        if matches!(q.image, ImageKey::White | ImageKey::Glow) {
            // Sample the middle of the white block only.
            let (u, v) = ((uv[0] + uv[2]) / 2.0, (uv[1] + uv[3]) / 2.0);
            uv = [u, v, u, v];
        }
        if q.image == ImageKey::Shape {
            uv = q.shape_corners();
        }
        if q.flip_x {
            uv.swap(0, 2);
        }
        for v in q.rect.iter().chain(uv.iter()) {
            word(v.to_bits());
        }
        word(u32::from_le_bytes(q.mul));
        word(u32::from_le_bytes(q.tint));
        let space = match q.space {
            Space::World => 1,
            Space::Screen => 0,
        };
        let lit = q
            .light
            .filter(|_| q.image != ImageKey::Shape)
            .map_or(0, |l| LIT_FLAG | u32::from(l.turns & 3) << TURNS_SHIFT);
        let glow = if q.image.is_screen() {
            GLOW_FLAG | SCREEN_FLAG
        } else if q.image.is_glow() {
            GLOW_FLAG
        } else if q.image.is_space() {
            STARS_FLAG
        } else if q.image == ImageKey::Shape {
            SHAPE_FLAG
        } else {
            0
        };
        word(space | lit | glow | spot.page << PAGE_SHIFT);
        for v in [q.pose.cos, q.pose.sin, q.pose.dx, q.pose.dy] {
            word(v.to_bits());
        }
        word(q.light.map_or(0, |l| u32::from(l.x) | u32::from(l.y) << 16));
        out.extend_from_slice(words.map(u32::to_le_bytes).as_flattened());
    }
    split_at.unwrap_or(out.len() / INSTANCE_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instances_pack_into_one_reused_buffer() {
        let mut layout = AtlasLayout::new();
        let _ = layout.add_rgba(ImageKey::SiteOverlay, 1, 1, &[255; 4]);
        let mut quad = Quad::image(Space::World, [1.0, 2.0, 3.0, 4.0], ImageKey::SiteOverlay);
        quad.mul = [1, 2, 3, 4];
        let missing = Quad::image(Space::World, [0.0; 4], ImageKey::Glyph(7));
        let mut out = Vec::new();
        pack_instances(&[quad, missing, quad], 0, usize::MAX, &layout, &mut out);
        assert_eq!(
            out.len(),
            2 * INSTANCE_BYTES,
            "the missing image is skipped"
        );
        let word = |i: usize| u32::from_le_bytes(out[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!(f32::from_bits(word(0)), 1.0);
        assert_eq!(f32::from_bits(word(3)), 4.0);
        assert_eq!(word(8), u32::from_le_bytes([1, 2, 3, 4]), "mul");
        assert_eq!(word(10), 1, "world space");
        assert_eq!(f32::from_bits(word(11)), 1.0, "unturned pose");
        // Packing again reuses the allocation.
        let at = out.as_ptr();
        pack_instances(&[quad], 0, usize::MAX, &layout, &mut out);
        assert_eq!((out.len(), out.as_ptr()), (INSTANCE_BYTES, at));
    }

    #[test]
    fn quads_that_stay_are_not_packed_again() {
        let mut layout = AtlasLayout::new();
        let _ = layout.add_rgba(ImageKey::SiteOverlay, 1, 1, &[255; 4]);
        let quad = |x: f32| Quad::image(Space::World, [x; 4], ImageKey::SiteOverlay);
        let (mut out, mut fresh) = (Vec::new(), Vec::new());
        pack_instances(&[1.0, 2.0, 3.0, 4.0].map(quad), 0, 4, &layout, &mut out);
        let next = [1.0, 2.0, 7.0].map(quad);
        assert_eq!(pack_instances(&next, 2, 2, &layout, &mut out), 2);
        assert_eq!(pack_instances(&next, 0, 2, &layout, &mut fresh), 2);
        assert_eq!(out, fresh);
        assert_eq!(
            pack_instances(&next, 3, 3, &layout, &mut out),
            3,
            "all stay"
        );
        assert_eq!(out, fresh);
    }

    #[test]
    fn a_glow_mask_is_flagged() {
        let key = ImageKey::TileGlow(3, crate::game::heading::Heading::S);
        let mut layout = AtlasLayout::new();
        let _ = layout.add_rgba(key, 1, 1, &[255; 4]);
        let mut out = Vec::new();
        pack_instances(
            &[Quad::image(Space::World, [0.0; 4], key)],
            0,
            usize::MAX,
            &layout,
            &mut out,
        );
        let flags = u32::from_le_bytes(out[40..44].try_into().unwrap());
        assert_eq!(flags & (GLOW_FLAG | SCREEN_FLAG), GLOW_FLAG);
    }

    #[test]
    fn open_space_is_flagged_for_stars() {
        use crate::render::graphics::tilemap_renderer::TileVisual;
        let space = ImageKey::Tile(
            TileVisual::Space.index() as u8,
            crate::game::heading::Heading::S,
        );
        let floor = ImageKey::Tile(
            TileVisual::Floor.index() as u8,
            crate::game::heading::Heading::S,
        );
        assert!(space.is_space() && !floor.is_space());
        let mut layout = AtlasLayout::new();
        let _ = layout.add_rgba(space, 1, 1, &[255; 4]);
        let mut out = Vec::new();
        pack_instances(
            &[Quad::image(Space::World, [0.0; 4], space)],
            0,
            usize::MAX,
            &layout,
            &mut out,
        );
        let flags = u32::from_le_bytes(out[40..44].try_into().unwrap());
        assert_eq!(flags & STARS_FLAG, STARS_FLAG);
    }

    #[test]
    fn a_working_screen_glow_is_flagged_alive() {
        use crate::render::graphics::tilemap_renderer::TileVisual;
        let screen = ImageKey::TileGlow(
            TileVisual::Machine.index() as u8,
            crate::game::heading::Heading::S,
        );
        let lamp = ImageKey::TileGlow(
            TileVisual::Lamp.index() as u8,
            crate::game::heading::Heading::S,
        );
        assert!(screen.is_screen() && !lamp.is_screen());
        let mut layout = AtlasLayout::new();
        let _ = layout.add_rgba(screen, 1, 1, &[255; 4]);
        let mut out = Vec::new();
        pack_instances(
            &[Quad::image(Space::World, [0.0; 4], screen)],
            0,
            usize::MAX,
            &layout,
            &mut out,
        );
        let flags = u32::from_le_bytes(out[40..44].try_into().unwrap());
        assert_eq!(flags & (GLOW_FLAG | SCREEN_FLAG), GLOW_FLAG | SCREEN_FLAG);
    }

    #[test]
    fn the_page_rides_in_the_flags_word() {
        use super::super::atlas::ATLAS_SIZE;
        let mut layout = AtlasLayout::new();
        // Fill page 0, so the overlay lands on page 1.
        let side = ATLAS_SIZE - 8;
        let cov = vec![0u8; (side * side) as usize];
        let _ = layout.add_coverage(ImageKey::Glyph(1), side, side, &cov);
        let up = layout
            .add_rgba(ImageKey::SiteOverlay, 1, 1, &[255; 4])
            .unwrap();
        assert_eq!(up.page, 1);
        let quad = Quad::image(Space::World, [0.0; 4], ImageKey::SiteOverlay);
        let mut out = Vec::new();
        pack_instances(&[quad], 0, usize::MAX, &layout, &mut out);
        let flags = u32::from_le_bytes(out[40..44].try_into().unwrap());
        assert_eq!(flags, 1 | 1 << PAGE_SHIFT, "world space on page 1");
    }

    #[test]
    fn the_split_counts_the_world_instances_packed() {
        let mut layout = AtlasLayout::new();
        let _ = layout.add_rgba(ImageKey::SiteOverlay, 1, 1, &[255; 4]);
        let quad = Quad::image(Space::World, [0.0; 4], ImageKey::SiteOverlay);
        let missing = Quad::image(Space::World, [0.0; 4], ImageKey::Glyph(7));
        let mut out = Vec::new();
        let quads = [quad, missing, quad, quad];
        assert_eq!(
            pack_instances(&quads, 0, 3, &layout, &mut out),
            2,
            "missing skipped"
        );
        assert_eq!(out.len(), 3 * INSTANCE_BYTES);
        assert_eq!(
            pack_instances(&quads, 0, 9, &layout, &mut out),
            3,
            "all world"
        );
        assert_eq!(pack_instances(&quads, 0, 0, &layout, &mut out), 0);
    }

    #[test]
    fn a_quad_lit_per_pixel_carries_its_region_and_turns() {
        use super::super::batch::QuadLight;
        let mut layout = AtlasLayout::new();
        let _ = layout.add_rgba(ImageKey::SiteOverlay, 1, 1, &[255; 4]);
        let mut quad = Quad::image(Space::World, [0.0; 4], ImageKey::SiteOverlay);
        quad.light = Some(QuadLight {
            x: 7,
            y: 300,
            turns: 3,
        });
        let mut out = Vec::new();
        pack_instances(&[quad], 0, usize::MAX, &layout, &mut out);
        let word = |i: usize| u32::from_le_bytes(out[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!(
            word(10),
            1 | LIT_FLAG | 3 << TURNS_SHIFT,
            "world, lit, 3 turns"
        );
        assert_eq!(word(15), 7 | 300 << 16, "region column and row");
    }
}
