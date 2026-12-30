// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! CPU drawing of the GPU renderer's quads, for grids that are not drawn by
//! the CPU tile and sprite renderers: other grids, at any angle, and the
//! space background.
//!
//! Each quad is an image (or a solid colour) on a rectangle of its grid,
//! placed by the grid's [`Pose`] and the camera.
//! - An unturned quad snaps to whole pixels and picks texels with the same
//!   integer rule as [`crate::render::graphics::sprite_loader::draw_sprite_to_rect`],
//!   so it matches the CPU tile renderer exactly.
//! - A turned quad is filled by inverse mapping: for each pixel centre in
//!   its screen bounding box, the matching texel is found by stepping
//!   16.16 fixed-point texel coordinates along the row (no per-pixel
//!   division), and taken nearest.

use crate::game::world::Heading;
use crate::render::graphics::camera::Camera;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics::framebuffer::FrameBuffer;
use crate::render::graphics::gpu::batch::{ImageKey, Pose, Quad, Space};
use crate::render::graphics::sprite_loader::Sprite;
use crate::render::graphics::tilemap_renderer::TileVisual;
use crate::render::snapshot::Cell;

/// The sprite behind an image key, if loaded. Solid quads and glyphs have
/// none, and nor do glow masks: the CPU draws no glow.
pub fn image_sprite(assets: &RenderAssets, key: ImageKey) -> Option<&Sprite> {
    match key {
        ImageKey::Tile(i, heading) => TileVisual::ALL
            .get(i as usize)
            .and_then(|v| assets.tilemap.tile_image(*v, heading)),
        ImageKey::TileCut(i, heading) => TileVisual::ALL
            .get(i as usize)
            .and_then(|v| assets.tilemap.cut_images(*v))
            .and_then(|images| images.image(heading)),
        ImageKey::Joined(i, mask) => TileVisual::ALL
            .get(i as usize)
            .and_then(|v| assets.tilemap.joined_images(*v).get(mask)),
        ImageKey::Laid(kind, mask) => crate::game::world::SubfloorKind::ALL
            .get(usize::from(kind))
            .and_then(|&k| assets.tilemap.laid_sprite(k, mask)),
        ImageKey::Ledge(mask) => assets.tilemap.ledge_sprite(mask),
        ImageKey::Cell(cell) => image_sprite(assets, ImageKey::Entity(cell.sprite, Heading::S)),
        ImageKey::Entity(id, heading) => assets
            .sprites
            .images(id)
            .and_then(|(images, _)| images.image(heading)),
        ImageKey::SiteOverlay => assets.site_overlay.as_ref(),
        ImageKey::White
        | ImageKey::Shape
        | ImageKey::Glow
        | ImageKey::Glyph(_)
        | ImageKey::TileGlow(..)
        | ImageKey::JoinedGlow(..)
        | ImageKey::EntityGlow(..) => None,
    }
}

/// Draw `quads` in order. Glyph quads are skipped (text is drawn by the
/// font renderer), and so are quads whose image is not loaded.
pub fn draw_quads(assets: &RenderAssets, quads: &[Quad], camera: &Camera, fb: &mut FrameBuffer) {
    for quad in quads {
        let sprite = match quad.image {
            ImageKey::White | ImageKey::Glow => None,
            ImageKey::Glyph(_) => continue,
            key => match image_sprite(assets, key) {
                Some(s) => Some(s),
                None => continue,
            },
        };
        let image = match quad.image {
            ImageKey::Cell(cell) => sprite.map(|s| Image::cell(s, cell)),
            _ => sprite.map(Image::whole),
        };
        draw_quad(quad, image, camera, fb);
    }
}

/// The texels a quad shows: a sprite's, or those of one cell of it.
#[derive(Clone, Copy)]
struct Image<'a> {
    sprite: &'a Sprite,
    at: (u32, u32),
    size: (u32, u32),
}

impl<'a> Image<'a> {
    fn whole(sprite: &'a Sprite) -> Self {
        Image {
            sprite,
            at: (0, 0),
            size: (sprite.width(), sprite.height()),
        }
    }

    fn cell(sprite: &'a Sprite, cell: Cell) -> Self {
        let w = sprite.width() / u32::from(cell.of.0.max(1));
        let h = sprite.height() / u32::from(cell.of.1.max(1));
        Image {
            sprite,
            at: (w * u32::from(cell.at.0), h * u32::from(cell.at.1)),
            size: (w, h),
        }
    }
}

/// Where a quad's grid point lands on screen.
fn to_screen(quad: &Quad, camera: &Camera, x: f32, y: f32) -> (f32, f32) {
    match quad.space {
        Space::Screen => (x, y),
        Space::World => {
            let (x, y) = quad.pose.apply(x, y);
            camera.world_to_screen(x, y)
        }
    }
}

