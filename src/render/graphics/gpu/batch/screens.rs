//! The pictures of wall screens ([`ScreenView`]) in the world: laid out as
//! the UI is ([`crate::render::ui::holo`]) at the size they have on the
//! monitor, so their letters are as sharp from near as from afar, and drawn
//! as quads on the wall, always upright.

use std::collections::HashMap;

use super::{visible_tiles, DrawLayer, GlyphBitmap, ImageKey, Pose, Quad, Space};
use crate::game::world::Heading;
use crate::render::graphics::camera::Camera;
use crate::render::graphics::canvas::Canvas;
use crate::render::graphics::font_renderer::FontRenderer;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics::framebuffer::{Color, FrameBuffer};
use crate::render::graphics::sprite_loader::Sprite;
use crate::render::graphics::ui_draw::draw_ui;
use crate::render::graphics_errors::GraphicsError;
use crate::render::snapshot::{Cell, ScreenView};
use crate::render::ui::shape::Shape;
use crate::render::ui::{holo, Rect};

/// How far a picture stays from the edges of its wall.
const MARGIN: f32 = 0.06;

/// How strongly the pictures of a level seen from above show.
const BELOW: u8 = 150;

/// The glyphs a frame needs: which the atlas has, and those it lacks.
pub(super) struct Glyphs<'a> {
    pub known: &'a dyn Fn(u64) -> bool,
    pub new: &'a mut HashMap<u64, GlyphBitmap>,
}

impl Glyphs<'_> {
    pub(super) fn wants(&self, key: u64) -> bool {
        !(self.known)(key) && !self.new.contains_key(&key)
    }

    /// Keep glyph `key` for the atlas, if it lacks it.
    pub(super) fn offer(&mut self, key: u64, w: u32, h: u32, coverage: &[u8]) {
        if self.wants(key) {
            let coverage = coverage.to_vec();
            self.new.insert(key, GlyphBitmap { w, h, coverage });
        }
    }
}

/// Where the picture of `view` is on its grid: over the wall.
fn place(view: &ScreenView) -> [f32; 4] {
    let (x, y) = (f32::from(view.at.0), f32::from(view.at.1));
    let long = f32::from(view.long);
    let (dx, dy) = view.wall.offset();
    let (x, y) = (x + f32::from(dx), y + f32::from(dy));
    let (w, h) = match view.wall {
        Heading::N | Heading::S => (long, 1.0),
        Heading::E | Heading::W => (1.0, long),
    };
    [x + MARGIN, y + MARGIN, x + w - MARGIN, y + h - MARGIN]
}

/// A picture as it stands on the monitor.
struct Placed<'a> {
    shown: &'a holo::Shown,
    /// Its upper left corner, in tiles of its grid.
    at: (f32, f32),
    pose: Pose,
    /// In pixels of the monitor.
    size: (i32, i32),
}

/// The pictures on layer `l` that are in view.
fn in_view<'a>(l: &DrawLayer<'a>, camera: &Camera) -> Vec<Placed<'a>> {
    if l.layer.screens.is_empty() {
        return Vec::new();
    }
    let (x0, y0, x1, y1) = visible_tiles(camera, l.pose);
    let sharp = camera.zoom() * camera.scale();
    let up = l.up.tiles;
    let placed = |view: &'a ScreenView| {
        let [left, top, right, bottom] = place(view);
        let seen = right > x0 as f32 && left < x1 as f32 && bottom > y0 as f32 && top < y1 as f32;
        let (cx, cy) = ((left + right) / 2.0, (top + bottom) / 2.0);
        let pose = l.pose.upright_about(up, cx, cy);
        let (w, h) = match l.pose.turns_to(up) % 2 {
            0 => (right - left, bottom - top),
            _ => (bottom - top, right - left),
        };
        seen.then(|| Placed {
            shown: &view.shown,
            at: on_whole_pixels((cx - w / 2.0, cy - h / 2.0), pose, camera),
            pose,
            size: ((w * sharp).round() as i32, (h * sharp).round() as i32),
        })
    };
    l.layer.screens.iter().filter_map(placed).collect()
}

/// Draw the pictures on layer `l` straight into `fb`: those that stand
/// upright on the monitor, on the level looked at.
pub fn draw_screens(
    assets: &mut RenderAssets,
    l: &DrawLayer,
    camera: &Camera,
    fb: &mut FrameBuffer,
) -> Result<(), GraphicsError> {
    let Some(font) = assets.font.as_mut().filter(|_| l.layer.depth == 0) else {
        return Ok(());
    };
    for p in in_view(l, camera) {
        if p.pose.cos < 0.9999 || camera.is_turned() {
            continue;
        }
        let (x, y) = p.pose.apply(p.at.0, p.at.1);
        let (x, y) = camera.world_to_screen(x, y);
        let rect = Rect::new(x.round() as i32, y.round() as i32, p.size.0, p.size.1);
        let face = holo::face(p.shown, rect);
        draw_ui(&face, camera, font, fb, Some(&assets.sprites))?;
    }
    Ok(())
}

