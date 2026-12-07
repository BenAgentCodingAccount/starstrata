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
mod atlas;

#[cfg(feature = "graphics")]
mod glyph_cache;

#[cfg(feature = "graphics")]
pub mod softbuffer_renderer;

#[cfg(feature = "graphics")]
pub mod framebuffer;

#[cfg(feature = "graphics")]
pub mod font_renderer;

#[cfg(feature = "graphics")]
pub mod sprite_loader;

#[cfg(feature = "graphics")]
pub mod heading_images;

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
        }
    }

    // F3: the faced construction site, if any.
    if let Some((label, progress)) = &snapshot.faced_site {
        result.push_str(&format!("\nSite: {} {}/20", label, progress));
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
mod tests {
    use super::*;
    use crate::game::heading::Heading;
    use crate::game::power::NetworkPower;
    use crate::render::atmos_colors::AtmosOverlayMode;
    use crate::render::graphics::camera::Camera;
    use crate::render::snapshot::{AtmosView, PowerView, RenderEntity, RenderSnapshot};

    fn make_snapshot(
        tick_count: u64,
        player_pos: Option<(u32, u32)>,
        entities: Vec<RenderEntity>,
    ) -> RenderSnapshot {
        RenderSnapshot {
            headings: Vec::new(),
            tiles: vec![],
            width: 180,
            height: 180,
            player_position: player_pos,
            player_facing: None,
            tick_count,
            debug_text: String::new(),
            entities,
            ui: Vec::new(),
            tile_states: vec![],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![],
            power: PowerView::default(),
            atmos: AtmosView::default(),
            atmos_overlay: AtmosOverlayMode::default(),
            light: vec![],
            lighting_enabled: true,
            grids: Default::default(),
            sites: vec![],
            site_menu: vec![],
            faced_site: None,
            player_action: None,
            level: 0,
            ladders: Default::default(),
            below: Vec::new(),
            depth: 0,
            see_depth: Vec::new(),
        }
    }

    fn make_entity(x: u32, y: u32) -> RenderEntity {
        RenderEntity {
            sprite: 0,
            position: (x, y),
            layer: 0,
            tint: (255, 255, 255, 255),
            heading: Heading::S,
        }
    }

    #[test]
    fn debug_overlay_text_all_lines() {
        let snapshot = make_snapshot(
            1234,
            Some((50, 60)),
            vec![
                make_entity(10, 10),
                make_entity(50, 50),
                make_entity(500, 500), // outside view (-400..400, -300..300)
            ],
        );
        let camera = Camera::new(800, 600);
        // Default camera at (0,0) with zoom 1.0 views tiles -400..400, -300..300
        // Entities at (10,10) and (50,50) are visible, (500,500) is not
        let text = debug_overlay_text(&snapshot, &camera);
        assert!(text.contains("tick 1234"));
        assert!(text.contains("pos 50,60"));
        assert!(text.contains("zoom 1.0 cam 0.0,0.0"));
        assert!(text.contains("visible 2"));
    }

    #[test]
    fn debug_overlay_text_no_player() {
        let snapshot = make_snapshot(0, None, vec![]);
        let camera = Camera::new(800, 600);
        let text = debug_overlay_text(&snapshot, &camera);
        assert!(text.contains("pos -"));
    }

    #[test]
    fn debug_overlay_text_visible_count_edges() {
        // Camera at (0,0) zoom 1.0 views tiles -400..400, -300..300
        let camera = Camera::new(800, 600);

        // Entity at origin (0, 0) - should be visible
        let mut snapshot = make_snapshot(0, None, vec![make_entity(0, 0)]);
        let text = debug_overlay_text(&snapshot, &camera);
        assert!(text.contains("visible 1"));

        // Entity exactly at max edge (400, 300)
        snapshot = make_snapshot(0, None, vec![make_entity(400, 300)]);
        let text = debug_overlay_text(&snapshot, &camera);
        assert!(text.contains("visible 1"));

        // Entity just outside max edge (401, 301)
        snapshot = make_snapshot(0, None, vec![make_entity(401, 301)]);
        let text = debug_overlay_text(&snapshot, &camera);
        assert!(text.contains("visible 0"));

        // Entity just outside min edge (-401, -301) - use positive outside edge
        snapshot = make_snapshot(0, None, vec![make_entity(401, 0)]);
        let text = debug_overlay_text(&snapshot, &camera);
        assert!(text.contains("visible 0"));
    }

    #[test]
    fn debug_overlay_text_crew_lines() {
        // Test that debug_overlay_text includes crew lines with correct format
        let snapshot = RenderSnapshot {
            headings: Vec::new(),
            tiles: vec![],
            width: 800,
            height: 600,
            player_position: Some((100, 100)),
            player_facing: None,
            tick_count: 100,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![
                // Sorted by id (ascending) as crew_debug() does
                crate::render::snapshot::CrewDebug {
                    id: 7,
                    role: "quartermaster",
                    phase: "home",
                    position: (60, 60),
                    path: vec![],
                },
                crate::render::snapshot::CrewDebug {
                    id: 42,
                    role: "engineer",
                    phase: "work",
                    position: (50, 50),
                    path: vec![(51, 50), (52, 50)],
                },
            ],
            power: PowerView::default(),
            atmos: AtmosView::default(),
            atmos_overlay: AtmosOverlayMode::default(),
            light: vec![],
            lighting_enabled: true,
            grids: Default::default(),
            sites: vec![],
            site_menu: vec![],
            faced_site: None,
            player_action: None,
            level: 0,
            ladders: Default::default(),
            below: Vec::new(),
            depth: 0,
            see_depth: Vec::new(),
        };
        let camera = Camera::new(800, 600);
        let text = debug_overlay_text(&snapshot, &camera);

        // Should have the 4 base lines, 2 crew lines, the power line, and
        // the air line (player at (100, 100) on an empty map reads vacuum).
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines.len(),
            8,
            "Should have 4 base + 2 crew + 1 power + 1 air lines"
        );
        assert!(
            text.contains("Air: here vacuum | ahead –"),
            "air line should report vacuum with no facing: {text}"
        );

        // Crew lines come right after the base lines, sorted by id.
        assert!(lines[4].contains("crew#7 quartermaster -> home (0 steps)"));
        assert!(lines[5].contains("crew#42 engineer -> work (2 steps)"));

        // Power line is last.
        assert_eq!(lines[6], "Power: no machines");
        assert_eq!(lines[7], "Air: here vacuum | ahead –");

        // Format check: "crew#<id> <role> -> <phase> (<n> steps)"
        assert!(text.contains("->"));
    }

    #[test]
    fn debug_overlay_text_power_line() {
        let snapshot = RenderSnapshot {
            headings: Vec::new(),
            tiles: vec![],
            width: 180,
            height: 180,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![],
            power: PowerView {
                unpowered_machines: vec![(111, 76)],
                networks: vec![NetworkPower {
                    supply: 20,
                    demand: 24,
                    machines: 3,
                    powered_machines: 2,
                }],
            },
            atmos: AtmosView::default(),
            atmos_overlay: AtmosOverlayMode::default(),
            light: vec![],
            lighting_enabled: true,
            grids: Default::default(),
            sites: vec![],
            site_menu: vec![],
            faced_site: None,
            player_action: None,
            level: 0,
            ladders: Default::default(),
            below: Vec::new(),
            depth: 0,
            see_depth: Vec::new(),
        };
        let camera = Camera::new(800, 600);
        let text = debug_overlay_text(&snapshot, &camera);
        assert!(
            text.contains("Power: 20/24 (2 of 3 machines powered)"),
            "F3 should show the supply/demand and powered machines: {text}"
        );
    }

    #[test]
    fn debug_overlay_text_power_no_machines() {
        let snapshot = RenderSnapshot {
            headings: Vec::new(),
            tiles: vec![],
            width: 180,
            height: 180,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![],
            power: PowerView::default(),
            atmos: AtmosView::default(),
            atmos_overlay: AtmosOverlayMode::default(),
            light: vec![],
            lighting_enabled: true,
            grids: Default::default(),
            sites: vec![],
            site_menu: vec![],
            faced_site: None,
            player_action: None,
            level: 0,
            ladders: Default::default(),
            below: Vec::new(),
            depth: 0,
            see_depth: Vec::new(),
        };
        let camera = Camera::new(800, 600);
        let text = debug_overlay_text(&snapshot, &camera);
        assert!(text.contains("Power: no machines"));
    }

    #[test]
    fn debug_overlay_text_air_line() {
        // Two floor tiles with air; player at (0, 0) facing right, so the
        // faced tile is (1, 0).
        let snapshot = RenderSnapshot {
            headings: Vec::new(),
            tiles: vec![TileKind::Floor, TileKind::Floor],
            width: 2,
            height: 1,
            player_position: Some((0, 0)),
            player_facing: Some((1, 0)),
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![None, None],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![],
            power: PowerView::default(),
            atmos: AtmosView {
                pressure_pa: vec![101_325, 98_000],
                temperature_ck: vec![29_315, 29_215],
            },
            atmos_overlay: AtmosOverlayMode::default(),
            light: vec![],
            lighting_enabled: true,
            grids: Default::default(),
            sites: vec![],
            site_menu: vec![],
            faced_site: None,
            player_action: None,
            level: 0,
            ladders: Default::default(),
            below: Vec::new(),
            depth: 0,
            see_depth: Vec::new(),
        };
        let camera = Camera::new(800, 600);
        let text = debug_overlay_text(&snapshot, &camera);
        assert!(
            text.contains("Air: here 101.3 kPa 20.0 °C | ahead 98.0 kPa 19.0 °C"),
            "text was:\n{text}"
        );
    }

    #[test]
    fn debug_overlay_text_air_line_vacuum_and_sealed() {
        // Player at (0,0) on Space (vacuum), facing a Wall (sealed).
        let snapshot = RenderSnapshot {
            headings: Vec::new(),
            tiles: vec![TileKind::Space, TileKind::Wall],
            width: 2,
            height: 1,
            player_position: Some((0, 0)),
            player_facing: Some((1, 0)),
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![None, None],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![],
            power: PowerView::default(),
            atmos: AtmosView {
                pressure_pa: vec![0, 0],
                temperature_ck: vec![0, 0],
            },
            atmos_overlay: AtmosOverlayMode::default(),
            light: vec![],
            lighting_enabled: true,
            grids: Default::default(),
            sites: vec![],
            site_menu: vec![],
            faced_site: None,
            player_action: None,
            level: 0,
            ladders: Default::default(),
            below: Vec::new(),
            depth: 0,
            see_depth: Vec::new(),
        };
        let camera = Camera::new(800, 600);
        let text = debug_overlay_text(&snapshot, &camera);
        assert!(
            text.contains("Air: here vacuum | ahead sealed"),
            "text was:\n{text}"
        );
    }

    #[test]
    fn debug_overlay_text_air_line_no_player() {
        let snapshot = RenderSnapshot {
            headings: Vec::new(),
            tiles: vec![],
            width: 180,
            height: 180,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![],
            power: PowerView::default(),
            atmos: AtmosView::default(),
            atmos_overlay: AtmosOverlayMode::default(),
            light: vec![],
            lighting_enabled: true,
            grids: Default::default(),
            sites: vec![],
            site_menu: vec![],
            faced_site: None,
            player_action: None,
            level: 0,
            ladders: Default::default(),
            below: Vec::new(),
            depth: 0,
            see_depth: Vec::new(),
        };
        let camera = Camera::new(800, 600);
        let text = debug_overlay_text(&snapshot, &camera);
        assert!(!text.contains("Air:"));
    }

    #[test]
    fn debug_overlay_text_f3_site_line() {
        let snapshot = RenderSnapshot {
            headings: Vec::new(),
            tiles: vec![],
            width: 180,
            height: 180,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![],
            power: PowerView::default(),
            atmos: AtmosView::default(),
            atmos_overlay: AtmosOverlayMode::default(),
            light: vec![],
            lighting_enabled: true,
            grids: Default::default(),
            sites: vec![],
            site_menu: vec![],
            faced_site: Some(("Wall".to_string(), 12)),
            player_action: None,
            level: 0,
            ladders: Default::default(),
            below: Vec::new(),
            depth: 0,
            see_depth: Vec::new(),
        };
        let camera = Camera::new(800, 600);
        let text = debug_overlay_text(&snapshot, &camera);
        assert!(text.contains("Site: Wall 12/20"));
    }

    #[test]
    fn debug_overlay_text_f3_no_site_line_when_no_faced_site() {
        let snapshot = RenderSnapshot {
            headings: Vec::new(),
            tiles: vec![],
            width: 180,
            height: 180,
            player_position: None,
            player_facing: None,
            tick_count: 0,
            debug_text: String::new(),
            entities: vec![],
            ui: Vec::new(),
            tile_states: vec![],
            inventory: vec![],
            ground_items: vec![],
            crew: vec![],
            power: PowerView::default(),
            atmos: AtmosView::default(),
            atmos_overlay: AtmosOverlayMode::default(),
            light: vec![],
            lighting_enabled: true,
            grids: Default::default(),
            sites: vec![],
            site_menu: vec![],
            faced_site: None,
            player_action: None,
            level: 0,
            ladders: Default::default(),
            below: Vec::new(),
            depth: 0,
            see_depth: Vec::new(),
        };
        let camera = Camera::new(800, 600);
        let text = debug_overlay_text(&snapshot, &camera);
        assert!(!text.contains("Site:"));
    }
}
