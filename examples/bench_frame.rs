//! Benchmark one window frame's CPU work, step by step: a tick, the
//! snapshot, what the possessed person sees, the frame's quads with some
//! text over it, and the GPU renderer's work for all of it (its own time
//! with a GPU: the quads again, packing them and handing them over).
//! Usage: `cargo run --example bench_frame --features graphics [--release]
//! [-- <width> <height> <pixels per tile>]`, by default 1920 1080 32.
//!
//! Run it both ways: the dev build is what `cargo run` plays. The GPU's own
//! time is not in a frame's; how long it is waited for afterwards is beside it. Each scene also prints a check number made from the
//! frames' contents, so a speedup can be seen to draw the same picture. A
//! frame is the snapshot, the sight and the renderer that is used (the GPU's,
//! or the quads alone with no GPU).

use std::path::Path;
use std::time::Instant;

use starstrata::game::GameEngine;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::frame::RenderAssets;
use starstrata::render::graphics::gpu::batch::{build_frame_with, BatchCache};
use starstrata::render::graphics::gpu::OffscreenGpu;
use starstrata::render::sight::SightCache;
use starstrata::render::snapshot::SnapshotCache;
use starstrata::render::ui::console::machine::machine_elements;
use starstrata::render::ui::{Anchor, UiElement};

const WARMUP_TICKS: u32 = 30;
const TICKS: u32 = 20;
/// Frames drawn a tick: 60 a second at 10 ticks a second.
const FRAMES: u32 = 6;

/// What a scene has open: its UI, besides the text.
type Open = fn(&GameEngine) -> Vec<UiElement>;

/// Nothing open.
fn nothing(_: &GameEngine) -> Vec<UiElement> {
    Vec::new()
}

/// The console of the station's reactor.
fn console(engine: &GameEngine) -> Vec<UiElement> {
    let (x, y) = starstrata::game::demo_scene::STATION_REACTOR;
    let at = starstrata::game::world::Position::primary(x, y);
    let view = engine.machine_view(at).expect("a reactor");
    machine_elements(&view, true, (1920, 1080), None)
}

/// About as much text as the window shows with nothing opened.
fn some_text(tick: u64) -> UiElement {
    let line =
        |i: u64| format!("Tick {tick}, line {i}: Ravi Falk hauled 20 Steel Sheet to storage");
    UiElement::TextBlock {
        anchor: Anchor::TopLeft,
        x: 10,
        y: 10,
        lines: (0..8).map(|i| line(i).as_str().into()).collect(),
        size: 1600,
    }
}

fn bench(
    label: &str,
    mut engine: GameEngine,
    (closer, open): (f32, Open),
    assets: &mut RenderAssets,
    gpu: &mut Option<OffscreenGpu>,
) {
    for _ in 0..WARMUP_TICKS {
        engine.tick();
    }
    let (width, height, zoom) = screen();
    let mut camera = Camera::new(width, height);
    let at = engine.player_position().map_or((100.0, 75.0), |p| {
        (f32::from(p.x) + 0.5, f32::from(p.y) + 0.5)
    });
    camera.set_position(at.0, at.1);
    camera.set_zoom(zoom * closer);
    let mut times = [0.0f64; 6];
    // Whole frames: the first after a tick, and the rest.
    let mut whole = [0.0f64; 2];
    let mut check = 0u64;
    let mut quads = 0;
    // As the window keeps them from frame to frame.
    let mut world = SnapshotCache::default();
    let mut sight = SightCache::default();
    let mut kept = BatchCache::default();
    for _ in 0..TICKS {
        let t = Instant::now();
        engine.tick();
        times[0] += t.elapsed().as_secs_f64();
        for f in 0..FRAMES {
            let before = times;
            let t = Instant::now();
            let mut snapshot = world.snapshot(&engine, f * 65536 / FRAMES);
            times[1] += t.elapsed().as_secs_f64();
            let t = Instant::now();
            snapshot.grids.sight = sight.look_around(&engine, &snapshot);
            times[2] += t.elapsed().as_secs_f64();
            snapshot.ui.push(some_text(engine.tick_count()));
            let t = Instant::now();
            snapshot.ui.extend(open(&engine));
            let batch =
                build_frame_with(assets, &mut kept, &snapshot, &camera, &|_| true).expect("quads");
            times[3] += t.elapsed().as_secs_f64();
            if let Some(gpu) = gpu {
                let t = Instant::now();
                gpu.draw(assets, &snapshot, &camera).expect("a frame");
                times[4] += t.elapsed().as_secs_f64();
                let t = Instant::now();
                gpu.finish().expect("the GPU is done");
                times[5] += t.elapsed().as_secs_f64();
            }
            let drawn = if gpu.is_some() { 4 } else { 3 };
            whole[usize::from(f > 0)] += [1, 2, drawn]
                .map(|i| times[i] - before[i])
                .iter()
                .sum::<f64>();
            quads = batch.quads.len();
            check = check
                .wrapping_mul(31)
                .wrapping_add(fnv(format!("{:?}", batch.quads).as_bytes()));
        }
    }
    let frames = f64::from(TICKS * FRAMES);
    let tick = times[0] / f64::from(TICKS) * 1000.0;
    let [snap, sight, build, draw, wait] =
        [times[1], times[2], times[3], times[4], times[5]].map(|t| t / frames * 1000.0);
    let each = [TICKS, TICKS * (FRAMES - 1)].map(f64::from);
    let [after, between] = [whole[0] / each[0], whole[1] / each[1]].map(|t| t * 1000.0);
    let frame = (whole[0] + whole[1]) / frames * 1000.0;
    println!(
        "{label}: frame {frame:.3} ms ({after:.3} after a tick, {between:.3} between), tick {tick:.3} ms, check {check:016x}"
    );
    println!(
        "    snapshot {snap:.3}, sight {sight:.3}, quads alone {build:.3} ({quads}), GPU renderer {draw:.3}, then the GPU {wait:.3}"
    );
}