/// Draw the pictures on layer `l`.
pub(super) fn push_screens(
    font: &mut FontRenderer,
    l: &DrawLayer,
    camera: &Camera,
    glyphs: &mut Glyphs,
    quads: &mut Vec<Quad>,
) -> Result<(), GraphicsError> {
    let sharp = camera.zoom() * camera.scale();
    for p in in_view(l, camera) {
        let first = quads.len();
        let mut canvas = WallCanvas {
            quads,
            glyphs,
            at: p.at,
            pose: p.pose,
            sharp,
            size: (p.size.0.max(0) as u32, p.size.1.max(0) as u32),
        };
        let face = holo::face(p.shown, Rect::new(0, 0, p.size.0, p.size.1));
        draw_ui(&face, camera, font, &mut canvas, None)?;
        if l.layer.depth > 0 {
            super::fade(&mut quads[first..], BELOW);
        }
    }
    Ok(())
}

/// `at` moved by less than a pixel to stand on a whole one of the monitor,
/// if the picture is upright there: letters are drawn pixel for pixel.
fn on_whole_pixels(at: (f32, f32), pose: Pose, camera: &Camera) -> (f32, f32) {
    if pose.cos < 0.9999 || camera.is_turned() {
        return at;
    }
    let (x, y) = pose.apply(at.0, at.1);
    let (x, y) = camera.world_to_screen(x, y);
    let off = |v: f32| ((v * camera.scale()).round() / camera.scale() - v) / camera.zoom();
    (at.0 + off(x), at.1 + off(y))
}

/// [`Canvas`] of one picture on a wall, in pixels of the monitor from its
/// upper left corner.
struct WallCanvas<'a, 'g> {
    quads: &'a mut Vec<Quad>,
    glyphs: &'a mut Glyphs<'g>,
    /// Its upper left corner, in tiles.
    at: (f32, f32),
    pose: Pose,
    /// Pixels of the monitor to a tile.
    sharp: f32,
    size: (u32, u32),
}

impl WallCanvas<'_, '_> {
    fn push(&mut self, (x, y, w, h): (i32, i32, u32, u32), image: ImageKey, mul: [u8; 4]) {
        let tiles = |from: f32, px: i32| from + px as f32 / self.sharp;
        let rect = [
            tiles(self.at.0, x),
            tiles(self.at.1, y),
            tiles(self.at.0, x + w as i32),
            tiles(self.at.1, y + h as i32),
        ];
        self.quads.push(Quad {
            mul,
            pose: self.pose,
            ..Quad::image(Space::World, rect, image)
        });
    }
}

impl Canvas for WallCanvas<'_, '_> {
    fn canvas_width(&self) -> u32 {
        self.size.0
    }

    fn canvas_height(&self) -> u32 {
        self.size.1
    }

    fn blend_rect(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color) {
        if w > 0 && h > 0 {
            let mul = [color.r, color.g, color.b, color.a];
            self.push((x, y, w, h), ImageKey::White, mul);
        }
    }

    /// Shapes are drawn on the screen only: a picture has none.
    fn draw_shape(&mut self, _: &Shape) {}

    fn draw_picture(
        &mut self,
        cell: Cell,
        _: Option<&Sprite>,
        rect: Rect,
        (r, g, b): (u8, u8, u8),
    ) {
        let rect = (rect.x, rect.y, rect.w, rect.h);
        self.push(rect, cell.into(), [r, g, b, 255]);
    }

    fn wants_coverage(&self, key: u64) -> bool {
        self.glyphs.wants(key)
    }

    fn draw_glyph(
        &mut self,
        key: u64,
        left: i32,
        top: i32,
        w: u32,
        h: u32,
        coverage: &[u8],
        color: Color,
    ) -> Result<(), GraphicsError> {
        if w > 0 && h > 0 {
            self.glyphs.offer(key, w, h, coverage);
            let mul = [color.r, color.g, color.b, color.a];
            self.push((left, top, w, h), ImageKey::Glyph(key), mul);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{build_frame, FrameBatch};
    use super::*;
    use crate::game::world::{Fixture, FixtureKind, Shows, TileKind};
    use crate::game::{Defs, GameEngine};
    use crate::render::snapshot::build_snapshot;

    fn frame(zoom: f32) -> FrameBatch {
        let mut engine = GameEngine::new_with_test_room();
        let map = engine.tile_map_mut();
        map.set_tile(4, 3, TileKind::Wall).unwrap();
        let mut screen = Fixture::new(FixtureKind(2));
        screen.shows = Shows::Clock;
        map.set_fixture((4, 4, Heading::N), Some(screen)).unwrap();
        engine.base_level_mut().power.powered_fixtures = vec![(4, 4, Heading::N)];
        let mut assets = RenderAssets::new();
        assets.load_from(std::path::Path::new("assets"), Defs::builtin());
        let mut camera = Camera::new(800, 600);
        camera.set_position(4.5, 3.5);
        camera.set_zoom(zoom);
        build_frame(&mut assets, &build_snapshot(&engine), &camera, &|_| false).unwrap()
    }

    #[test]
    fn a_nearer_screen_has_larger_letters_and_all_are_over_its_wall() {
        let tallest = |zoom| {
            let frame = frame(zoom);
            for quad in &frame.quads[..frame.world_quads] {
                if matches!(quad.image, ImageKey::Glyph(_)) {
                    let [l, t, r, b] = quad.rect;
                    assert!(l >= 4.0 && r <= 5.0 && t >= 3.0 && b <= 4.0, "{quad:?}");
                }
            }
            frame.new_glyphs.values().map(|g| g.h).max().unwrap_or(0)
        };
        assert!(tallest(200.0) > 2 * tallest(60.0));
        assert!(tallest(60.0) > 0);
    }
}
