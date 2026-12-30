//! Pictures of the station a new game starts at, without anything of the UI
//! over them: to look over after changing how its decks are drawn.
//!
//! Usage: `cargo run --example deck_pictures --features graphics -- <out-dir> [name:level:x:y:tiles ...]`
//!
//! Writes `deck-main.png`, `deck-upper.png`, `deck-lower.png`,
//! `shuttle.png`, `raider.png` and `trader.png`, or else one picture for each place named: the middle tile
//! and how many tiles wide. A minute has passed, or for the ships that dock,
//! as long as they take.

#![cfg(feature = "graphics")]

use std::path::{Path, PathBuf};

use starstrata::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use starstrata::game::{Defs, GameEngine, GridId};
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::frame::RenderAssets;
use starstrata::render::graphics::gpu::OffscreenGpu;
use starstrata::render::snapshot::build_snapshot;

const W: u32 = 1920;
const H: u32 = 1080;

/// A picture: its name, level, middle, and how many tiles wide.
struct Shot(String, i16, (f32, f32), f32);

fn shot(text: &str) -> Option<Shot> {
    let parts: Vec<&str> = text.split(':').collect();
    let [name, level, x, y, wide] = parts[..] else {
        return None;
    };
    let middle = (x.parse().ok()?, y.parse().ok()?);
    Some(Shot(
        name.into(),
        level.parse().ok()?,
        middle,
        wide.parse().ok()?,
    ))
}

/// The raiders' craft or a trader's ship, docked: its name's middle.
fn docked(engine: &mut GameEngine, raiders: bool) -> Option<(f32, f32)> {
    use starstrata::game::raid::{launch_by, Aim, EntryMode};
    let ship = if raiders {
        starstrata::game::schedule::with_grids(&mut engine.ecs, |world, grids| {
            let who = (None, Aim::Rob, 4);
            launch_by(world, grids, GridId::PRIMARY, who, EntryMode::Dock)
        })?
    } else {
        engine.debug_trader();
        starstrata::game::trade::trader(&engine.ecs)?.ship
    };
    // Till it has come to rest.
    let place = |engine: &GameEngine| engine.grids().get(ship).map(|g| g.transform);
    for _ in 0..200 {
        let was = place(engine);
        for _ in 0..20 {
            engine.tick();
        }
        if was == place(engine) {
            break;
        }
    }
    let grid = engine.grids().get(ship)?;
    let tile = TILE as f64;
    let map = &grid.level(0)?.tile_map;
    let half = |tiles: u16| i64::from(tiles) * TILE / 2;
    let (x, y) = grid
        .transform
        .to_parent(half(map.width()), half(map.height()));
    let (x, y) = engine.grids().primary().transform.from_parent(x, y);
    Some(((x as f64 / tile) as f32, (y as f64 / tile) as f32))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().unwrap_or_else(|| "target/deck_pictures".into()));
    std::fs::create_dir_all(&out)?;
    let mut shots: Vec<Shot> = args.filter_map(|a| shot(&a)).collect();
    let all = shots.is_empty();
    if all {
        let whole = [
            "deck-main:0:107:87:124",
            "deck-upper:1:96:90:60",
            "deck-lower:-1:99:94:62",
            "shuttle:0:155:93:50",
        ];
        shots = whole.iter().filter_map(|t| shot(t)).collect();
    }
    let home = || GameEngine::new_home_station(Defs::builtin().clone(), "Halcyon Station");
    let mut engine = home();
    for _ in 0..600 {
        engine.tick();
    }
    engine.release_player();
    let mut assets = RenderAssets::new();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    assets.load_from(&folder, Defs::builtin());
    let mut gpu = OffscreenGpu::new()?;
    let mut ships = [("raider", true), ("trader", false)].into_iter();
    let mut shots = shots.into_iter();
    loop {
        let next = shots.next().or_else(|| {
            let (name, raiders) = ships.next().filter(|_| all)?;
            engine = home();
            let at = docked(&mut engine, raiders)?;
            engine.release_player();
            Some(Shot(name.into(), 0, at, 40.0))
        });
        let Some(Shot(name, level, (x, y), wide)) = next else {
            break;
        };
        while engine.view_z() != level {
            let up = engine.view_z() < level;
            assert!(engine.look_at_next_level(up), "no level {level}");
        }
        let mut snapshot = build_snapshot(&engine);
        snapshot.ui.clear();
        let mut camera = Camera::new(W, H);
        camera.set_zoom(W as f32 / wide);
        camera.set_position(x, y);
        gpu.mark_assets_changed();
        let pixels = gpu.render(&mut assets, &snapshot, &camera)?;
        let file = out.join(format!("{name}.png"));
        image::save_buffer(&file, &pixels, W, H, image::ColorType::Rgba8)?;
        println!("{}", file.display());
    }
    Ok(())
}
