// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Graphics module: resource caps, asset loading, atlases, glyph cache,
//! and the softbuffer renderer placeholder.
//!
//! All items in this module are gated behind the `graphics` feature. The
//! `limits` sub-module has no external dependencies and compiles with or
//! without the feature; every other sub-module imports graphics crates and
//! is `#[cfg(feature = "graphics")]`.
//!
//! # Accounting model
//!
//! Resources are tracked in two separate pools:
//!
//! 1. **Resource pool** ([`crate::render::graphics::limits::MAX_RESOURCE_MEMORY_BYTES`]):
//!    atlases, decoded images, fonts, glyph cache entries.
//! 2. **Framebuffer pool** ([`crate::render::graphics::limits::MAX_FRAMEBUFFER_BYTES`]):
//!    framebuffer/back-buffer memory only.
//!
//! These pools are enforced independently.

#![allow(dead_code)] // placeholder modules until Phase 2

pub mod limits;

#[cfg(feature = "graphics")]
pub mod canvas;

#[cfg(feature = "graphics")]
pub mod frame;

#[cfg(feature = "graphics")]
pub mod gpu;

#[cfg(feature = "graphics")]
pub mod raster;

#[cfg(feature = "graphics")]
pub mod ui_draw;

#[cfg(feature = "graphics")]
pub mod asset_loader;

#[cfg(feature = "graphics")]
mod glyph_cache;

#[cfg(feature = "graphics")]
mod shape_pixels;

#[cfg(feature = "graphics")]
pub mod softbuffer_renderer;

#[cfg(feature = "graphics")]
pub mod framebuffer;

#[cfg(feature = "graphics")]
pub mod font_renderer;

#[cfg(feature = "graphics")]
pub mod sprite_loader;

#[cfg(feature = "graphics")]
pub mod native;

#[cfg(feature = "graphics")]
pub mod heading_images;

#[cfg(feature = "graphics")]
mod blueprint_tint;

#[cfg(feature = "graphics")]
pub mod sprite_renderer;

#[cfg(feature = "graphics")]
pub mod camera;

#[cfg(feature = "graphics")]
pub mod tilemap_renderer;

use crate::game::world::TileKind;
use crate::render::graphics::camera::Camera;
use crate::render::graphics_errors::GraphicsError;
use crate::render::snapshot::RenderSnapshot;

/// Trait for rendering a frame to a graphics surface.
///
/// Implementations are responsible for presenting a full frame from a
/// [`RenderSnapshot`] to a graphics surface (e.g. `winit` + `softbuffer`).
///
/// Errors from drawing (tile culling, sprite blitting, text rasterization,
/// buffer presentation) are propagated — they must never be silently
/// swallowed.
///
/// # Object safety
///
/// This trait is object-safe: it has no `async` methods, no generic
/// parameters, and no `Self: Sized` bounds. It can be used as `Box<dyn
/// GraphicsRenderer>`.
pub trait GraphicsRenderer {
    /// Draw one frame from `snapshot` to the graphics surface.
    ///
    /// Returns an error if any part of the draw pipeline fails. Callers must
    /// handle the error; it must not be discarded.
    fn draw(&mut self, snapshot: &RenderSnapshot) -> Result<(), GraphicsError>;

    /// Resize the graphics surface to `width` x `height` pixels.
    ///
    /// Returns an error if the dimensions are invalid or the resize fails.
    /// The implementation should clamp dimensions to valid limits if possible,
    /// and return an error if the request cannot be satisfied.
    fn resize(&mut self, width: u32, height: u32) -> Result<(), GraphicsError>;

    /// Draw the UI `scale` times as large, the world as large as before.
    /// From then on [`Self::width`], [`Self::height`], the camera and the UI
    /// are in pixels `scale` of the screen's each ([`Camera::scale`]). A
    /// renderer that cannot leaves everything as it is.
    fn set_ui_scale(&mut self, scale: f32) {
        let _ = scale;
    }

    /// Returns the current tracked width in pixels.
    fn width(&self) -> u32;

    /// Returns the current tracked height in pixels.
    fn height(&self) -> u32;

    /// Returns `self` as `&mut dyn Any` for downcasting to a concrete
    /// renderer type (e.g. `SoftbufferRenderer`).
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;

    /// Returns mutable access to the camera for pan/zoom control.
    ///
    /// Implementations that have a camera should return it; implementations
    /// without a camera can return a dummy or panic. Callers should prefer
    /// this over downcasting to a concrete renderer type.
    fn camera_mut(&mut self) -> &mut Camera;

    /// Returns the renderer's assets, for loading sprites, the font and the
    /// site overlay into it. The GPU renderer rebuilds its atlas after this,
    /// so only call it to change them: read through [`Self::assets`].
    #[cfg(feature = "graphics")]
    fn assets_mut(&mut self) -> &mut frame::RenderAssets;

    /// The renderer's assets, read-only (measuring text against the font,
    /// for example). Never marks anything to rebuild.
    #[cfg(feature = "graphics")]
    fn assets(&self) -> &frame::RenderAssets;
}

