//! Drawing tiles on the CPU: each tile in view, by the rules of
//! [`TilemapRenderer::tile_look`].

use super::*;

impl TilemapRenderer {
    /// Draws all visible tiles from `snapshot` into `fb` using `camera`'s
    /// world-to-screen transform.
    ///
    /// The visible world region is obtained from [`Camera::view_rect`]. Each
    /// tile inside that region is mapped to screen space via
    /// [`Camera::world_to_screen`] and drawn with [`FrameBuffer::fill_rect`] or
    /// [`FrameBuffer::blend_rect`] for the Plating style. Tiles whose screen
    /// rect does not overlap the framebuffer are skipped.
    ///
    /// Tile rectangles are computed from **rounded integer edges** for
    /// seam-free rendering: the left edge of tile (tx, ty) is the rounded
    /// screen X of its left world edge, and the right edge is the rounded
    /// screen X of its right world edge. Neighboring tiles share an edge
    /// exactly (no gaps, no overlap) at any zoom level.
    ///
    /// Returns an error if any `fill_rect` or `blend_rect` call rejects a
    /// rectangle extending past the framebuffer bounds; the error is
    /// propagated rather than swallowed.
    pub fn draw(
        &self,
        snapshot: &RenderSnapshot,
        camera: &Camera,
        fb: &mut FrameBuffer,
    ) -> Result<(), GraphicsError> {
        self.draw_tiles(snapshot, camera, fb, None)
    }

    /// Draw only the tiles of one [`TilePass`] (see [`Self::draw`]).
    pub fn draw_pass(
        &self,
        snapshot: &RenderSnapshot,
        camera: &Camera,
        fb: &mut FrameBuffer,
        pass: TilePass,
    ) -> Result<(), GraphicsError> {
        self.draw_tiles(snapshot, camera, fb, Some(pass))
    }

    fn draw_tiles(
        &self,
        snapshot: &RenderSnapshot,
        camera: &Camera,
        fb: &mut FrameBuffer,
        pass: Option<TilePass>,
    ) -> Result<(), GraphicsError> {
        if snapshot.width == 0 || snapshot.height == 0 {
            return Ok(());
        }

        let (view_left, view_top, view_right, view_bottom) = camera.view_rect();

        let fb_w = fb.width() as f32;
        let fb_h = fb.height() as f32;

        // Tile coordinate range that could overlap the viewport, expanded by
        // one tile on each side to catch tiles straddling the view rect edge.
        let min_tx = view_left.floor() as i32 - 1;
        let max_tx = view_right.ceil() as i32;
        let min_ty = view_top.floor() as i32 - 1;
        let max_ty = view_bottom.ceil() as i32;

        // Clamp the iteration range to the snapshot grid bounds.
        let start_tx = min_tx.max(0) as u32;
        let end_tx = (max_tx as u32).min(snapshot.width);
        let start_ty = min_ty.max(0) as u32;
        let end_ty = (max_ty as u32).min(snapshot.height);

        // Set of unpowered machine (x, y) coords, built once per frame so the
        // per-tile lookup is O(1) instead of a search through the whole list.
        let unpowered = unpowered_machines(snapshot);

        for ty in start_ty..end_ty {
            for tx in start_tx..end_tx {
                // Compute tile screen rect from rounded integer edges for seam-free rendering.
                // Left edge of tile (tx, ty) in screen space:
                let left_world_x = tx as f32;
                let right_world_x = (tx + 1) as f32;
                let top_world_y = ty as f32;
                let bottom_world_y = (ty + 1) as f32;

                let (screen_left, screen_top) = camera.world_to_screen(left_world_x, top_world_y);
                let (screen_right, screen_bottom) =
                    camera.world_to_screen(right_world_x, bottom_world_y);

                // Round to integer pixel boundaries for seam-free rendering.
                let x = screen_left.round() as i32;
                let y = screen_top.round() as i32;
                let right_x = screen_right.round() as i32;
                let bottom_y = screen_bottom.round() as i32;

                // Cull tiles whose screen rect does not overlap the framebuffer.
                if right_x <= 0 || bottom_y <= 0 || x >= fb_w as i32 || y >= fb_h as i32 {
                    continue;
                }

                // Clip the tile's screen rect to the framebuffer bounds. Keep
                // the unclipped origin (x, y) and the full (unclipped) width
                // and height for sprite sampling: tiles cut off by the left/
                // top edge must still sample the correct part of the sprite.
                let draw_x = x.max(0) as u32;
                let draw_y = y.max(0) as u32;
                let end_x = right_x.min(fb_w as i32) as u32;
                let end_y = bottom_y.min(fb_h as i32) as u32;

                let clip_w = end_x.saturating_sub(draw_x);
                let clip_h = end_y.saturating_sub(draw_y);
                if clip_w == 0 || clip_h == 0 {
                    continue;
                }

                let full_w = (right_x - x) as u32;
                let full_h = (bottom_y - y) as u32;

                let look = self.tile_look(snapshot, tx, ty, &unpowered);
                if pass.is_some_and(|p| !p.wants(snapshot, tx, ty, &look)) {
                    continue;
                }
                let mode = snapshot.atmos_overlay;
                // How a fill colour is shaded: blended with the band colour
                // when tinted, otherwise darkened by the light level.
                let shade = |c: Color| look.shade(c, mode);

                let rect = TileRect {
                    x,
                    y,
                    full: (full_w, full_h),
                    clip: (draw_x, draw_y, clip_w, clip_h),
                };
                match look.source {
                    TileSource::Sprite(slot) => {
                        self.draw_slot(slot, &look, mode, rect, look.flip_x, fb)?;
                    }
                    TileSource::Nothing => {}
                    TileSource::Style(style) => {
                        let darkened = shade(style.base());
                        match style {
                            TileStyle::Solid(_) => {
                                fb.fill_rect(draw_x, draw_y, clip_w, clip_h, darkened)?;
                            }
                            TileStyle::Plating { line, every, .. } => {
                                fb.fill_rect(draw_x, draw_y, clip_w, clip_h, darkened)?;
                                // Only draw lines if tile is large enough (>= 6px).
                                if clip_w >= 6 && clip_h >= 6 {
                                    if ty.is_multiple_of(every) {
                                        fb.fill_rect(draw_x, draw_y, clip_w, 1, shade(line))?;
                                    }
                                    if tx.is_multiple_of(every) {
                                        fb.fill_rect(draw_x, draw_y, 1, clip_h, shade(line))?;
                                    }
                                }
                            }
                        }
                    }
                }

                if look.dim {
                    fb.blend_rect(
                        draw_x as i32,
                        draw_y as i32,
                        clip_w,
                        clip_h,
                        MACHINE_OFF_DIM,
                    );
                }
                // What shows of the subfloor, over the tile.
                for slot in self.laid_slots(snapshot, tx, ty, &look, 0) {
                    self.draw_slot(slot, &look, mode, rect, false, fb)?;
                }
            }
        }

        Ok(())
    }

