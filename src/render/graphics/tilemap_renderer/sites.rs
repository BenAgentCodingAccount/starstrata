//! Construction-site overlays: the site picture or outline. Their
//! progress is drawn with the HUD (`render/job_bars.rs`).

use super::*;

/// Outline drawn round a construction site when `site.png` is missing: `#F1C40F`.
#[cfg(feature = "graphics")]
pub const SITE_OUTLINE: Color = Color {
    r: 241,
    g: 196,
    b: 15,
    a: 255,
};

/// Draw construction site overlays on top of the drawn
/// tiles, before entities are drawn.
///
/// Every site tile gets the optional `tiles/site.png` sprite, alpha-blended
/// over the tile. When that sprite is missing, a 1-pixel `#F1C40F` outline is
/// drawn around the tile instead.
///
/// Returns an error if any blit rejects a rectangle extending past the
/// framebuffer bounds.
#[cfg(feature = "graphics")]
pub fn draw_site_overlays(
    sites: &[SiteView],
    camera: &Camera,
    fb: &mut FrameBuffer,
    site_overlay: Option<&Sprite>,
) -> Result<(), GraphicsError> {
    if sites.is_empty() {
        return Ok(());
    }

    let fb_w = fb.width() as i32;
    let fb_h = fb.height() as i32;

    let outline = SITE_OUTLINE;

    for site in sites {
        let tx = site.x as f32;
        let ty = site.y as f32;
        let (screen_left, screen_top) = camera.world_to_screen(tx, ty);
        let (screen_right, screen_bottom) = camera.world_to_screen(tx + 1.0, ty + 1.0);

        let left = screen_left.round() as i32;
        let top = screen_top.round() as i32;
        let right = screen_right.round() as i32;
        let bottom = screen_bottom.round() as i32;

        // Cull tiles that do not overlap the framebuffer.
        if right <= 0 || bottom <= 0 || left >= fb_w || top >= fb_h {
            continue;
        }

        let draw_x = left.max(0) as u32;
        let draw_y = top.max(0) as u32;
        let end_x = right.min(fb_w) as u32;
        let end_y = bottom.min(fb_h) as u32;
        let clip_w = end_x.saturating_sub(draw_x);
        let clip_h = end_y.saturating_sub(draw_y);
        if clip_w == 0 || clip_h == 0 {
            continue;
        }
        let full_w = (right - left) as u32;

        // Overlay: site.png alpha-blended over the tile, else a 1px outline.
        // `draw_sprite_scaled_clipped` blends per-pixel alpha, so transparent
        // (alpha-0) pixels of site.png leave the tile underneath visible
        // instead of painting them black.
        if let Some(sprite) = site_overlay {
            let scale = full_w as f32 / sprite.width() as f32;
            draw_sprite_scaled_clipped(sprite, left, top, scale, fb, false)?;
        } else {
            fb.fill_rect(draw_x, draw_y, clip_w, 1, outline)?; // top edge
            fb.fill_rect(draw_x, end_y.saturating_sub(1), clip_w, 1, outline)?; // bottom edge
            fb.fill_rect(draw_x, draw_y, 1, clip_h, outline)?; // left edge
            fb.fill_rect(end_x.saturating_sub(1), draw_y, 1, clip_h, outline)?; // right edge
        }
    }

    Ok(())
}
