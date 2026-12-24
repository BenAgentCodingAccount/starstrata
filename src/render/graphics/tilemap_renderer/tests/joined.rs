//! Tests of tiles that join their neighbours, and of the edges of roofs.

use super::*;

/// The renderer with the real pictures.
fn real() -> TilemapRenderer {
    let mut renderer = TilemapRenderer::new();
    let sprites = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/sprites");
    renderer.load_tile_sprites(&sprites, Defs::builtin());
    renderer
}

/// A snapshot from rows of characters: `.` floor, `#` wall, `W` window,
/// `D` door, `r` rock, `v` a vein in it.
fn room(rows: &[&str]) -> RenderSnapshot {
    let tiles: Vec<TileKind> = rows
        .iter()
        .flat_map(|row| row.chars())
        .map(|c| match c {
            '#' => TileKind::Wall,
            'W' => TileKind::Window,
            'D' => TileKind::Door,
            'r' => TileKind::AsteroidRock,
            'v' => TileKind::RareOreVein,
            _ => TileKind::Floor,
        })
        .collect();
    tiles_snapshot(&tiles, rows[0].len() as u32, rows.len() as u32)
}

fn source(renderer: &TilemapRenderer, snap: &RenderSnapshot, at: (u32, u32), t: u8) -> TileSource {
    let none = HashSet::new();
    renderer.tile_look_turned(snap, at.0, at.1, &none, t).source
}

fn joined(visual: TileVisual, mask: u8) -> TileSource {
    TileSource::Sprite(SpriteSlot::Joined(visual, mask))
}

#[test]
fn a_wall_runs_on_into_windows_and_doors_but_not_rock() {
    let renderer = real();
    let snap = room(&["#W#D", "#..r", "#.vr"]);
    let at = |x, y| source(&renderer, &snap, (x, y), 0);
    assert_eq!(at(0, 0), joined(TileVisual::Wall, 6), "a corner");
    assert_eq!(at(1, 0), joined(TileVisual::Window, 10));
    assert_eq!(at(3, 0), joined(TileVisual::DoorClosed, 8), "not rock");
    assert_eq!(at(3, 1), joined(TileVisual::AsteroidRock, 4), "not a door");
    assert_eq!(at(2, 2), joined(TileVisual::RareOreVein, 2));
    // Docked a quarter turn round, the wall's sides turn with it.
    let turned = source(&renderer, &snap, (0, 0), 1);
    assert_eq!(turned, joined(TileVisual::Wall, 12));
}

#[test]
fn a_visual_without_joined_images_draws_its_one_picture() {
    let mut renderer = TilemapRenderer::new();
    renderer.set_tile_sprite(TileVisual::Wall, red_sprite());
    let one = TileSource::Sprite(SpriteSlot::Tile(TileVisual::Wall, Heading::S));
    assert_eq!(source(&renderer, &room(&["##"]), (0, 0), 0), one);
}

#[test]
fn a_roof_shows_windows_and_doors_at_its_edge_only() {
    let renderer = real();
    let mut snap = room(&["#W#D#", "#...#", "##W##", "#...#", "#####"]);
    snap.roofs = vec![true; 25].into();
    let at = |x, y| source(&renderer, &snap, (x, y), 0);
    assert_eq!(at(1, 0), joined(TileVisual::RoofWindow, 14));
    assert_eq!(at(3, 0), joined(TileVisual::RoofDoor, 14));
    assert_eq!(at(0, 0), joined(TileVisual::Roof, 6));
    assert_eq!(at(2, 1), joined(TileVisual::Roof, 15));
    assert_eq!(at(2, 2), joined(TileVisual::Roof, 15), "a window inside");
    assert!(renderer.blocks_light(&snap, 6), "no wall shows through");
}

#[test]
fn what_runs_north_and_south_stands_upright() {
    for mask in [1, 4, 5, 7, 13, 3, 6, 9, 12] {
        assert!(runs_upright(mask), "{mask}");
    }
    for mask in [0, 2, 8, 10, 11, 14, 15] {
        assert!(!runs_upright(mask), "{mask}");
    }
}
