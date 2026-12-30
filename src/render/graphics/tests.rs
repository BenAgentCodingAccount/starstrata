//! Unit tests for the graphics renderer.

use super::*;
use crate::game::heading::Heading;
use crate::game::power::NetworkPower;
use crate::render::atmos_colors::AtmosOverlayMode;
use crate::render::graphics::camera::Camera;
use crate::render::snapshot::{AtmosView, PowerView, RenderEntity, RenderSnapshot, SpriteLayers};

fn make_snapshot(
    tick_count: u64,
    player_pos: Option<(u32, u32)>,
    entities: Vec<RenderEntity>,
) -> RenderSnapshot {
    RenderSnapshot {
        headings: Vec::new().into(),
        tiles: vec![].into(),
        width: 180,
        height: 180,
        player_position: player_pos,
        player_facing: None,
        tick_count,
        debug_text: String::new(),
        entities: entities.into(),
        ui: Vec::new(),
        tile_states: vec![].into(),
        inventory: vec![],
        ground_items: vec![],
        crew: vec![].into(),
        power: PowerView::default(),
        atmos: AtmosView::default(),
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![].into(),
        light_hue: Vec::new().into(),
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        vision: Default::default(),
        level: 0,
        ladders: Default::default(),
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
    }
}

fn make_entity(x: u32, y: u32) -> RenderEntity {
    RenderEntity {
        spot: Default::default(),
        lying: None,
        sprite: 0,
        glyph: '?',
        position: (x, y),
        layer: 0,
        tint: (255, 255, 255, 255),
        heading: Heading::S,
        footprint: (1, 1),
        layers: SpriteLayers::NONE,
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
        headings: Vec::new().into(),
        tiles: vec![].into(),
        width: 800,
        height: 600,
        player_position: Some((100, 100)),
        player_facing: None,
        tick_count: 100,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![].into(),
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
        ]
        .into(),
        power: PowerView::default(),
        atmos: AtmosView::default(),
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![].into(),
        light_hue: Vec::new().into(),
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        vision: Default::default(),
        level: 0,
        ladders: Default::default(),
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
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
        headings: Vec::new().into(),
        tiles: vec![].into(),
        width: 180,
        height: 180,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![].into(),
        inventory: vec![],
        ground_items: vec![],
        crew: vec![].into(),
        power: PowerView {
            unpowered_machines: vec![(111, 76)],
            networks: vec![NetworkPower {
                supply: 20,
                demand: 24,
                machines: 3,
                powered_machines: 2,
                ..NetworkPower::default()
            }],
            ..PowerView::default()
        },
        atmos: AtmosView::default(),
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![].into(),
        light_hue: Vec::new().into(),
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        vision: Default::default(),
        level: 0,
        ladders: Default::default(),
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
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
        headings: Vec::new().into(),
        tiles: vec![].into(),
        width: 180,
        height: 180,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![].into(),
        inventory: vec![],
        ground_items: vec![],
        crew: vec![].into(),
        power: PowerView::default(),
        atmos: AtmosView::default(),
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![].into(),
        light_hue: Vec::new().into(),
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        vision: Default::default(),
        level: 0,
        ladders: Default::default(),
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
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
        headings: Vec::new().into(),
        tiles: vec![TileKind::Floor, TileKind::Floor].into(),
        width: 2,
        height: 1,
        player_position: Some((0, 0)),
        player_facing: Some((1, 0)),
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![None, None].into(),
        inventory: vec![],
        ground_items: vec![],
        crew: vec![].into(),
        power: PowerView::default(),
        atmos: AtmosView {
            pressure_pa: vec![101_325, 98_000].into(),
            temperature_ck: vec![29_315, 29_215].into(),
            ..AtmosView::default()
        },
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![].into(),
        light_hue: Vec::new().into(),
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        vision: Default::default(),
        level: 0,
        ladders: Default::default(),
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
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
        headings: Vec::new().into(),
        tiles: vec![TileKind::Space, TileKind::Wall].into(),
        width: 2,
        height: 1,
        player_position: Some((0, 0)),
        player_facing: Some((1, 0)),
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![None, None].into(),
        inventory: vec![],
        ground_items: vec![],
        crew: vec![].into(),
        power: PowerView::default(),
        atmos: AtmosView {
            pressure_pa: vec![0, 0].into(),
            temperature_ck: vec![0, 0].into(),
            ..AtmosView::default()
        },
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![].into(),
        light_hue: Vec::new().into(),
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        vision: Default::default(),
        level: 0,
        ladders: Default::default(),
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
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
        headings: Vec::new().into(),
        tiles: vec![].into(),
        width: 180,
        height: 180,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![].into(),
        inventory: vec![],
        ground_items: vec![],
        crew: vec![].into(),
        power: PowerView::default(),
        atmos: AtmosView::default(),
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![].into(),
        light_hue: Vec::new().into(),
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        vision: Default::default(),
        level: 0,
        ladders: Default::default(),
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
    };
    let camera = Camera::new(800, 600);
    let text = debug_overlay_text(&snapshot, &camera);
    assert!(!text.contains("Air:"));
}

#[test]
fn debug_overlay_text_f3_site_line() {
    let snapshot = RenderSnapshot {
        headings: Vec::new().into(),
        tiles: vec![].into(),
        width: 180,
        height: 180,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![].into(),
        inventory: vec![],
        ground_items: vec![],
        crew: vec![].into(),
        power: PowerView::default(),
        atmos: AtmosView::default(),
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![].into(),
        light_hue: Vec::new().into(),
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: Some(("Wall".to_string(), 12)),
        player_action: None,
        vision: Default::default(),
        level: 0,
        ladders: Default::default(),
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
    };
    let camera = Camera::new(800, 600);
    let text = debug_overlay_text(&snapshot, &camera);
    assert!(text.contains("Site: Wall 12/40"));
}

#[test]
fn debug_overlay_text_f3_no_site_line_when_no_faced_site() {
    let snapshot = RenderSnapshot {
        headings: Vec::new().into(),
        tiles: vec![].into(),
        width: 180,
        height: 180,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: vec![].into(),
        ui: Vec::new(),
        tile_states: vec![].into(),
        inventory: vec![],
        ground_items: vec![],
        crew: vec![].into(),
        power: PowerView::default(),
        atmos: AtmosView::default(),
        atmos_overlay: AtmosOverlayMode::default(),
        light: vec![].into(),
        light_hue: Vec::new().into(),
        lighting_enabled: true,
        grids: Default::default(),
        sites: vec![],
        site_menu: vec![],
        faced_site: None,
        player_action: None,
        vision: Default::default(),
        level: 0,
        ladders: Default::default(),
        below: Vec::new().into(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid: Default::default(),
        coats: Vec::new().into(),
        shapes: Vec::new().into(),
        paint: Vec::new().into(),
        ghosts: Vec::new(),
        marks: Vec::new(),
        screens: Default::default(),
        shots: Vec::new(),
    };
    let camera = Camera::new(800, 600);
    let text = debug_overlay_text(&snapshot, &camera);
    assert!(!text.contains("Site:"));
}
