// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! A layer's tile quads: tiles, the subfloor that shows, ledges, and the
//! overlay on unpowered machines without art.

use super::glow::{glow_quad, tile_glow};
use super::{light_mul, visible_tiles, ImageKey, Pose, Quad, QuadLight, Space};
use crate::render::atmos_colors::{band_color, OVERLAY_ALPHA};
use crate::render::graphics::camera::Camera;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics::gpu::light_field::LightRegion;
use crate::render::graphics::tilemap_renderer::{
    is_drawn, unpowered_machines, SpriteSlot, TileLook, TileSource, TileStyle, MACHINE_OFF_DIM,
};
use crate::render::lighting::MAX_LEVEL;
use crate::render::snapshot::RenderSnapshot;

/// Where a layer's tiles go and how they are lit.
#[derive(Debug, Clone, Copy)]
pub struct TilesAt {
    /// Where the layer's grid sits in the frame.
    pub pose: Pose,
    /// Which way its tiles stand up in the frame.
    pub up: Pose,
    /// Its light in the frame's light atlas, to light each pixel
    /// ([`QuadLight`]); `None` lights each tile by its level.
    pub light: Option<LightRegion>,
    /// Draw glow masks over the tiles that are on ([`super::glow`]).
    pub glow: bool,
}

/// Tiles in view (never Space: [`is_drawn`]), plus the overlay on unpowered machines
/// without art.
///
/// Each tile's image stands up along `up`, its dock tree's up (see
/// [`GridLayer::sprite_up`]). On a grid docked a quarter turn round, a tile
/// is drawn turned about its centre to `up`, with the image for its heading
/// (and cable or ledge connections) turned the same quarter turns: a helm
/// facing the ship's nose, on a ship docked upside down, shows its
/// facing-down image the right way up. Tiles stay squares in place, so the
/// grid still lines up. On a root grid, or a free-flying one, `up` is the
/// grid's own turn and tiles turn with it.
///
/// With `at.light`, tiles are drawn at full light and each pixel is lit
/// by the smooth light under it, in the shader; tinted by an overlay they
/// are not lit at all, as without.
pub fn push_tiles(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    at: TilesAt,
    quads: &mut Vec<Quad>,
) {
    let TilesAt {
        pose,
        up,
        light,
        glow,
    } = at;
    let roof_glow = !assets.no_effects;
    if snapshot.width == 0 || snapshot.height == 0 {
        return;
    }
    let (x0, y0, x1, y1) = visible_tiles(camera, pose);
    let start_tx = x0.max(0) as u32;
    let end_tx = (x1.max(0) as u32).min(snapshot.width);
    let start_ty = y0.max(0) as u32;
    let end_ty = (y1.max(0) as u32).min(snapshot.height);

    let unpowered = unpowered_machines(snapshot);
    let mode = snapshot.atmos_overlay;
    let px = 1.0 / camera.zoom();
    // Plating lines need a tile at least 6 px across.
    let plating_lines = camera.zoom().round() >= 6.0;
    let turns = pose.turns_to(up);
    // Where one tile's quads go: turned to `up` about its centre.
    let tile_pose = |x: f32, y: f32| match turns {
        0 => pose,
        _ => pose.upright_about(up, x + 0.5, y + 0.5),
    };

    for ty in start_ty..end_ty {
        for tx in start_tx..end_tx {
            let mut look = assets
                .tilemap
                .tile_look_turned(snapshot, tx, ty, &unpowered, turns);
            if !is_drawn(snapshot, tx, ty, &look) {
                continue;
            }
            let per_pixel = tile_light(light, &mut look, turns);
            let (x, y) = (tx as f32, ty as f32);
            let rect = [x, y, x + 1.0, y + 1.0];
            let first = quads.len();
            match look.source {
                TileSource::Sprite(slot) => {
                    quads.push(slot_quad(slot, &look, mode, rect, look.flip_x));
                }
                TileSource::Nothing => {}
                TileSource::Style(style) => {
                    quads.push(Quad::solid(
                        Space::World,
                        rect,
                        look.shade(style.base(), mode),
                    ));
                    if let TileStyle::Plating { line, every, .. } = style {
                        if plating_lines {
                            let line = look.shade(line, mode);
                            if ty.is_multiple_of(every) {
                                quads.push(Quad::solid(
                                    Space::World,
                                    [x, y, x + 1.0, y + px],
                                    line,
                                ));
                            }
                            if tx.is_multiple_of(every) {
                                quads.push(Quad::solid(
                                    Space::World,
                                    [x, y, x + px, y + 1.0],
                                    line,
                                ));
                            }
                        }
                    }
                }
            }
            if look.dim {
                quads.push(Quad::solid(Space::World, rect, MACHINE_OFF_DIM));
            }
            // What shows of the subfloor, over the tile.
            for slot in assets.tilemap.laid_slots(snapshot, tx, ty, &look, turns) {
                quads.push(slot_quad(slot, &look, mode, rect, false));
            }
            let tp = tile_pose(x, y);
            for quad in &mut quads[first..] {
                quad.pose = tp;
                quad.light = per_pixel;
            }
            let idx = ty as usize * snapshot.width as usize + tx as usize;
            let glows = glow || (roof_glow && snapshot.roof_at(idx));
            if glows && !look.dim && look.band.is_none() {
                if let TileSource::Sprite(slot) = look.source {
                    let shining = snapshot
                        .power
                        .dark_lights
                        .binary_search(&(tx as u16, ty as u16))
                        .is_err();
                    if let Some(key) = tile_glow(assets, slot).filter(|_| shining) {
                        quads.push(glow_quad(&quads[first], key));
                    }
                }
            }
        }
    }
}

/// How a tile that looks like `look` is lit: per pixel from `light` (and
/// then `look` is at full light, since the shader darkens it), or by its
/// level (`None`). A tile tinted by an overlay is never lit per pixel.
pub(super) fn tile_light(
    light: Option<LightRegion>,
    look: &mut TileLook,
    turns: u8,
) -> Option<QuadLight> {
    let region = light.filter(|_| look.band.is_none())?;
    look.level = MAX_LEVEL;
    Some(QuadLight {
        x: region.x,
        y: region.y,
        turns,
    })
}

/// The quad of one tile image, `slot`, lit or tinted like `look`.
pub(super) fn slot_quad(
    slot: SpriteSlot,
    look: &TileLook,
    mode: crate::render::atmos_colors::AtmosOverlayMode,
    rect: [f32; 4],
    flip_x: bool,
) -> Quad {
    let image = match slot {
        SpriteSlot::Tile(visual, heading) => ImageKey::Tile(visual.index() as u8, heading),
        SpriteSlot::Joined(visual, mask) => ImageKey::Joined(visual.index() as u8, mask),
        SpriteSlot::Laid(kind, mask) => ImageKey::Laid(kind as u8, mask),
        SpriteSlot::Ledge(mask) => ImageKey::Ledge(mask),
    };
    let mut quad = Quad::image(Space::World, rect, image);
    quad.flip_x = flip_x;
    match look.band {
        Some(band) => {
            let (r, g, b) = band_color(mode, band);
            quad.tint = [r, g, b, OVERLAY_ALPHA];
        }
        None => quad.mul = light_mul(look.level),
    }
    quad
}
