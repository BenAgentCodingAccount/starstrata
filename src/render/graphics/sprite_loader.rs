// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Sprite loading pipeline: PNG decoding into FrameBuffer-compatible RGBA8
//! textures and alpha-blended blitting.
//!
//! Gated behind `#[cfg(feature = "graphics")]` because it imports `image`
//! (via [`crate::render::graphics::asset_loader`]).

#![cfg(feature = "graphics")]

use std::path::Path;

use crate::render::graphics::asset_loader::load_png;
use crate::render::graphics::framebuffer::{Color, FrameBuffer};
use crate::render::graphics_errors::GraphicsError;

/// A decoded sprite: RGBA8 raw pixels, row-major, owned.
#[derive(Debug, Clone)]
pub struct Sprite {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Sprite {
    /// Returns the sprite width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the sprite height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Returns the raw RGBA8 pixel bytes, row-major.
    pub fn as_bytes(&self) -> &[u8] {
        &self.pixels
    }

    /// Returns a mutable reference to the raw RGBA8 pixel bytes, row-major.
    pub fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.pixels
    }

    #[cfg(test)]
    /// Create a test sprite with solid color.
    pub fn new_test(width: u32, height: u32, r: u8, g: u8, b: u8, a: u8) -> Self {
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..width * height {
            pixels.extend_from_slice(&[r, g, b, a]);
        }
        Sprite {
            width,
            height,
            pixels,
        }
    }

