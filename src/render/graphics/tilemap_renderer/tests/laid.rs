//! Tests of the laid (subfloor) layer: how cables join, which variant
//! file each mask loads, and when a cable is drawn over the subfloor or
//! hidden under a plate.

use super::*;

/// A snapshot from rows of characters: `.` floor, `M` machine, `c` a
/// floor with a cable under it, `s` bare subfloor with a cable on it. The
/// layer is built as the game builds it ([`LaidView::of`]).
fn laid_snapshot(rows: &[&str]) -> RenderSnapshot {
    use crate::game::world::{SubfloorKind, TileMap};
    let (w, h) = (rows[0].len() as u16, rows.len() as u16);
    let mut map = TileMap::new(w, h);
    for (y, row) in rows.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            let (x, y) = (x as u16, y as u16);
            match c {
                'M' => map.set_tile(x, y, TileKind::Machine).unwrap(),
                'c' => map.lay(x, y, SubfloorKind::Cable).unwrap(),
                's' => {
                    map.set_tile(x, y, TileKind::Subfloor).unwrap();
                    map.lay(x, y, SubfloorKind::Cable).unwrap();
                }
                _ => {}
            }
        }
    }
    let mut snap = tiles_snapshot(map.cells().0, u32::from(w), u32::from(h));
    snap.laid = LaidView::of(&map, std::iter::empty());
    snap
}

/// The mask of the cable at `(x, y)`, joining what `subfloor.ron` says.
fn cable_at(snap: &RenderSnapshot, x: u32, y: u32) -> u8 {
    let joins = &Defs::builtin().subfloor(SubfloorKind::Cable).joins;
    laid_mask(snap, SubfloorKind::Cable, joins, x, y)
}

#[test]
fn cable_mask_isolated_cable_is_zero() {
    assert_eq!(cable_at(&laid_snapshot(&["c"]), 0, 0), 0);
}

#[test]
fn cable_mask_straights_corners_tees_and_crosses() {
    assert_eq!(cable_at(&laid_snapshot(&[".ccc."]), 2, 0), 10, "E+W");
    assert_eq!(
        cable_at(&laid_snapshot(&[".", "c", "c", "c", "."]), 0, 2),
        5
    );
    assert_eq!(cable_at(&laid_snapshot(&["cc", "c."]), 0, 0), 6, "E+S");
    assert_eq!(cable_at(&laid_snapshot(&["...", "ccc", ".c."]), 1, 1), 14);
    assert_eq!(cable_at(&laid_snapshot(&[".c.", "ccc", ".c."]), 1, 1), 15);
}

#[test]
fn cable_mask_runs_into_a_machine() {
    let snap = laid_snapshot(&[".M.", ".cc", "..."]);
    assert_eq!(cable_at(&snap, 1, 1), 3, "machine N, cable E");
}

#[test]
fn cable_mask_diagonals_and_the_edge_do_not_count() {
    assert_eq!(cable_at(&laid_snapshot(&["c..", ".c.", "..c"]), 1, 1), 0);
    assert_eq!(
        cable_at(&laid_snapshot(&["cc"]), 0, 0),
        2,
        "no W past the edge"
    );
}

/// A bare cable still joins the run going on under the floor plate.
#[test]
fn cable_mask_joins_a_cable_hidden_under_a_plate() {
    let snap = laid_snapshot(&["csc"]);
    assert_eq!(cable_at(&snap, 1, 0), 10);
}

#[test]
fn cable_mask_on_demo_snapshot() {
    let engine = GameEngine::new_demo_scene();
    let snap = build_snapshot(&engine);
    assert_eq!(cable_at(&snap, 73, 94), 5);
    assert_eq!(cable_at(&snap, 73, 96), 7);
    assert_eq!(cable_at(&snap, 73, 101), 3);
    assert_eq!(cable_at(&snap, 87, 101), 9);
}

