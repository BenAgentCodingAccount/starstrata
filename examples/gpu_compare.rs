//! Render the demo scene with both renderers and compare the pictures.
//!
//! Usage: `cargo run --example gpu_compare --features graphics -- [out-dir] [--overlay]`
//!
//! Writes `cpu.png`, `gpu.png` and `diff.png` (differences scaled up, so
//! small ones show) to `out-dir` (default `target/gpu_compare`), and prints
//! how many pixels differ and by how much. Exits with an error when no GPU
//! adapter is available.
//!
//! With `--bench`, instead times 60 frames of each renderer at 1920x1080 with
//! the whole 180x180 map in view (the most tiles a frame can hold). The GPU
//! time includes copying the frame back to memory, which a window does not.

#![cfg(feature = "graphics")]

use std::path::{Path, PathBuf};

use starstrata::game::demo_scene::{STATION_MAX_X, STATION_MAX_Y, STATION_MIN_X, STATION_MIN_Y};
use starstrata::game::{Defs, GameEngine};
use starstrata::render::atmos_colors::AtmosOverlayMode;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::frame::{draw_frame_cpu, RenderAssets};
use starstrata::render::graphics::framebuffer::FrameBuffer;
use starstrata::render::graphics::gpu::OffscreenGpu;
use starstrata::render::snapshot::{build_snapshot, SiteView};
use starstrata::render::ui::{Anchor, UiElement};

const W: u32 = 960;
const H: u32 = 720;

fn bench() -> Result<(), Box<dyn std::error::Error>> {
    use std::time::Instant;
    const BW: u32 = 1920;
    const BH: u32 = 1080;
    const FRAMES: u32 = 60;
    let engine = GameEngine::new_demo_scene();
    let snapshot = build_snapshot(&engine);
    let mut camera = Camera::new(BW, BH);
    camera.set_zoom(Camera::fit_zoom(BW, BH, 180, 180, 1.0));
    camera.set_position(90.0, 90.0);
    let mut assets = RenderAssets::new();
    assets.load_from(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"),
        Defs::builtin(),
    );

    let mut fb = FrameBuffer::new(BW, BH)?;
    draw_frame_cpu(&mut assets, &snapshot, &camera, &mut fb)?;
    let start = Instant::now();
    for _ in 0..FRAMES {
        draw_frame_cpu(&mut assets, &snapshot, &camera, &mut fb)?;
    }
    let cpu_ms = start.elapsed().as_secs_f64() * 1000.0 / FRAMES as f64;

    let mut gpu = OffscreenGpu::new()?;
    gpu.render(&mut assets, &snapshot, &camera)?;
    let start = Instant::now();
    for _ in 0..FRAMES {
        gpu.render(&mut assets, &snapshot, &camera)?;
    }
    let gpu_ms = start.elapsed().as_secs_f64() * 1000.0 / FRAMES as f64;
    assets.per_tile_light = true;
    let start = Instant::now();
    for _ in 0..FRAMES {
        gpu.render(&mut assets, &snapshot, &camera)?;
    }
    let flat_ms = start.elapsed().as_secs_f64() * 1000.0 / FRAMES as f64;
    println!("1920x1080, whole map: CPU {cpu_ms:.2} ms/frame, GPU {gpu_ms:.2} ms/frame incl. read-back ({}); GPU lit per tile {flat_ms:.2} ms", gpu.adapter_name());
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let overlay = args.iter().any(|a| a == "--overlay");
    if args.iter().any(|a| a == "--bench") {
        return bench();
    }
    let out_dir = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("target/gpu_compare"));
    std::fs::create_dir_all(&out_dir)?;

    let engine = GameEngine::new_demo_scene();
    let mut snapshot = build_snapshot(&engine);
    if overlay {
        snapshot.atmos_overlay = AtmosOverlayMode::Pressure;
    }
    snapshot.sites.push(SiteView {
        x: 90,
        y: 91,
        label: "Wall".to_string(),
        progress: 20,
        deconstruct: false,
    });
    snapshot.ui.push(UiElement::Menu {
        anchor: Anchor::Center,
        x: (W / 2) as i32,
        y: H / 2,
        title: "Build".to_string(),
        rows: vec!["Wall".into(), "Door".into(), "Lamp".into()],
        dimmed: vec![false, true, false],
        selected: Some(0),
        size: 1600,
        closable: false,
        look: Default::default(),
        hint: String::new(),
    });
    snapshot.debug_text = "tick 0\npos 90,90".to_string();

    let mut camera = Camera::new(W, H);
    let tiles_w = (STATION_MAX_X - STATION_MIN_X + 1) as u32;
    let tiles_h = (STATION_MAX_Y - STATION_MIN_Y + 1) as u32;
    camera.set_zoom(Camera::fit_zoom(W, H, tiles_w, tiles_h, 0.9));
    camera.set_position(
        (STATION_MIN_X + STATION_MAX_X) as f32 / 2.0 + 0.5,
        (STATION_MIN_Y + STATION_MAX_Y) as f32 / 2.0 + 0.5,
    );

    let mut assets = RenderAssets::new();
    for w in assets.load_from(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"),
        Defs::builtin(),
    ) {
        eprintln!("Warning: {w}");
    }

    let mut fb = FrameBuffer::new(W, H)?;
    draw_frame_cpu(&mut assets, &snapshot, &camera, &mut fb)?;
    let cpu = fb.as_bytes().to_vec();

    let mut gpu = OffscreenGpu::new()?;
    println!("GPU adapter: {}", gpu.adapter_name());
    let gpu_px = gpu.render(&mut assets, &snapshot, &camera)?;

    let mut diff = vec![0u8; cpu.len()];
    let (mut differing, mut big, mut max) = (0usize, 0usize, 0u8);
    for i in 0..(W * H) as usize {
        let d = (0..3)
            .map(|c| cpu[i * 4 + c].abs_diff(gpu_px[i * 4 + c]))
            .max()
            .unwrap_or(0);
        if d > 0 {
            differing += 1;
        }
        if d > 8 {
            big += 1;
        }
        max = max.max(d);
        let v = d.saturating_mul(16);
        diff[i * 4..i * 4 + 4].copy_from_slice(&[v, v, v, 255]);
    }
    let total = (W * H) as usize;
    println!(
        "pixels differing: {differing} of {total} ({:.2}%); by more than 8: {big} ({:.3}%); largest channel difference: {max}",
        differing as f64 * 100.0 / total as f64,
        big as f64 * 100.0 / total as f64,
    );

    image::save_buffer(out_dir.join("cpu.png"), &cpu, W, H, image::ColorType::Rgba8)?;
    image::save_buffer(
        out_dir.join("gpu.png"),
        &gpu_px,
        W,
        H,
        image::ColorType::Rgba8,
    )?;
    image::save_buffer(
        out_dir.join("diff.png"),
        &diff,
        W,
        H,
        image::ColorType::Rgba8,
    )?;
    println!(
        "Wrote cpu.png, gpu.png and diff.png to {}",
        out_dir.display()
    );
    Ok(())
}
