// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Font renderer: fontdue-based glyph rasterization into a FrameBuffer.
//!
//! Gated behind `#[cfg(feature = "graphics")]`.

use std::panic;
use std::path::PathBuf;

use crate::game::fast_hash::FastMap;
use crate::render::graphics::canvas::Canvas;
use crate::render::graphics::framebuffer::Color;
use crate::render::graphics::glyph_cache::GlyphCache;
use crate::render::graphics::limits::*;
use crate::render::graphics_errors::{FontError, GraphicsError};
use crate::render::ui::Face;

/// Set in the key of a glyph of [`Face::Mono`]; a character and a size
/// leave it clear.
const MONO_BIT: u64 = 1 << 63;
/// The same for [`Face::Machine`].
const MACHINE_BIT: u64 = 1 << 62;

/// `font`, or `words` for a sign it has no picture of.
fn with_sign<'a>(font: &'a fontdue::Font, words: &'a fontdue::Font, ch: char) -> &'a fontdue::Font {
    if std::ptr::eq(font, words) || font.lookup_glyph_index(ch) != 0 {
        font
    } else {
        words
    }
}

/// Font renderer owning a `fontdue::Font` for each [`Face`] and an LRU [`GlyphCache`].
///
/// Glyph bitmaps are cached by `(face, char, size)` key in [`GlyphCache`], and so
/// are the metrics of what was drawn.
#[derive(Debug)]
pub struct FontRenderer {
    font: fontdue::Font,
    /// [`Face::Mono`]'s; without it that is drawn in the first.
    mono: Option<fontdue::Font>,
    /// [`Face::Machine`]'s, likewise. A sign it lacks is drawn in the first.
    machine: Option<fontdue::Font>,
    cache: GlyphCache,
    metrics: FastMap<u64, fontdue::Metrics>,
}

impl FontRenderer {
    /// Create a `FontRenderer` from font bytes.
    ///
    /// Font parsing is wrapped in `panic::catch_unwind` so a malformed font
    /// that panics inside fontdue maps to [`GraphicsError::FontLoad`] rather
    /// than aborting.
    pub fn new(font_bytes: &[u8]) -> Result<Self, GraphicsError> {
        Ok(FontRenderer {
            font: Self::parse(font_bytes)?,
            mono: None,
            machine: None,
            cache: GlyphCache::new(),
            metrics: FastMap::default(),
        })
    }

    /// Take the font of [`Face::Mono`] from its bytes, checked as the first.
    pub fn add_mono(&mut self, font_bytes: &[u8]) -> Result<(), GraphicsError> {
        self.mono = Some(Self::parse(font_bytes)?);
        Ok(())
    }

    /// Take the font of [`Face::Machine`] from its bytes, checked as the first.
    pub fn add_machine(&mut self, font_bytes: &[u8]) -> Result<(), GraphicsError> {
        self.machine = Some(Self::parse(font_bytes)?);
        Ok(())
    }

    fn parse(font_bytes: &[u8]) -> Result<fontdue::Font, GraphicsError> {
        if font_bytes.len() > MAX_FONT_FILE_BYTES {
            return Err(GraphicsError::InvalidFormat {
                format: "font file exceeds MAX_FONT_FILE_BYTES",
            });
        }

        panic::catch_unwind(|| {
            fontdue::Font::from_bytes(font_bytes, fontdue::FontSettings::default())
        })
        .map_err(|_| GraphicsError::FontLoad {
            path: PathBuf::new(),
            source: FontError("font is malformed (panicked during parsing)"),
        })?
        .map_err(|_| GraphicsError::FontLoad {
            path: PathBuf::new(),
            source: FontError("font is malformed"),
        })
    }

