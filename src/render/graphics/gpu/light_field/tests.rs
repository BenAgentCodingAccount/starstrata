use super::*;
use crate::game::world::TileKind;
use crate::game::GameEngine;
use crate::render::lighting::MAX_LEVEL;
use crate::render::snapshot::build_snapshot;

/// A one-level layer from rows of `.` (floor) and `#` (wall), with
/// `light` levels row-major.
fn layer(rows: &[&str], light: &[u8]) -> RenderSnapshot {
    let mut s = build_snapshot(&GameEngine::new_demo_scene());
    s.width = rows[0].len() as u32;
    s.height = rows.len() as u32;
    s.tiles = rows
        .iter()
        .flat_map(|r| r.chars())
        .map(|c| {
            if c == '#' {
                TileKind::Wall
            } else {
                TileKind::Floor
            }
        })
        .collect();
    s.tile_states = vec![None; s.tiles.len()].into();
    s.light = light.to_vec().into();
    s.depth = 0;
    s.lighting_enabled = true;
    s.below.clear();
    s
}

fn walls(layer: &RenderSnapshot, idx: usize) -> bool {
    layer.tiles[idx] == TileKind::Wall
}

fn one(layer: &RenderSnapshot) -> (LightAtlas, LightRegion) {
    let (atlas, regions) = LightAtlas::build(&[layer], walls);
    (atlas, regions[0].unwrap())
}

fn level(m: f32) -> f32 {
    m * 255.0
}

#[test]
fn a_tile_centre_reads_its_own_light() {
    let l = layer(&["..."], &[15, 7, 0]);
    let (atlas, r) = one(&l);
    for (x, lvl) in [(0, 15), (1, 7), (2, 0)] {
        let got = atlas.sample(r, x as f32 + 0.5, 0.5)[0];
        assert_eq!(level(got).round() as u8, brightness(lvl));
    }
}

#[test]
fn light_blends_smoothly_between_open_tiles() {
    let l = layer(&[".."], &[15, 0]);
    let (atlas, r) = one(&l);
    let mid = level(atlas.sample(r, 1.0, 0.5)[0]);
    let want = (f32::from(brightness(15)) + f32::from(brightness(0))) / 2.0;
    assert!((mid - want).abs() < 0.6, "{mid} vs {want}");
    let mut last = f32::MAX;
    for i in 0..=10 {
        let v = atlas.sample(r, 0.5 + i as f32 / 10.0, 0.5)[0];
        assert!(v <= last, "fades monotonically");
        last = v;
    }
}

#[test]
fn light_does_not_cross_a_wall() {
    // A lit room, a wall, a dark room: the dark side right by the wall
    // stays dark, and the wall's own face keeps its light.
    let l = layer(&[".#."], &[15, 14, 0]);
    let (atlas, r) = one(&l);
    let dark_by_wall = atlas.sample(r, 2.05, 0.5)[0];
    assert_eq!(level(dark_by_wall).round() as u8, brightness(0));
    let wall_edge = atlas.sample(r, 1.05, 0.5)[0];
    assert_eq!(level(wall_edge).round() as u8, brightness(14));
}

#[test]
fn light_does_not_leak_round_a_wall_corner() {
    // The lit tile is diagonal to the dark one, walls between them.
    let l = layer(&[".#", "#."], &[15, 0, 0, 0]);
    let (atlas, r) = one(&l);
    let corner = atlas.sample(r, 1.05, 1.05)[0];
    assert_eq!(level(corner).round() as u8, brightness(0));
}

#[test]
fn the_edge_of_the_map_reads_the_edge_tile() {
    let l = layer(&[".."], &[9, 9]);
    let (atlas, r) = one(&l);
    for x in [0.0, 0.01, 1.99] {
        let got = level(atlas.sample(r, x, 0.0)[0]).round() as u8;
        assert_eq!(got, brightness(9), "at {x}");
    }
}