/// The window's width and height and the pixels a tile is wide, as asked for.
fn screen() -> (u32, u32, f32) {
    let arg = |i: usize| std::env::args().nth(i).and_then(|a| a.parse::<f32>().ok());
    let side = |i, usual| arg(i).map_or(usual, |v| v as u32);
    (side(1, 1920), side(2, 1080), arg(3).unwrap_or(32.0))
}

/// FNV-1a.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Paint every floor plate of the engine's level: each with a colour or
/// none, and each pattern every way round in turn.
fn paint_all(engine: &mut GameEngine) {
    use starstrata::game::world::{Heading, Marking, Paint};
    let defs = starstrata::game::Defs::builtin();
    let (colors, patterns) = (&defs.paint.colors, &defs.paint.patterns);
    let map = &mut engine.base_level_mut().tile_map;
    let (w, h) = (map.width(), map.height());
    for (x, y) in (0..w).flat_map(|x| (0..h).map(move |y| (x, y))) {
        let i = usize::from(x) + usize::from(y) * 3;
        let paint = Paint {
            floor: (i % 3 == 0).then(|| colors[i % colors.len()].id),
            marking: Some(Marking {
                pattern: patterns[i % patterns.len()].id,
                turn: Heading::ALL[i % 4],
                color: colors[(i + 4) % colors.len()].id,
            }),
            art: None,
        };
        if map.takes_paint(x, y) {
            map.set_paint(x, y, paint).unwrap();
        }
    }
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let mut assets = RenderAssets::new();
    let t = Instant::now();
    assets.load_from(&root, starstrata::game::Defs::builtin());
    println!(
        "loading the art: {:.0} ms",
        t.elapsed().as_secs_f64() * 1000.0
    );
    let mut gpu = OffscreenGpu::new().ok();
    let demo = GameEngine::new_demo_scene;
    bench("possessed", demo(), (1.0, nothing), &mut assets, &mut gpu);
    let mut free = demo();
    free.release_player();
    bench("free camera", free, (1.0, nothing), &mut assets, &mut gpu);
    let mut reactor = demo();
    reactor.release_player();
    bench(
        "a console open",
        reactor,
        (1.0, console),
        &mut assets,
        &mut gpu,
    );
    let mut far = demo();
    far.release_player();
    bench(
        "free camera, zoomed out",
        far,
        (0.375, nothing),
        &mut assets,
        &mut gpu,
    );
    let mut painted = demo();
    painted.release_player();
    paint_all(&mut painted);
    bench(
        "all floors painted",
        painted,
        (1.0, nothing),
        &mut assets,
        &mut gpu,
    );
}