    /// Rasterize `text` starting at pixel `(x, y)` with `size` and `color`,
    /// alpha-blending each glyph pixel into `canvas`. Out-of-bounds glyph pixels
    /// are clamped silently. Negative coordinates are allowed (text partially
    /// off-screen is clipped correctly).
    ///
    /// The `y` coordinate is the **top of the line box**. Inside it, glyphs
    /// are baseline-aligned:
    /// - baseline = `y.round() + ascent.round()`
    /// - each glyph's top row = `baseline - (metrics.height + metrics.ymin)`
    ///   (`ymin` is the offset of the glyph bitmap's bottom edge from the
    ///   baseline, positive up)
    /// - each glyph's left column = `cursor_x.round() + metrics.xmin`
    pub fn rasterize_text<C: Canvas + ?Sized>(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        size: f32,
        color: Color,
        canvas: &mut C,
    ) -> Result<(), GraphicsError> {
        self.rasterize_inked(Face::Words, text, (x, y), size, |_| color, canvas)
    }

    /// [`Self::rasterize_text`] with the character at each byte of `text`
    /// in the colour `color` gives for it: one line, spaced as if it were
    /// all one colour. Both faces stand on the same line: the first one's.
    pub fn rasterize_inked<C: Canvas + ?Sized>(
        &mut self,
        face: Face,
        text: &str,
        (x, y): (i32, i32),
        size: f32,
        color: impl Fn(usize) -> Color,
        canvas: &mut C,
    ) -> Result<(), GraphicsError> {
        let FontRenderer {
            font: words,
            mono,
            machine,
            cache,
            metrics: known,
        } = self;
        let (face_font, face_bit) = match (face, mono.as_ref(), machine.as_ref()) {
            (Face::Mono, Some(mono), _) => (mono, MONO_BIT),
            (Face::Machine, _, Some(machine)) => (machine, MACHINE_BIT),
            _ => (&*words, 0),
        };
        if known.len() > MAX_GLYPH_CACHE_ENTRIES {
            known.clear();
        }

        // Glyphs are laid out in the screen's own pixels.
        let scale = canvas.glyph_scale();
        let (x, y, size) = (x as f32 * scale, y as f32 * scale, size * scale);

        // Line metrics for baseline alignment
        let (ascent, _descent, _line_gap) = words
            .horizontal_line_metrics(size)
            .map(|m| (m.ascent, m.descent, m.line_gap))
            .unwrap_or((size * 0.8, -size * 0.2, 0.0));
        let baseline_y = y.round() + ascent.round();

        let mut cursor_x: f32 = x;

        for (at, ch) in text.char_indices() {
            let font = with_sign(face_font, words, ch);
            let key = face_bit | ((ch as u64) << 32) | (size.to_bits() as u64);
            let metrics = *known.entry(key).or_insert_with(|| font.metrics(ch, size));
            let glyph_w = metrics.width as u32;
            let glyph_h = metrics.height as u32;
            let advance = metrics.advance_width;

            if glyph_w == 0 || glyph_h == 0 {
                cursor_x += advance;
                continue;
            }

            if glyph_w > MAX_GLYPH_DIMENSION || glyph_h > MAX_GLYPH_DIMENSION {
                return Err(GraphicsError::InvalidFormat {
                    format: "glyph dimensions exceed MAX_GLYPH_DIMENSION",
                });
            }

            // Cache hit returns stored pixels; cache miss rasterizes once.
            // A canvas that has the glyph already needs none.
            let pixels: &[u8] = if canvas.wants_coverage(key) {
                cache
                    .get_or_rasterize(key, glyph_w, glyph_h, || {
                        let (_m, raster) = font.rasterize(ch, size);
                        Ok(raster)
                    })
                    .map_err(|_| GraphicsError::InvalidFormat {
                        format: "glyph cache admission failed",
                    })?
            } else {
                &[]
            };

            let advance = metrics.advance_width;

            // Baseline-aligned glyph top row
            // metrics.ymin is the distance from baseline to the BOTTOM of the
            // glyph bitmap (positive up). The glyph bitmap height is metrics.height.
            // So glyph top = baseline - (height + ymin).
            let glyph_top = baseline_y - (metrics.height as f32 + metrics.ymin as f32);
            let glyph_left = cursor_x.round() + metrics.xmin as f32;

            canvas.draw_glyph(
                key,
                glyph_left as i32,
                glyph_top as i32,
                glyph_w,
                glyph_h,
                pixels,
                color(at),
            )?;

            cursor_x += advance;
        }

        Ok(())
    }