/// Shade one texel by the quad's multiplier and tint; returns RGBA.
fn shade(quad: &Quad, texel: [u8; 4]) -> [u8; 4] {
    let mut out = [0u8; 4];
    for c in 0..3 {
        // Multiply, truncating, as `darken` does.
        let lit = texel[c] as u32 * quad.mul[c] as u32 / 255;
        let t = quad.tint[3] as u32;
        out[c] = ((lit * (255 - t) + quad.tint[c] as u32 * t + 127) / 255) as u8;
    }
    out[3] = (texel[3] as u32 * quad.mul[3] as u32 / 255) as u8;
    out
}

/// Blend `src` over the pixel at byte offset `base` of `row`.
fn blend(row: &mut [u8], base: usize, src: [u8; 4]) {
    let a = src[3] as u32;
    if a == 0 {
        return;
    }
    if a == 255 {
        row[base..base + 3].copy_from_slice(&src[..3]);
        return;
    }
    let inv = 255 - a;
    for c in 0..3 {
        row[base + c] = ((row[base + c] as u32 * inv + src[c] as u32 * a + 127) / 255) as u8;
    }
}

/// The texel at `(col, row)` of `image`, or white for a solid quad.
fn texel(image: Option<Image>, col: u32, row: u32) -> [u8; 4] {
    match image {
        None => [255; 4],
        Some(Image { sprite, at, .. }) => {
            let i = (((row + at.1) * sprite.width() + col + at.0) * 4) as usize;
            let b = sprite.as_bytes();
            [b[i], b[i + 1], b[i + 2], b[i + 3]]
        }
    }
}

fn draw_quad(quad: &Quad, image: Option<Image>, camera: &Camera, fb: &mut FrameBuffer) {
    let [l, t, r, b] = quad.rect;
    if r <= l || b <= t {
        return;
    }
    let unturned = quad.space == Space::Screen || unturned_on_screen(&quad.pose, camera);
    if unturned {
        draw_unturned(quad, image, camera, fb);
    } else {
        draw_turned(quad, image, camera, fb);
    }
}

/// An axis-aligned quad: whole-pixel edges, integer texel picking.
fn draw_unturned(quad: &Quad, image: Option<Image>, camera: &Camera, fb: &mut FrameBuffer) {
    let [l, t, r, b] = quad.rect;
    let (sl, st) = to_screen(quad, camera, l, t);
    let (sr, sb) = to_screen(quad, camera, r, b);
    let (x, y) = (sl.round() as i32, st.round() as i32);
    let (w, h) = (sr.round() as i32 - x, sb.round() as i32 - y);
    if w <= 0 || h <= 0 {
        return;
    }
    let (fw, fh) = (fb.width() as i32, fb.height() as i32);
    let (x0, y0) = (x.max(0), y.max(0));
    let (x1, y1) = ((x + w).min(fw), (y + h).min(fh));
    let (iw, ih) = image.map_or((1, 1), |i| i.size);
    for py in y0..y1 {
        let row_t = (py - y) as u32 * ih / h as u32;
        let row = fb.row_bytes_mut(py as u32);
        for px in x0..x1 {
            let mut col = (px - x) as u32 * iw / w as u32;
            if quad.flip_x {
                col = iw - 1 - col;
            }
            blend(row, px as usize * 4, shade(quad, texel(image, col, row_t)));
        }
    }
}

/// A turned quad: inverse mapping with 16.16 fixed-point texel steps.
fn draw_turned(quad: &Quad, image: Option<Image>, camera: &Camera, fb: &mut FrameBuffer) {
    let [l, t, r, b] = quad.rect;
    let corners = [(l, t), (r, t), (l, b), (r, b)].map(|(x, y)| to_screen(quad, camera, x, y));
    let min_x = corners.iter().map(|c| c.0).fold(f32::MAX, f32::min);
    let max_x = corners.iter().map(|c| c.0).fold(f32::MIN, f32::max);
    let min_y = corners.iter().map(|c| c.1).fold(f32::MAX, f32::min);
    let max_y = corners.iter().map(|c| c.1).fold(f32::MIN, f32::max);
    let x0 = (min_x.floor() as i32).max(0);
    let y0 = (min_y.floor() as i32).max(0);
    let x1 = (max_x.ceil() as i32).min(fb.width() as i32);
    let y1 = (max_y.ceil() as i32).min(fb.height() as i32);
    if x0 >= x1 || y0 >= y1 {
        return;
    }

    // Screen -> texel is affine. Texel space: the image scaled over the
    // quad's rectangle, (0, 0) at its top-left corner.
    let (iw, ih) = image.map_or((1, 1), |i| i.size);
    let (sx, sy) = (iw as f32 / (r - l), ih as f32 / (b - t));
    let texel_at = |px: f32, py: f32| -> (f32, f32) {
        let (wx, wy) = camera.screen_to_world(px, py);
        let (gx, gy) = quad.pose.unapply(wx, wy);
        ((gx - l) * sx, (gy - t) * sy)
    };
    let origin = texel_at(0.5, 0.5);
    let along_x = texel_at(1.5, 0.5);
    let along_y = texel_at(0.5, 1.5);
    let fix = |v: f32| (v * 65536.0).round() as i64;
    let (du_dx, dv_dx) = (fix(along_x.0 - origin.0), fix(along_x.1 - origin.1));
    let (du_dy, dv_dy) = (fix(along_y.0 - origin.0), fix(along_y.1 - origin.1));
    let (u_org, v_org) = (fix(origin.0), fix(origin.1));
    let (u_max, v_max) = ((iw as i64) << 16, (ih as i64) << 16);

    for py in y0..y1 {
        let row = fb.row_bytes_mut(py as u32);
        let mut u = u_org + du_dx * x0 as i64 + du_dy * py as i64;
        let mut v = v_org + dv_dx * x0 as i64 + dv_dy * py as i64;
        for px in x0..x1 {
            if (0..u_max).contains(&u) && (0..v_max).contains(&v) {
                let mut col = (u >> 16) as u32;
                if quad.flip_x {
                    col = iw - 1 - col;
                }
                blend(
                    row,
                    px as usize * 4,
                    shade(quad, texel(image, col, (v >> 16) as u32)),
                );
            }
            u += du_dx;
            v += dv_dx;
        }
    }
}

