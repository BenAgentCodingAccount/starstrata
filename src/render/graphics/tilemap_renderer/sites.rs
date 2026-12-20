//! Construction-site overlays: the site picture or outline, and the progress bar.

use super::*;

/// Outline drawn round a construction site when `site.png` is missing: `#F1C40F`.
#[cfg(feature = "graphics")]
pub const SITE_OUTLINE: Color = Color {
    r: 241,
    g: 196,
    b: 15,
    a: 255,
};
/// Site progress bar colour for a build: `#2ECC71`.
#[cfg(feature = "graphics")]
pub const SITE_BUILD_BAR: Color = Color {
    r: 46,
    g: 204,
    b: 113,
    a: 255,
};
/// Site progress bar colour for a deconstruct: `#E67E22`.
#[cfg(feature = "graphics")]
pub const SITE_DECONSTRUCT_BAR: Color = Color {
    r: 230,
    g: 126,
    b: 34,
    a: 255,
};
/// The work a site's progress bar counts to (a full bar).
#[cfg(feature = "graphics")]
pub const SITE_BAR_TICKS: u32 = crate::game::construction::SITE_WORK_TICKS as u32;

/// Draw construction site overlays and progress bars on top of the drawn
/// tiles, before entities are drawn.
///
/// Every site tile gets the optional `tiles/site.png` sprite, alpha-blended
/// over the tile. When that sprite is missing, a 1-pixel `#F1C40F` outline is
/// drawn around the tile instead. Along the bottom of each site tile a
/// progress bar is drawn: its work done out of [`SITE_BAR_TICKS`] wide, green for builds and
/// orange for deconstructs.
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
    let build_bar = SITE_BUILD_BAR;
    let deconstruct_bar = SITE_DECONSTRUCT_BAR;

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
        let full_h = (bottom - top) as u32;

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

        // Progress bar along the bottom of the tile.
        let bar_h = if full_h < 8 { 1 } else { 2 };
        let bar_w = full_w
            .saturating_mul(site.progress as u32)
            .saturating_div(SITE_BAR_TICKS);
        if bar_w > 0 && bar_h > 0 {
            let bar_color = if site.deconstruct {
                deconstruct_bar
            } else {
                build_bar
            };
            let mut bar_y = bottom - bar_h;
            let mut bar_h_u32 = bar_h as u32;
            if bar_y < 0 {
                bar_h_u32 = bar_h_u32.saturating_sub((-bar_y) as u32);
                bar_y = 0;
            }
            let bar_end_y = (bar_y + bar_h_u32 as i32).min(fb_h);
            bar_h_u32 = (bar_end_y - bar_y) as u32;
            if bar_h_u32 > 0 {
                let bar_end_x = (draw_x as i32 + bar_w as i32).min(end_x as i32);
                let bar_w_u32 = (bar_end_x - draw_x as i32) as u32;
                if bar_w_u32 > 0 {
                    fb.fill_rect(draw_x, bar_y as u32, bar_w_u32, bar_h_u32, bar_color)?;
                }
            }
        }
    }

    Ok(())
}