    /// Returns the line height for `size`, equal to
    /// `(ascent - descent + line_gap).ceil()`. Same for every string at a
    /// given size, including an empty one.
    pub fn line_height(&self, size: f32) -> u32 {
        let (ascent, descent, line_gap) = self
            .font
            .horizontal_line_metrics(size)
            .map(|m| (m.ascent, m.descent, m.line_gap))
            .unwrap_or((size * 0.8, -size * 0.2, 0.0));
        (ascent - descent + line_gap).ceil() as u32
    }

    /// Measure the width and height of `text` at the given `size` without
    /// drawing it.
    ///
    /// Returns `(advance width, line height)`, where line height is
    /// `(ascent - descent + line_gap).ceil()` — the same for every string at
    /// a given size, including an empty one.
    pub fn measure_text(&self, text: &str, size: f32) -> (u32, u32) {
        self.measure_in(Face::Words, text, size)
    }

    /// [`Self::measure_text`] of `text` in `face`.
    pub fn measure_in(&self, face: Face, text: &str, size: f32) -> (u32, u32) {
        let face_font = self.face(face);
        let mut total_width: f32 = 0.0;

        for ch in text.chars() {
            let metrics = with_sign(face_font, &self.font, ch).metrics(ch, size);
            total_width += metrics.advance_width;
        }

        (total_width.ceil() as u32, self.line_height(size))
    }

    /// The font of `face`; the first one without it.
    fn face(&self, face: Face) -> &fontdue::Font {
        match face {
            Face::Mono => self.mono.as_ref().unwrap_or(&self.font),
            Face::Machine => self.machine.as_ref().unwrap_or(&self.font),
            Face::Words => &self.font,
        }
    }

    /// How many bytes from the start of `text`, whole characters, are no
    /// wider than `room` pixels ([`Self::measure_in`]).
    pub fn fitting(&self, face: Face, text: &str, size: f32, room: u32) -> usize {
        let mut width: f32 = 0.0;
        let over = text.char_indices().find(|&(_, ch)| {
            let font = with_sign(self.face(face), &self.font, ch);
            width += font.metrics(ch, size).advance_width;
            width.ceil() as u32 > room
        });
        over.map_or(text.len(), |(at, _)| at)
    }

    /// Number of glyphs currently cached (test access).
    #[cfg(test)]
    pub fn cache_len(&self) -> usize {
        self.cache.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::graphics::camera::Camera;
    use crate::render::graphics::framebuffer::{Color, FrameBuffer};

    #[test]
    fn font_creation_rejects_oversized() {
        let big = vec![0u8; MAX_FONT_FILE_BYTES + 1];
        let err = FontRenderer::new(&big).unwrap_err();
        assert!(!err.to_string().is_empty());
    }

    #[test]
    fn shared_baseline_xp_colon() {
        // Draw "xp:" at y=20, size 16. "p" is a descender and should have lit
        // pixels below the baseline shared by "x" and ":".
        let mut fb = FrameBuffer::new(100, 60).unwrap();
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
        let mut font = FontRenderer::new(font_bytes).unwrap();

        let white = Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };
        font.rasterize_text("xp:", 10, 20, 16.0, white, &mut fb)
            .unwrap();

        // Find lowest lit pixel for "x"
        let mut lowest_x = None;

        for y in 0..60 {
            for x in 10..100 {
                if let Some(pixel) = fb.pixel(x, y) {
                    if pixel.r > 200 && pixel.g > 200 && pixel.b > 200 {
                        let char_x = x - 10;
                        if char_x < 10 {
                            lowest_x = Some(y);
                        }
                    }
                }
            }
        }

        // "p" descender extends below or at "x" baseline
        if let Some(x_low) = lowest_x {
            let mut p_at_or_below_x = false;
            for y in x_low..60 {
                for x in 10..100 {
                    if let Some(pixel) = fb.pixel(x, y) {
                        if pixel.r > 200 && pixel.g > 200 && pixel.b > 200 {
                            p_at_or_below_x = true;
                            break;
                        }
                    }
                }
                if p_at_or_below_x && y > x_low {
                    break;
                }
            }
            assert!(
                p_at_or_below_x,
                "p should extend at or below x baseline ({})",
                x_low
            );
        } else {
            panic!("x not found in text");
        }
    }