    /// Draw the image of `slot` into one tile's `rect`, at the light level
    /// and overlay band of `look`: a tinted tile draws its pre-tinted copy,
    /// an untinted one its darkened copy (level 15 is the original).
    fn draw_slot(
        &self,
        slot: SpriteSlot,
        look: &TileLook,
        mode: crate::render::atmos_colors::AtmosOverlayMode,
        rect: TileRect,
        flip_x: bool,
        fb: &mut FrameBuffer,
    ) -> Result<(), GraphicsError> {
        let (level, band) = (look.level, look.band);
        let (tinted, sprite) = match (slot, self.mask_set(slot)) {
            (_, Some((set, mask))) => set.pick(mask, level, mode, band),
            (SpriteSlot::Tile(visual, heading), None) => {
                let i = tile_slot(visual, heading);
                let tinted = band.and_then(|b| self.tile_tint.get(i, mode, b));
                let sprite = tinted.or_else(|| {
                    self.tile_cache
                        .get(i, level)
                        .or(self.tile_image(visual, heading))
                });
                (tinted.is_some(), sprite)
            }
            (_, None) => (false, None),
        };
        if let Some(sprite) = sprite {
            let (w, h) = rect.full;
            draw_sprite_to_rect(sprite, rect.x, rect.y, w, h, flip_x, fb)?;
            if !tinted {
                let (cx, cy, cw, ch) = rect.clip;
                tint_uncached(fb, band, mode, cx, cy, cw, ch);
            }
        }
        Ok(())
    }
}

/// Where one tile lands on the screen: its unclipped origin and size (for
/// sampling a sprite) and its rectangle clipped to the frame.
#[derive(Debug, Clone, Copy)]
struct TileRect {
    x: i32,
    y: i32,
    full: (u32, u32),
    clip: (u32, u32, u32, u32),
}

/// Tint a drawn tile the slow way, with a per-pixel blend. Used only for a
/// sprite that has no tinted copy (a sprite set without
/// [`TilemapRenderer::load_tile_sprites`]); does nothing when `band` is
/// `None`.
fn tint_uncached(
    fb: &mut FrameBuffer,
    band: Option<u8>,
    mode: crate::render::atmos_colors::AtmosOverlayMode,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) {
    if let Some(b) = band {
        let (r, g, b) = band_color(mode, b);
        fb.tint_rect(
            x as i32,
            y as i32,
            w,
            h,
            Color { r, g, b, a: 255 },
            OVERLAY_ALPHA,
        );
    }
}