/// Generate debug overlay text for the given snapshot and camera.
///
/// Returns a string with four lines:
/// - `tick {tick_count}`
/// - `pos {x},{y}` (or `pos -` when player_position is None)
/// - `zoom {zoom:.1} cam {cam_x:.1},{cam_y:.1}`
/// - `visible {n}` where n is the number of entities whose tile position
///   falls inside `camera.view_rect()` (edges included)
pub fn debug_overlay_text(snapshot: &RenderSnapshot, camera: &Camera) -> String {
    let view_rect = camera.view_rect();
    let (min_x, min_y, max_x, max_y) = view_rect;

    // Line 1: tick count
    let line1 = format!("tick {}", snapshot.tick_count);

    // Line 2: player position
    let line2 = match snapshot.player_position {
        Some((x, y)) => format!("pos {},{}", x, y),
        None => "pos -".to_string(),
    };

    // Line 3: camera zoom and position
    let (cam_x, cam_y) = camera.position();
    let line3 = format!("zoom {:.1} cam {:.1},{:.1}", camera.zoom(), cam_x, cam_y);

    // Line 4: visible entity count
    let visible_count = snapshot
        .entities
        .iter()
        .filter(|e| {
            let (ex, ey) = e.position;
            let ex_f = ex as f32;
            let ey_f = ey as f32;
            ex_f >= min_x && ex_f <= max_x && ey_f >= min_y && ey_f <= max_y
        })
        .count();
    let line4 = format!("visible {}", visible_count);

    // Lines 5+: crew debug info
    let mut crew_lines: Vec<String> = Vec::new();
    for crew in &snapshot.crew {
        let line = format!(
            "crew#{} {} -> {} ({} steps)",
            crew.id,
            crew.role,
            crew.phase,
            crew.path.len()
        );
        crew_lines.push(line);
    }

    let mut result = format!("{}\n{}\n{}\n{}", line1, line2, line3, line4);
    for line in crew_lines {
        result.push_str(&format!("\n{}", line));
    }

    // Power: one line per network that has at least one machine.
    let networks_with_machines: Vec<_> = snapshot
        .power
        .networks
        .iter()
        .filter(|net| net.machines >= 1)
        .collect();
    if networks_with_machines.is_empty() {
        result.push_str("\nPower: no machines");
    } else {
        for net in networks_with_machines {
            result.push_str(&format!(
                "\nPower: {}/{} ({} of {} machines powered)",
                net.supply, net.demand, net.powered_machines, net.machines
            ));
            if net.storage > 0 {
                result.push_str(&format!(", stored {}/{}", net.stored, net.storage));
            }
        }
    }

    // F3: the faced construction site, if any.
    if let Some((label, progress)) = &snapshot.faced_site {
        use crate::game::construction::SITE_WORK;
        result.push_str(&format!("\nSite: {label} {progress}/{SITE_WORK}"));
    }

    // F3: atmosphere read-out for the player's tile and the faced tile.
    if let Some((px, py)) = snapshot.player_position {
        let here = air_readout(snapshot, px as u16, py as u16);
        let ahead = snapshot
            .player_facing
            .and_then(|(dx, dy)| {
                let tx = px as i32 + dx as i32;
                let ty = py as i32 + dy as i32;
                if tx < 0 || ty < 0 {
                    return None;
                }
                let (tx, ty) = (tx as u16, ty as u16);
                if tx >= snapshot.width as u16 || ty >= snapshot.height as u16 {
                    return None;
                }
                Some((tx, ty))
            })
            .map(|(tx, ty)| air_readout(snapshot, tx, ty))
            .unwrap_or_else(|| "–".to_string());
        result.push_str(&format!("\nAir: here {here} | ahead {ahead}"));
        if let Some((o2, co2)) = snapshot.atmos.breath_pa {
            let (o2, co2) = (o2 as f32 / 1000.0, co2 as f32 / 1000.0);
            result.push_str(&format!("\nBreath: O2 {o2:.1} kPa, CO2 {co2:.2} kPa"));
        }
    }
    result
}

/// Format the atmosphere read-out for a single tile.
///
/// - A tile that holds air with pressure shows `"<pressure> kPa <temperature> °C"`.
/// - A tile that can hold air but is empty, or a Space tile, shows `"vacuum"`.
/// - A tile that cannot hold air (wall, closed door, sealed airlock) shows `"sealed"`.
fn air_readout(snapshot: &RenderSnapshot, x: u16, y: u16) -> String {
    use crate::render::atmos_colors::tile_holds_air;

    let idx = (y as usize) * (snapshot.width as usize) + (x as usize);
    let kind = snapshot.tiles.get(idx).copied().unwrap_or(TileKind::Floor);
    let state = snapshot.tile_states.get(idx).and_then(|s| *s);

    if tile_holds_air(kind, state) {
        let pressure_pa = snapshot.atmos.pressure_pa.get(idx).copied().unwrap_or(0);
        if pressure_pa == 0 {
            return "vacuum".to_string();
        }
        let temperature_ck = snapshot.atmos.temperature_ck.get(idx).copied().unwrap_or(0);
        let pressure_kpa = pressure_pa as f32 / 1000.0;
        let temp_c = temperature_ck as f32 / 100.0 - 273.15;
        format!("{pressure_kpa:.1} kPa {temp_c:.1} °C")
    } else if kind == TileKind::Space {
        "vacuum".to_string()
    } else {
        "sealed".to_string()
    }
}

#[cfg(test)]
mod tests;