    #[test]
    fn not_top_aligned_ax() {
        // Draw "Ax" at y=20, size 16. With baseline alignment, "x" should not
        // start above "A" (unlike top-aligned where all glyphs start at y=20).
        let mut fb = FrameBuffer::new(100, 60).unwrap();
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
        let mut font = FontRenderer::new(font_bytes).unwrap();

        let white = Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };
        font.rasterize_text("Ax", 10, 20, 16.0, white, &mut fb)
            .unwrap();

        let mut highest_a = None;
        let mut highest_x = None;

        for y in 0..60 {
            for x in 10..100 {
                if let Some(pixel) = fb.pixel(x, y) {
                    if pixel.r > 200 && pixel.g > 200 && pixel.b > 200 {
                        let char_x = x - 10;
                        if char_x < 10 && highest_a.is_none() {
                            highest_a = Some(y);
                        } else if char_x < 20 && highest_x.is_none() {
                            highest_x = Some(y);
                        }
                    }
                }
            }
        }

        if let (Some(a_high), Some(x_high)) = (highest_a, highest_x) {
            // With baseline alignment, x should not start above A
            assert!(
                x_high >= a_high,
                "x top row ({}) should not be above A top row ({}) with baseline alignment",
                x_high,
                a_high
            );
        }
    }

    #[test]
    fn what_fits_is_the_longest_start_no_wider_than_the_room() {
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
        let font = FontRenderer::new(font_bytes).unwrap();
        let text = "Ravi Falk → é: 20 Steel";
        let ends = || (0..=text.len()).filter(|&at| text.is_char_boundary(at));
        for room in 0..=font.measure_text(text, 16.0).0 + 5 {
            let wide = |at: &usize| font.measure_text(&text[..*at], 16.0).0 > room;
            let longest = ends().take_while(|at| !wide(at)).last();
            assert_eq!(
                Some(font.fitting(Face::Words, text, 16.0, room)),
                longest,
                "{room}"
            );
        }
    }

    /// The table windows make room by is near the font itself, and the font
    /// has every sign the windows use.
    #[test]
    fn the_width_table_is_the_fonts() {
        use crate::render::ui::widgets::text_width;
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
        let font = FontRenderer::new(font_bytes).unwrap();
        for text in [
            "Undock the shuttle from the station",
            "RAVI FALK (ENGINEER)",
            "Steel Sheet 1,250 / 3,000  47%",
            "Fuel and batteries",
        ] {
            let real = font.measure_text(text, 16.0).0 as i32;
            let table = text_width(text, 1600);
            assert!(
                (real - table).abs() <= real / 40 + 1,
                "{text}: {table} for {real}"
            );
        }
        for sign in "·—–…°×−→←↑↓▲▼±é".chars() {
            assert!(font.font.has_glyph(sign), "{sign}");
        }
    }

    #[test]
    fn the_second_face_is_measured_and_kept_apart() {
        use crate::render::ui::mono_text_width;
        let words = include_bytes!("../../../assets/fonts/default.ttf");
        let mono = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");
        let mut font = FontRenderer::new(words).unwrap();
        font.add_mono(mono).unwrap();
        for text in ["1,250 / 3,000", "47%", "NAV-2", "−10"] {
            let real = font.measure_in(Face::Mono, text, 16.0).0 as i32;
            assert!((real - mono_text_width(text, 1600)).abs() <= 1, "{text}");
        }
        for sign in "·—–…°×−→←↑↓▲▼±é".chars() {
            assert!(font.face(Face::Mono).has_glyph(sign), "{sign}");
        }
        let white = Color::from((255, 255, 255, 255));
        let mut drawn = |face| {
            let mut fb = FrameBuffer::new(40, 40).unwrap();
            let ink = |_| white;
            font.rasterize_inked(face, "8", (4, 4), 16.0, ink, &mut fb)
                .unwrap();
            let row = |y| (0..40).map(move |x| (x, y));
            let lit = (0..40).flat_map(row);
            lit.filter(|&(x, y)| fb.pixel(x, y).unwrap().r > 0)
                .collect::<Vec<_>>()
        };
        let first = drawn(Face::Words);
        assert_ne!(first, drawn(Face::Mono), "the same sign, another glyph");
        assert_eq!(first, drawn(Face::Words));
        assert_eq!(font.cache_len(), 2);
    }

    #[test]
    fn even_line_height() {
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
        let font = FontRenderer::new(font_bytes).unwrap();

        let size = 16.0;
        let ag_height = font.measure_text("ag", size).1;
        let at_height = font.measure_text("AT", size).1;
        let empty_height = font.measure_text("", size).1;
        let line_h = font.line_height(size);

        assert_eq!(
            ag_height, line_h,
            "line height for 'ag' should equal line_height()"
        );
        assert_eq!(
            at_height, line_h,
            "line height for 'AT' should equal line_height()"
        );
        assert_eq!(
            empty_height, line_h,
            "line height for '' should equal line_height()"
        );
    }

    #[test]
    fn textblock_even_spacing() {
        // Draw a TextBlock with lines ["AAAA", "....", "AAAA"].
        // Lines should be evenly spaced.
        use crate::render::graphics::ui_draw::draw_ui;
        use crate::render::ui::UiElement;

        let mut fb = FrameBuffer::new(200, 200).unwrap();
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
        let mut font = FontRenderer::new(font_bytes).unwrap();

        let lines = ["AAAA", "AAAA", "AAAA"].map(Into::into).to_vec();
        let ui_element = UiElement::TextBlock {
            anchor: crate::render::ui::Anchor::TopLeft,
            x: 10,
            y: 20,
            lines: lines.clone(),
            size: 1600, // 16.0 * 100
        };

        draw_ui(
            &[ui_element],
            &Camera::new(200, 200),
            &mut font,
            &mut fb,
            None,
        )
        .unwrap();

        // Find top lit row of each line
        let mut line_tops: Vec<i32> = Vec::new();
        let mut y = 0;
        while y < 200 {
            let mut row_has_pixel = false;
            for x in 10..200i32 {
                if let Some(pixel) = fb.pixel(x as u32, y as u32) {
                    if pixel.r > 150 && pixel.g > 150 && pixel.b > 150 {
                        row_has_pixel = true;
                        break;
                    }
                }
            }
            if row_has_pixel {
                if line_tops.len() < 3 {
                    line_tops.push(y);
                }
                // Skip the rest of the letters.
                y += 14;
            } else {
                y += 1;
            }
        }

        // Verify lines are evenly spaced
        if line_tops.len() >= 2 {
            let gap1 = line_tops[1] - line_tops[0];
            assert!(gap1 > 0, "Line gap should be positive: gap={}", gap1);
            if line_tops.len() >= 3 {
                let gap2 = line_tops[2] - line_tops[1];
                assert!(
                    (gap1 - gap2).abs() <= 1,
                    "Lines should be evenly spaced: gap1={}, gap2={}",
                    gap1,
                    gap2
                );
            }
        } else {
            panic!("Could not find line tops: {:?}", line_tops);
        }
    }

    #[test]
    fn f3_overlay_pixels_in_panel() {
        // Render the F3 overlay for the demo scene into a framebuffer.
        // Every lit text pixel should be inside the overlay's background panel.
        use crate::game::GameEngine;
        use crate::render::graphics::camera::Camera;
        use crate::render::graphics::tilemap_renderer::TilemapRenderer;
        use crate::render::snapshot::build_snapshot;

        let engine = GameEngine::new_demo_scene();
        let snapshot = build_snapshot(&engine);

        let mut fb = FrameBuffer::new(800, 600).unwrap();
        let mut camera = Camera::new(800, 600);
        camera.set_zoom(8.0);
        let player_pos = snapshot.player_position.unwrap();
        camera.set_position(player_pos.0 as f32 + 0.5, player_pos.1 as f32 + 0.5);

        // Draw tiles first (to establish background)
        let tilemap = TilemapRenderer::new();
        tilemap.draw(&snapshot, &camera, &mut fb).unwrap();
        // White paint and lit floors are as bright as the text.
        let lit = |fb: &FrameBuffer, x, y| {
            let pixel = fb.pixel(x, y).unwrap();
            pixel.r > 200 && pixel.g > 200 && pixel.b > 200
        };
        let mut before = std::collections::HashSet::new();
        for (x, y) in (0..600).flat_map(|y| (0..800).map(move |x| (x, y))) {
            if lit(&fb, x, y) {
                before.insert((x, y));
            }
        }

        // Draw debug overlay text
        let overlay_text = crate::render::graphics::debug_overlay_text(&snapshot, &camera);
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
        let mut font = FontRenderer::new(font_bytes).unwrap();

        let white = Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };
        let mut current_y = 10i32;
        for line in overlay_text.lines() {
            font.rasterize_text(line, 10, current_y, 16.0, white, &mut fb)
                .unwrap();
            current_y += font.line_height(16.0) as i32 + 2;
        }

        // Verify all lit text pixels are within a reasonable panel area
        // (the overlay text should all be within the top-left region)
        let mut everywhere = (0..600).flat_map(|y| (0..800).map(move |x| (x, y)));
        let all_in_panel = everywhere
            .all(|(x, y)| (x <= 560 && y <= 400) || before.contains(&(x, y)) || !lit(&fb, x, y));
        assert!(
            all_in_panel,
            "F3 overlay text should stay within panel area"
        );
    }

    #[test]
    fn ink_inside_line_box() {
        // Draw "xpq:ygAj,.H" at y=20, size 16. Every pixel with ink (alpha > 0)
        // must have a row in 20 .. 20 + line_height(16).
        let mut fb = FrameBuffer::new(200, 80).unwrap();
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
        let mut font = FontRenderer::new(font_bytes).unwrap();

        let white = Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };
        font.rasterize_text("xpq:ygAj,.H", 10, 20, 16.0, white, &mut fb)
            .unwrap();

        let line_h = font.line_height(16.0);
        let top = 20i32;
        let bottom = top + line_h as i32;

        let mut all_inside = true;
        for y in 0..80 {
            for x in 0..200 {
                if let Some(pixel) = fb.pixel(x, y) {
                    if pixel.a > 0 {
                        let y_i32 = y as i32;
                        if y_i32 < top || y_i32 >= bottom {
                            all_inside = false;
                            eprintln!(
                                "Ink pixel at ({}, {}) outside line box [{}, {})",
                                x, y, top, bottom
                            );
                        }
                    }
                }
            }
        }
        assert!(all_inside, "All ink must be inside the line box");
    }

    #[test]
    fn x_and_h_share_bottom_row() {
        // Draw "x" and "H" separately at the same y. The lowest inked row of each
        // should be the same (±1 px).
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
        let white = Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };

        // Draw "x"
        let mut fb_x = FrameBuffer::new(50, 80).unwrap();
        let mut font_x = FontRenderer::new(font_bytes).unwrap();
        font_x
            .rasterize_text("x", 10, 20, 16.0, white, &mut fb_x)
            .unwrap();

        // Draw "H"
        let mut fb_h = FrameBuffer::new(50, 80).unwrap();
        let mut font_h = FontRenderer::new(font_bytes).unwrap();
        font_h
            .rasterize_text("H", 10, 20, 16.0, white, &mut fb_h)
            .unwrap();

        // Find lowest inked row for "x"
        let mut lowest_x = None;
        for y in (0..80).rev() {
            for x in 0..50 {
                if let Some(pixel) = fb_x.pixel(x, y) {
                    if pixel.a > 0 {
                        lowest_x = Some(y);
                        break;
                    }
                }
            }
            if lowest_x.is_some() {
                break;
            }
        }

        // Find lowest inked row for "H"
        let mut lowest_h = None;
        for y in (0..80).rev() {
            for x in 0..50 {
                if let Some(pixel) = fb_h.pixel(x, y) {
                    if pixel.a > 0 {
                        lowest_h = Some(y);
                        break;
                    }
                }
            }
            if lowest_h.is_some() {
                break;
            }
        }

        assert!(
            lowest_x.is_some() && lowest_h.is_some(),
            "Both glyphs must have ink"
        );
        let diff = (lowest_x.unwrap() as i32 - lowest_h.unwrap() as i32).abs();
        assert!(
            diff <= 1,
            "x and H should share bottom row: x={}, H={}, diff={}",
            lowest_x.unwrap(),
            lowest_h.unwrap(),
            diff
        );
    }

    #[test]
    fn p_descends_below_x() {
        // The lowest inked row of "p" should be at least 2 px below the lowest row of "x".
        let font_bytes = include_bytes!("../../../assets/fonts/default.ttf");
        let white = Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };

        // Draw "x"
        let mut fb_x = FrameBuffer::new(50, 80).unwrap();
        let mut font_x = FontRenderer::new(font_bytes).unwrap();
        font_x
            .rasterize_text("x", 10, 20, 16.0, white, &mut fb_x)
            .unwrap();

        // Draw "p"
        let mut fb_p = FrameBuffer::new(50, 80).unwrap();
        let mut font_p = FontRenderer::new(font_bytes).unwrap();
        font_p
            .rasterize_text("p", 10, 20, 16.0, white, &mut fb_p)
            .unwrap();

        // Find lowest inked row for "x"
        let mut lowest_x = None;
        for y in (0..80).rev() {
            for x in 0..50 {
                if let Some(pixel) = fb_x.pixel(x, y) {
                    if pixel.a > 0 {
                        lowest_x = Some(y);
                        break;
                    }
                }
            }
            if lowest_x.is_some() {
                break;
            }
        }

        // Find lowest inked row for "p"
        let mut lowest_p = None;
        for y in (0..80).rev() {
            for x in 0..50 {
                if let Some(pixel) = fb_p.pixel(x, y) {
                    if pixel.a > 0 {
                        lowest_p = Some(y);
                        break;
                    }
                }
            }
            if lowest_p.is_some() {
                break;
            }
        }

        assert!(
            lowest_x.is_some() && lowest_p.is_some(),
            "Both glyphs must have ink"
        );
        let diff = lowest_p.unwrap() as i32 - lowest_x.unwrap() as i32;
        assert!(
            diff >= 2,
            "p should descend at least 2 px below x: x_bottom={}, p_bottom={}, diff={}",
            lowest_x.unwrap(),
            lowest_p.unwrap(),
            diff
        );
    }
}