    #[cfg(test)]
    /// Create a test sprite whose pixel at `(col, row)` is `f(col, row)`.
    pub fn new_test_fn(width: u32, height: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Self {
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for row in 0..height {
            for col in 0..width {
                pixels.extend_from_slice(&f(col, row));
            }
        }
        Sprite {
            width,
            height,
            pixels,
        }
    }
}

/// Loads PNG assets into [`Sprite`] textures.
pub struct SpriteLoader;

impl SpriteLoader {
    /// Load a PNG from `path` into an RGBA8 [`Sprite`].
    ///
    /// Delegates decoding and limit enforcement to
    /// [`crate::render::graphics::asset_loader::load_png`], which handles
    /// `with_limits`, dimension checks, decoding, and post-decode byte
    /// validation.
    pub fn load_sprite(path: &Path) -> Result<Sprite, GraphicsError> {
        let bytes = load_png(path).map_err(|err| match err {
            crate::render::graphics::limits::AssetSizeError::ImageDimensionsExceeded { .. } => {
                GraphicsError::InvalidFormat {
                    format: "sprite dimensions exceed MAX_IMAGE_DIMENSION",
                }
            }
            crate::render::graphics::limits::AssetSizeError::ImageDecodedBytesExceeded {
                ..
            } => GraphicsError::InvalidFormat {
                format: "sprite decoded bytes exceed MAX_DECODED_BYTES",
            },
            _ => GraphicsError::InvalidFormat {
                format: "unknown asset loader failure",
            },
        })?;

        // load_png guarantees bytes.len() == width * height * 4 after decode,
        // but we re-derive dimensions from the decoded image via re-decode is
        // unnecessary: load_png returns only bytes. To recover width/height we
        // re-open and read the header once more, which is cheap and keeps
        // Sprite self-describing without changing load_png's signature.
        let (width, height) = {
            let mut reader =
                image::ImageReader::open(path).map_err(|_| GraphicsError::InvalidFormat {
                    format: "failed to re-open sprite for header read",
                })?;
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(crate::render::graphics::limits::MAX_IMAGE_DIMENSION);
            limits.max_image_height = Some(crate::render::graphics::limits::MAX_IMAGE_DIMENSION);
            reader.limits(limits);
            reader
                .into_dimensions()
                .map_err(|_| GraphicsError::InvalidFormat {
                    format: "failed to read sprite header dimensions",
                })?
        };

        let expected = (width as usize) * (height as usize) * 4;
        if bytes.len() != expected {
            return Err(GraphicsError::InvalidFormat {
                format: "sprite decoded byte count does not match dimensions",
            });
        }

        Ok(Sprite {
            width,
            height,
            pixels: bytes,
        })
    }
}

/// Blit `sprite` onto `fb` at `(x, y)`, respecting the alpha channel via
/// source-over premultiplied-style blending.
///
/// The sprite is clamped to the FrameBuffer bounds: only the overlapping
/// region is drawn. Returns [`GraphicsError::InvalidFormat`] if the sprite's
/// origin lies entirely outside the buffer (no overlap).
pub fn draw_sprite(
    sprite: &Sprite,
    x: u32,
    y: u32,
    fb: &mut FrameBuffer,
) -> Result<(), GraphicsError> {
    let fb_width = fb.width();
    let fb_height = fb.height();

    // Reject origins entirely outside the buffer.
    if x >= fb_width || y >= fb_height {
        return Err(GraphicsError::InvalidFormat {
            format: "draw_sprite origin out of bounds",
        });
    }

    let draw_width = sprite.width().min(fb_width - x);
    let draw_height = sprite.height().min(fb_height - y);

    if draw_width == 0 || draw_height == 0 {
        return Ok(());
    }

    for row in 0..draw_height {
        let fb_row = y + row;
        let src_row_offset = (row as usize) * (sprite.width() as usize) * 4;

        for col in 0..draw_width {
            let src_base = src_row_offset + (col as usize) * 4;
            let sr = sprite.pixels[src_base];
            let sg = sprite.pixels[src_base + 1];
            let sb = sprite.pixels[src_base + 2];
            let sa = sprite.pixels[src_base + 3];

            let dest = match fb.pixel(x + col, fb_row) {
                Some(c) => c,
                None => {
                    return Err(GraphicsError::InvalidFormat {
                        format: "draw_sprite pixel out of bounds",
                    });
                }
            };
            let dr = dest.r;
            let dg = dest.g;
            let db = dest.b;
            let da = dest.a;

            // Source-over alpha blend: out = src * (sa/255) + dst * (1 - sa/255).
            let sa_f = sa as u32;
            let inv_sa = 255u32.saturating_sub(sa_f);

            let out_r = ((sr as u32) * sa_f + (dr as u32) * inv_sa) / 255;
            let out_g = ((sg as u32) * sa_f + (dg as u32) * inv_sa) / 255;
            let out_b = ((sb as u32) * sa_f + (db as u32) * inv_sa) / 255;
            let out_a = sa_f + ((da as u32) * inv_sa) / 255;

            fb.put_pixel(
                x + col,
                fb_row,
                Color {
                    r: out_r as u8,
                    g: out_g as u8,
                    b: out_b as u8,
                    a: out_a as u8,
                },
            )?;
        }
    }

    Ok(())
}

/// Blit `sprite` onto `fb` at `(x, y)` scaled by `scale`, respecting the
/// alpha channel via source-over premultiplied-style blending.
///
/// The sprite is drawn at `sprite.width() * scale` × `sprite.height() * scale`
/// screen pixels. The sprite origin `(x, y)` is the top-left corner of the
/// scaled sprite. The sprite is clamped to the FrameBuffer bounds: only the
/// overlapping region is drawn. Returns [`GraphicsError::InvalidFormat`] if the
/// sprite's origin lies entirely outside the buffer (no overlap).
pub fn draw_sprite_scaled(
    sprite: &Sprite,
    x: u32,
    y: u32,
    scale: f32,
    fb: &mut FrameBuffer,
) -> Result<(), GraphicsError> {
    let fb_width = fb.width();
    let fb_height = fb.height();

    // Scaled sprite dimensions in screen pixels.
    let scaled_width = (sprite.width() as f32 * scale).round() as u32;
    let scaled_height = (sprite.height() as f32 * scale).round() as u32;

    // Reject origins entirely outside the buffer.
    if x >= fb_width || y >= fb_height {
        return Err(GraphicsError::InvalidFormat {
            format: "draw_sprite_scaled origin out of bounds",
        });
    }

    let draw_width = scaled_width.min(fb_width.saturating_sub(x));
    let draw_height = scaled_height.min(fb_height.saturating_sub(y));

    if draw_width == 0 || draw_height == 0 {
        return Ok(());
    }

    for row in 0..draw_height {
        let fb_row = y + row;

        // Source row in sprite coordinates (nearest-neighbor sampling).
        let src_y = (row as f32 / scale).floor() as u32;
        let src_row_offset = (src_y as usize) * (sprite.width() as usize) * 4;

        for col in 0..draw_width {
            // Source column in sprite coordinates (nearest-neighbor sampling).
            let src_x = (col as f32 / scale).floor() as u32;
            let src_base = src_row_offset + (src_x as usize) * 4;

            let sr = sprite.pixels[src_base];
            let sg = sprite.pixels[src_base + 1];
            let sb = sprite.pixels[src_base + 2];
            let sa = sprite.pixels[src_base + 3];

            let dest = match fb.pixel(x + col, fb_row) {
                Some(c) => c,
                None => {
                    return Err(GraphicsError::InvalidFormat {
                        format: "draw_sprite_scaled pixel out of bounds",
                    });
                }
            };
            let dr = dest.r;
            let dg = dest.g;
            let db = dest.b;
            let da = dest.a;

            // Source-over alpha blend: out = src * (sa/255) + dst * (1 - sa/255).
            let sa_f = sa as u32;
            let inv_sa = 255u32.saturating_sub(sa_f);

            let out_r = ((sr as u32) * sa_f + (dr as u32) * inv_sa) / 255;
            let out_g = ((sg as u32) * sa_f + (dg as u32) * inv_sa) / 255;
            let out_b = ((sb as u32) * sa_f + (db as u32) * inv_sa) / 255;
            let out_a = sa_f + ((da as u32) * inv_sa) / 255;

            fb.put_pixel(
                x + col,
                fb_row,
                Color {
                    r: out_r as u8,
                    g: out_g as u8,
                    b: out_b as u8,
                    a: out_a as u8,
                },
            )?;
        }
    }

    Ok(())
}

/// Blit `sprite` onto `fb` at `(x, y)` scaled by `scale`, respecting the
/// alpha channel via source-over premultiplied-style blending.
///
/// The sprite is drawn at `sprite.width() * scale` × `sprite.height() * scale`
/// screen pixels. The sprite origin `(x, y)` is the top-left corner of the
/// scaled sprite. The sprite is **clipped** to the FrameBuffer bounds: only the
/// overlapping region is drawn. Unlike `draw_sprite_scaled`, this function
/// never returns an error for off-screen origins — it simply clips the drawn
/// region to the framebuffer bounds.
pub fn draw_sprite_scaled_clipped(
    sprite: &Sprite,
    x: i32,
    y: i32,
    scale: f32,
    fb: &mut FrameBuffer,
    flip_x: bool,
) -> Result<(), GraphicsError> {
    let fb_width = fb.width() as i32;
    let fb_height = fb.height() as i32;

    // Scaled sprite dimensions in screen pixels.
    let scaled_width = (sprite.width() as f32 * scale).round() as i32;
    let scaled_height = (sprite.height() as f32 * scale).round() as i32;

    // Compute the overlapping region.
    let draw_left = x.max(0);
    let draw_top = y.max(0);
    let draw_right = (x + scaled_width).min(fb_width);
    let draw_bottom = (y + scaled_height).min(fb_height);

    let draw_width = draw_right - draw_left;
    let draw_height = draw_bottom - draw_top;

    if draw_width <= 0 || draw_height <= 0 {
        return Ok(());
    }

    for row in 0..draw_height {
        let fb_row = draw_top + row;

        // Source row in sprite coordinates (nearest-neighbor sampling).
        let src_y = ((draw_top - y + row) as f32 / scale).floor() as u32;
        let src_row_offset = (src_y as usize) * (sprite.width() as usize) * 4;

        for col in 0..draw_width {
            // Source column in sprite coordinates (nearest-neighbor sampling).
            // When flip_x is true, mirror the column horizontally.
            let src_x_unflipped = ((draw_left - x + col) as f32 / scale).floor() as u32;
            let src_x = if flip_x {
                sprite.width() - 1 - src_x_unflipped
            } else {
                src_x_unflipped
            };
            let src_base = src_row_offset + (src_x as usize) * 4;

            let sr = sprite.pixels[src_base];
            let sg = sprite.pixels[src_base + 1];
            let sb = sprite.pixels[src_base + 2];
            let sa = sprite.pixels[src_base + 3];

            let dest = match fb.pixel((draw_left + col) as u32, fb_row as u32) {
                Some(c) => c,
                None => {
                    return Err(GraphicsError::InvalidFormat {
                        format: "draw_sprite_scaled_clipped pixel out of bounds",
                    });
                }
            };
            let dr = dest.r;
            let dg = dest.g;
            let db = dest.b;
            let da = dest.a;

            // Source-over alpha blend: out = src * (sa/255) + dst * (1 - sa/255).
            let sa_f = sa as u32;
            let inv_sa = 255u32.saturating_sub(sa_f);

            let out_r = ((sr as u32) * sa_f + (dr as u32) * inv_sa) / 255;
            let out_g = ((sg as u32) * sa_f + (dg as u32) * inv_sa) / 255;
            let out_b = ((sb as u32) * sa_f + (db as u32) * inv_sa) / 255;
            let out_a = sa_f + ((da as u32) * inv_sa) / 255;

            fb.put_pixel(
                (draw_left + col) as u32,
                fb_row as u32,
                Color {
                    r: out_r as u8,
                    g: out_g as u8,
                    b: out_b as u8,
                    a: out_a as u8,
                },
            )?;
        }
    }

    Ok(())
}

/// Blit `sprite` into the axis-aligned destination rectangle `[x, x+w) x [y, y+h)`
/// on screen, filling it exactly via nearest-neighbor sampling.
///
/// The sprite's top-left maps to the unclipped origin `(x, y)`, so tiles partly
/// off-screen sample the correct part of the sprite. The destination rectangle
/// is clipped to the framebuffer once, before the loops; tiles entirely outside
/// the buffer are a no-op. Tiles are fully opaque, so pixels are copied straight
/// into the framebuffer row buffer with no alpha blending and no per-pixel
/// bounds checks.
///
/// Source column/row for each destination column/row are computed once per tile
/// (integer math `src = off * sprite_dim / dim`), so the inner loop does only
/// array lookups and byte copies.
pub fn draw_sprite_to_rect(
    sprite: &Sprite,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    fb: &mut FrameBuffer,
) -> Result<(), GraphicsError> {
    let fb_width = fb.width() as i32;
    let fb_height = fb.height() as i32;

    // Clip the destination rectangle to the framebuffer once.
    let draw_left = x.max(0);
    let draw_top = y.max(0);
    let draw_right = (x + w as i32).min(fb_width);
    let draw_bottom = (y + h as i32).min(fb_height);

    let draw_width = draw_right - draw_left;
    let draw_height = draw_bottom - draw_top;

    if draw_width <= 0 || draw_height <= 0 {
        return Ok(());
    }

    // How many columns/rows of the sprite are cut off on the left/top.
    // These are always >= 0 because draw_left >= x when x >= 0, and
    // draw_left = 0 >= x when x < 0.
    let x_off = draw_left - x;
    let y_off = draw_top - y;

    // Source column for each drawn column, nearest-neighbor, integer math.
    // `w`/`h` are the full (unclipped) tile dimensions. `x_off`/`y_off` are
    // always >= 0, and the products are small (tile/sprite dims), so they
    // cannot overflow u32.
    let src_cols: Vec<u32> = (0..draw_width)
        .map(|i| (x_off + i) as u32 * sprite.width() / w)
        .collect();
    // Source row for each drawn row.
    let src_rows: Vec<u32> = (0..draw_height)
        .map(|j| (y_off + j) as u32 * sprite.height() / h)
        .collect();

    let pixels = sprite.as_bytes();
    let stride = sprite.width() as usize * 4;
    let draw_left_usize = draw_left as usize;

    for j in 0..draw_height {
        let fb_row = draw_top + j;
        let src_row = src_rows[j as usize] as usize;
        let src_row_offset = src_row * stride;
        let row_slice = fb.row_bytes_mut(fb_row as u32);

        for i in 0..draw_width {
            let src_col = src_cols[i as usize] as usize;
            let src_base = src_row_offset + src_col * 4;
            // Absolute destination column = draw_left + i.
            let base = (draw_left_usize + i as usize) * 4;

            // Opaque tile: copy one RGBA8 pixel straight into the row buffer.
            row_slice[base..base + 4].copy_from_slice(&pixels[src_base..src_base + 4]);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::graphics::limits::{MAX_FRAMEBUFFER_DIMENSION, MAX_IMAGE_DIMENSION};
    use std::path::PathBuf;

    fn make_sprite(width: u32, height: u32, r: u8, g: u8, b: u8, a: u8) -> Sprite {
        let mut pixels = Vec::with_capacity((width as usize) * (height as usize) * 4);
        for _ in 0..(width as usize) * (height as usize) {
            pixels.extend_from_slice(&[r, g, b, a]);
        }
        Sprite {
            width,
            height,
            pixels,
        }
    }

    fn tmp_png_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("sprite_loader_test_{name}.png"))
    }

    fn write_test_png(path: &Path, width: u32, height: u32) {
        use image::ImageBuffer;
        let img: ImageBuffer<image::Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_fn(width, height, |_, _| image::Rgba([128, 64, 32, 200]));
        img.save(path).expect("test fixture png write");
    }

    #[test]
    fn sprite_accessors() {
        let sprite = make_sprite(3, 2, 1, 2, 3, 4);
        assert_eq!(sprite.width(), 3);
        assert_eq!(sprite.height(), 2);
        assert_eq!(sprite.as_bytes().len(), 3 * 2 * 4);
    }

    #[test]
    fn draw_sprite_blits_with_alpha() {
        let mut fb = FrameBuffer::new(4, 4).unwrap();
        let sprite = make_sprite(2, 2, 255, 0, 0, 128); // half-transparent red
        draw_sprite(&sprite, 1, 1, &mut fb).unwrap();

        // Overlapped pixel: alpha-blended over transparent black -> half red.
        let blended = fb.pixel(1, 1).unwrap();
        assert_eq!(blended.r, 128);
        assert_eq!(blended.g, 0);
        assert_eq!(blended.b, 0);
        assert_eq!(blended.a, 128);

        // Untouched pixel remains transparent black.
        let untouched = fb.pixel(0, 0).unwrap();
        assert_eq!(
            untouched,
            Color {
                r: 0,
                g: 0,
                b: 0,
                a: 0
            }
        );
    }

    #[test]
    fn draw_sprite_clamped_to_bounds() {
        let mut fb = FrameBuffer::new(4, 4).unwrap();
        let sprite = make_sprite(4, 4, 255, 0, 0, 255); // opaque red
                                                        // Origin inside, sprite extends past right/bottom edge: clamped.
        draw_sprite(&sprite, 3, 3, &mut fb).unwrap();
        assert_eq!(
            fb.pixel(3, 3),
            Some(Color {
                r: 255,
                g: 0,
                b: 0,
                a: 255
            })
        );
    }

    #[test]
    fn draw_sprite_rejects_out_of_bounds_origin() {
        let mut fb = FrameBuffer::new(4, 4).unwrap();
        let sprite = make_sprite(2, 2, 255, 0, 0, 255);
        assert!(draw_sprite(&sprite, 4, 0, &mut fb).is_err());
        assert!(draw_sprite(&sprite, 0, 4, &mut fb).is_err());
    }

    #[test]
    fn load_sprite_accepts_valid_png() {
        let path = tmp_png_path("valid");
        write_test_png(&path, 2, 2);
        let sprite = SpriteLoader::load_sprite(&path).unwrap();
        assert_eq!(sprite.width(), 2);
        assert_eq!(sprite.height(), 2);
        assert_eq!(sprite.as_bytes().len(), 2 * 2 * 4);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn load_sprite_rejects_nonexistent_path() {
        let path = PathBuf::from("does_not_exist_12345.png");
        assert!(SpriteLoader::load_sprite(&path).is_err());
    }

    #[test]
    fn load_sprite_rejects_oversized_dimension() {
        // Build a PNG larger than MAX_IMAGE_DIMENSION to trigger rejection.
        let path = tmp_png_path("oversized");
        use image::ImageBuffer;
        let side = MAX_IMAGE_DIMENSION + 1;
        let img: ImageBuffer<image::Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_fn(side, side, |_, _| image::Rgba([0, 0, 0, 0]));
        img.save(&path).expect("test fixture png write");
        assert!(SpriteLoader::load_sprite(&path).is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn load_sprite_rejects_zero_dimension_image() {
        // A 0x0 PNG is not a real image; asset_loader will reject during
        // header/bytes validation. We simply assert the loader returns an
        // error rather than a Sprite.
        let path = tmp_png_path("zero");
        std::fs::write(&path, b"\x89PNG\r\n\x1a\n").ok();
        assert!(SpriteLoader::load_sprite(&path).is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn framebuffer_dimension_constant_referenced() {
        // Ensures MAX_FRAMEBUFFER_DIMENSION / MAX_IMAGE_DIMENSION are used.
        const { assert!(MAX_FRAMEBUFFER_DIMENSION > 0) };
        const { assert!(MAX_IMAGE_DIMENSION > 0) };
    }

    #[test]
    fn committed_sprites_have_expected_dimensions() {
        let assets_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
        // Tile sprites and item are 16x16
        let square_sprite_paths = [
            assets_root.join("sprites/entities/item.png"),
            assets_root.join("sprites/tiles/wall.png"),
            assets_root.join("sprites/tiles/floor.png"),
        ];
        for path in square_sprite_paths {
            let sprite = SpriteLoader::load_sprite(&path)
                .unwrap_or_else(|e| panic!("failed to load {}: {}", path.display(), e));
            assert_eq!(
                sprite.width(),
                16,
                "sprite {} must be 16px wide",
                path.display()
            );
            assert_eq!(
                sprite.height(),
                16,
                "sprite {} must be 16px high",
                path.display()
            );
        }
        // Player and crew are 16x24 (tall)
        let tall_sprite_paths = [
            assets_root.join("sprites/entities/player.png"),
            assets_root.join("sprites/entities/crew.png"),
        ];
        for path in tall_sprite_paths {
            let sprite = SpriteLoader::load_sprite(&path)
                .unwrap_or_else(|e| panic!("failed to load {}: {}", path.display(), e));
            assert_eq!(
                sprite.width(),
                16,
                "sprite {} must be 16px wide",
                path.display()
            );
            assert_eq!(
                sprite.height(),
                24,
                "sprite {} must be 24px high",
                path.display()
            );
        }
    }

    #[test]
    fn entity_sprites_have_transparency_and_opaque_pixels() {
        let assets_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
        let entity_sprite_paths = [
            assets_root.join("sprites/entities/player.png"),
            assets_root.join("sprites/entities/crew.png"),
            assets_root.join("sprites/entities/item.png"),
        ];
        for path in entity_sprite_paths {
            let sprite = SpriteLoader::load_sprite(&path)
                .unwrap_or_else(|e| panic!("failed to load {}: {}", path.display(), e));
            let mut has_transparent = false;
            let mut has_opaque = false;
            for chunk in sprite.as_bytes().chunks(4) {
                let alpha = chunk[3];
                if alpha == 0 {
                    has_transparent = true;
                } else if alpha == 255 {
                    has_opaque = true;
                }
            }
            assert!(
                has_transparent,
                "sprite {} must have at least one fully transparent pixel",
                path.display()
            );
            assert!(
                has_opaque,
                "sprite {} must have at least one fully opaque pixel",
                path.display()
            );
        }
    }
}
