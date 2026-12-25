//! Render a piece of the demo scene to a PNG with the window's own GPU
//! renderer, to look at art where it is used.
//!
//! `cargo run --example render_scene --features graphics -- <out.png>
//! [x y z tiles [ticks [grid]]]`: the tile the picture is centred on (of
//! that grid by its number, else the station's), its level, how many tiles it is wide, and how long the game runs
//! first. Without a place it is the whole station at level 0; level 1 looks
//! down on its roofs.

use std::path::Path;
use std::time::Duration;

use starstrata::game::demo_scene::{STATION_MAX_X, STATION_MAX_Y, STATION_MIN_X, STATION_MIN_Y};
use starstrata::game::world::Position;
use starstrata::game::{Defs, GameEngine, GridId};
use starstrata::render::flames::push_flames;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::frame::RenderAssets;
use starstrata::render::graphics::gpu::OffscreenGpu;
use starstrata::render::snapshot::build_snapshot;

const SIZE: (u32, u32) = (1280, 960);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(out) = args.first() else {
        return Err("usage: render_scene <out.png> [x y z tiles [ticks [grid]]]".into());
    };
    let number = |i: usize| args.get(i).and_then(|a| a.parse::<f32>().ok());
    let middle = |a: u16, b: u16| f32::from(a + b) / 2.0;
    let x = number(1).unwrap_or(middle(STATION_MIN_X, STATION_MAX_X));
    let y = number(2).unwrap_or(middle(STATION_MIN_Y, STATION_MAX_Y));
    let z = number(3).unwrap_or(0.0) as i16;
    let across = number(4).unwrap_or(f32::from(STATION_MAX_X - STATION_MIN_X + 5));

    let mut engine = GameEngine::new_demo_scene();
    for _ in 0..number(5).unwrap_or(5.0) as u32 {
        engine.tick();
    }
    let station = engine.view_grid().id;
    let grid = number(6).map_or(station, |g| GridId(g as u16));
    if z != engine.view_z() || grid != station {
        engine.release_player();
        engine.look_at_place(Position::new(grid, x as u16, y as u16, z));
    }
    let mut snapshot = build_snapshot(&engine);
    push_flames(&mut snapshot, &engine, Duration::ZERO);
    let mut assets = RenderAssets::new();
    let assets_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    for warning in assets.load_from(&assets_dir, Defs::builtin()) {
        eprintln!("{warning}");
    }
    let mut camera = Camera::new(SIZE.0, SIZE.1);
    camera.set_zoom(SIZE.0 as f32 / across);
    camera.set_position(x + 0.5, y + 0.5);
    let pixels = OffscreenGpu::new()?.render(&mut assets, &snapshot, &camera)?;
    image::save_buffer(out, &pixels, SIZE.0, SIZE.1, image::ColorType::Rgba8)?;
    Ok(())
}