#[test]
fn mask_file_names() {
    assert_eq!(mask_file_name("cable", 0), "cable_none.png");
    assert_eq!(mask_file_name("cable", 5), "cable_ns.png");
    assert_eq!(mask_file_name("cable", 10), "cable_ew.png");
    assert_eq!(mask_file_name("pipe", 15), "pipe_nesw.png");
    let names: Vec<String> = (0..16).map(|m| mask_file_name("cable", m)).collect();
    let uniq: std::collections::HashSet<_> = names.iter().collect();
    assert_eq!(uniq.len(), 16, "all 16 variant names must differ");
}

/// A renderer with a red `cable_ns` (mask 5) and the camera on the middle
/// of a 1x3 column; returns the colour at that middle tile's centre.
fn middle_of_column(snap: &RenderSnapshot) -> Option<Color> {
    let mut renderer = TilemapRenderer::new();
    renderer.laid[SubfloorKind::Cable as usize]
        .sprites
        .set(5, red_sprite());
    renderer.laid[SubfloorKind::Cable as usize].joins =
        Defs::builtin().subfloor(SubfloorKind::Cable).joins.clone();
    let mut camera = Camera::new(32, 64);
    camera.set_position(0.0, 1.0);
    camera.set_zoom(16.0);
    let mut fb = FrameBuffer::new(32, 64).unwrap();
    renderer.draw(snap, &camera, &mut fb).unwrap();
    // Tile (0,1) centre is at screen (24, 40) with this camera.
    fb.pixel(24, 40)
}

#[test]
fn a_cable_on_bare_subfloor_is_drawn_over_it() {
    let snap = laid_snapshot(&["c", "s", "c"]);
    assert_eq!(middle_of_column(&snap), Some(RED));
}

/// Under a floor plate a cable is hidden, until the subfloor view is on.
#[test]
fn a_cable_under_a_floor_shows_only_in_the_subfloor_view() {
    let mut snap = laid_snapshot(&["c", "c", "c"]);
    let floor = middle_of_column(&snap);
    assert_ne!(floor, Some(RED), "hidden under the plate");
    snap.laid.show_all = true;
    assert_eq!(middle_of_column(&snap), Some(RED), "the subfloor view");
}

/// A cable under a construction site shows: the plate is being worked.
#[test]
fn a_cable_under_a_site_shows() {
    use crate::game::world::TileMap;
    let mut map = TileMap::new(1, 3);
    for y in 0..3 {
        map.lay(0, y, SubfloorKind::Cable).unwrap();
    }
    let mut snap = tiles_snapshot(map.cells().0, 1, 3);
    snap.laid = LaidView::of(&map, [(0, 1)].into_iter());
    assert_eq!(middle_of_column(&snap), Some(RED));
}

#[test]
fn load_tile_sprites_without_a_cable_folder_no_extra_warnings() {
    let dir = tempdir().unwrap();
    write_required_tile_sprites(dir.path());
    // No subfloor/cable/ folder: no extra warnings.
    let mut renderer = TilemapRenderer::new();
    let warnings = renderer.load_tile_sprites(dir.path(), Defs::builtin());
    assert!(
        warnings.is_empty(),
        "missing cable/ folder must not warn: {warnings:?}"
    );
}

#[test]
fn load_tile_sprites_cable_folder_only_ew_fifteen_warnings() {
    let dir = tempdir().unwrap();
    write_required_tile_sprites(dir.path());
    let cable_dir = dir.path().join("subfloor/cable");
    std::fs::create_dir_all(&cable_dir).unwrap();
    write_test_sprite(&cable_dir, "cable_ew.png");
    let mut renderer = TilemapRenderer::new();
    let warnings = renderer.load_tile_sprites(dir.path(), Defs::builtin());
    assert_eq!(
        warnings.len(),
        15,
        "15 missing variant warnings: {warnings:?}"
    );
    assert!(
        renderer.laid_sprite(SubfloorKind::Cable, 10).is_some(),
        "mask E+W (cable_ew.png) should be loaded"
    );
    assert_eq!(
        renderer.laid[SubfloorKind::Cable as usize].joins,
        vec![
            TileKind::Machine,
            TileKind::Lamp,
            TileKind::CableRiser,
            TileKind::GasPump,
            TileKind::GasFilter,
            TileKind::AirVent,
            TileKind::AirIntake,
            TileKind::AirSupply
        ],
        "what a cable runs into comes from subfloor.ron"
    );
}