/// Whether a world quad at `pose` lands unturned on screen: the camera's
/// turn and the pose's undo each other (exactly, as quarter turns do), or
/// neither turns. Such quads take the whole-pixel path, as the GPU snaps
/// them.
pub fn unturned_on_screen(pose: &Pose, camera: &Camera) -> bool {
    let (c, s) = camera.turn();
    let cos = c * pose.cos - s * pose.sin;
    let sin = s * pose.cos + c * pose.sin;
    sin.abs() < 1e-6 && (cos - 1.0).abs() < 1e-6
}

/// Whether `pose` turns its grid (anything but a whole-pixel move needs
/// the inverse-mapped path).
pub fn is_turned(pose: &Pose) -> bool {
    !(pose.sin == 0.0 && pose.cos == 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::graphics::framebuffer::Color;

    fn camera() -> Camera {
        let mut camera = Camera::new(64, 64);
        camera.set_zoom(16.0);
        camera.set_position(2.0, 2.0);
        camera
    }

    fn red_quad(pose: Pose) -> Quad {
        let mut q = Quad::solid(
            Space::World,
            [1.0, 1.0, 2.0, 2.0],
            Color {
                r: 255,
                g: 0,
                b: 0,
                a: 255,
            },
        );
        q.pose = pose;
        q
    }

    fn red_pixels(fb: &FrameBuffer) -> usize {
        fb.as_bytes()
            .chunks(4)
            .filter(|p| p[0] == 255 && p[1] == 0)
            .count()
    }

    #[test]
    fn unturned_quad_fills_its_tile_exactly() {
        let mut fb = FrameBuffer::new(64, 64).unwrap();
        draw_quad(&red_quad(Pose::IDENTITY), None, &camera(), &mut fb);
        // Tile (1, 1) at zoom 16 centred on (2, 2): pixels 16..32.
        assert_eq!(red_pixels(&fb), 16 * 16);
        assert_eq!(fb.pixel(16, 16).unwrap().r, 255);
        assert_eq!(fb.pixel(32, 32).unwrap().r, 0);
    }

    #[test]
    fn turned_quad_keeps_its_area_and_turns_round_the_pose() {
        // An eighth of a turn about the origin of the grid.
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let pose = Pose {
            cos: s,
            sin: s,
            dx: 2.0,
            dy: 0.0,
        };
        let mut fb = FrameBuffer::new(64, 64).unwrap();
        draw_quad(&red_quad(pose), None, &camera(), &mut fb);
        let n = red_pixels(&fb) as i32;
        assert!((n - 256).abs() < 24, "about one tile of pixels, got {n}");
        // The tile's centre (1.5, 1.5) maps to (2, 1.5 * sqrt 2) in the
        // frame, which is pixel (32, 32 + 16 * (2.12 - 2)).
        let (cx, cy) = pose.apply(1.5, 1.5);
        let (px, py) = camera().world_to_screen(cx, cy);
        assert_eq!(fb.pixel(px as u32, py as u32).unwrap().r, 255);
    }

    #[test]
    fn neighbouring_turned_tiles_leave_no_gaps() {
        let pose = Pose {
            cos: 0.94,
            sin: 0.342,
            dx: 1.0,
            dy: -0.5,
        };
        let mut fb = FrameBuffer::new(64, 64).unwrap();
        for (x, y) in [(1.0, 1.0), (2.0, 1.0), (1.0, 2.0), (2.0, 2.0)] {
            let mut q = red_quad(pose);
            q.rect = [x, y, x + 1.0, y + 1.0];
            draw_quad(&q, None, &camera(), &mut fb);
        }
        // The 2x2 block's centre and the points between its tiles are red.
        for (gx, gy) in [(2.0, 2.0), (2.0, 1.5), (1.5, 2.0), (2.5, 2.0)] {
            let (wx, wy) = pose.apply(gx, gy);
            let (px, py) = camera().world_to_screen(wx, wy);
            assert_eq!(fb.pixel(px as u32, py as u32).unwrap().r, 255);
        }
    }
}