#[test]
fn walls_are_marked_in_alpha_and_lighting_off_is_full_light() {
    let mut l = layer(&[".#"], &[0, 0]);
    l.lighting_enabled = false;
    let (atlas, r) = one(&l);
    let at = |x| atlas.texels[atlas.index(r, x, 0)];
    let m = brightness(MAX_LEVEL);
    assert_eq!(at(0), [m, m, m, 0]);
    assert_eq!(at(1)[3], BLOCKS);
    assert_eq!(at(-1), at(0), "the ring copies the edge");
    assert_eq!(at(2), at(1));
}

#[test]
fn layers_pack_in_rows_and_one_too_big_is_left_out() {
    let small = layer(&["..."], &[1, 2, 3]);
    let mut big = small.clone();
    big.width = MAX_SIDE;
    let (atlas, regions) = LightAtlas::build(&[&small, &big, &small], walls);
    let (a, c) = (regions[0].unwrap(), regions[2].unwrap());
    assert!(regions[1].is_none(), "wider than the atlas");
    assert_eq!((a.x, a.y), (1, 1));
    assert_eq!((c.x, c.y), (6, 1), "the next one along the row");
    assert_eq!((atlas.width, atlas.height), (10, 3));
}

#[test]
fn rows_wrap_at_the_atlas_side() {
    let sizes = [(MAX_SIDE - 10, 4), (20, 6), (5, 1)];
    let places = pack(sizes.into_iter());
    assert_eq!(places[0], Some((0, 0, MAX_SIDE - 8, 6)));
    assert_eq!(places[1], Some((0, 6, 22, 8)), "a new row under the first");
    assert_eq!(places[2], Some((22, 6, 7, 3)));
}

#[test]
fn weights_keep_only_the_own_side_of_a_wall() {
    // Own tap 0 is floor; tap 1 is a wall; tap 2 floor; tap 3 floor.
    let w = blend_weights((0.5, 0.5), [false, true, false, false], 0);
    assert_eq!(w[1], 0.0);
    assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-6);
    // Both taps beside own are walls: the diagonal floor is cut off too.
    let w = blend_weights((0.5, 0.5), [false, true, true, false], 0);
    assert_eq!(w, [1.0, 0.0, 0.0, 0.0]);
}

#[test]
fn a_turned_tile_quad_finds_the_grid_point_under_it() {
    use crate::render::graphics::gpu::batch::{Pose, QuadLight};
    // A grid turned a quarter, its tiles stood up along an unturned up:
    // each tile quad is turned back about its middle. Every point of the
    // quad must land, through the quad's pose, where its grid point lands
    // through the grid's.
    let quarter = |q: f32| Pose {
        cos: (q * std::f32::consts::FRAC_PI_2).cos(),
        sin: (q * std::f32::consts::FRAC_PI_2).sin(),
        dx: 3.0,
        dy: -2.0,
    };
    for grid_q in 0..4 {
        for up_q in 0..4 {
            let pose = quarter(grid_q as f32);
            let up = quarter(up_q as f32);
            let turns = pose.turns_to(up);
            let tile = pose.upright_about(up, 5.5, 7.5);
            let light = QuadLight { x: 0, y: 0, turns };
            for (qx, qy) in [(5.1, 7.2), (5.9, 7.8), (5.5, 7.5), (5.3, 7.95)] {
                let (gx, gy) = light.grid_point(qx, qy);
                let want = pose.apply(gx, gy);
                let got = tile.apply(qx, qy);
                assert!(
                    (want.0 - got.0).abs() < 1e-4 && (want.1 - got.1).abs() < 1e-4,
                    "grid {grid_q} up {up_q}: {want:?} vs {got:?}"
                );
            }
        }
    }
}

#[test]
fn light_is_drawn_in_its_hue_unless_lighting_is_off() {
    let mut l = layer(&[".."], &[15, 15]);
    l.light_hue = vec![[255, 128, 0], [255; 3]].into();
    let (atlas, r) = one(&l);
    let m = u16::from(brightness(15));
    let warm = [255u16, 128, 0].map(|c| (m * c / 255) as u8);
    assert_eq!(atlas.texels[atlas.index(r, 0, 0)][..3], warm);
    l.lighting_enabled = false;
    let (atlas, r) = one(&l);
    let white = brightness(MAX_LEVEL);
    assert_eq!(atlas.texels[atlas.index(r, 0, 0)][..3], [white; 3]);
}
