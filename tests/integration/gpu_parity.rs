//! The GPU renderer draws the same picture as the CPU renderer.
//!
//! Each scenario renders the demo scene with both and compares 8x8 pixel
//! block averages. Blocks absorb the one expected difference: nearest-
//! neighbour sampling picks texels at a pixel's centre on the GPU and at its
//! left/top edge on the CPU, so pixel art scaled by a fractional zoom
//! repeats different texel rows. A missing layer, a wrong colour or an
//! offset shifts whole blocks and fails.
//!
//! Zooms below the art's own ([`TILE_PX`]) shrink it, and then each renderer
//! drops different rows: thin 1 px lines vanish in one and not the other,
//! which no block size absorbs. Scenes with sprites are therefore drawn at
//! exactly that zoom ([`ART`]).
//!
//! The GPU's smooth, coloured light (`gpu::light_field`) is its own and
//! the CPU fallback does not draw it, so these scenes draw the GPU's light
//! per tile ([`RenderAssets::per_tile_light`]), as the CPU does; the smooth
//! light's blend is unit-tested on its own. Screen effects (the reactor's
//! distortion) are the GPU's alone too, and left off.
//!
//! Needs a GPU adapter. Without one (CI runners), each test prints a note
//! and passes.

#![cfg(feature = "graphics")]

use std::ops::{Deref, DerefMut};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use starstrata::game::{Defs, GameEngine};
use starstrata::render::atmos_colors::AtmosOverlayMode;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::frame::{draw_frame_cpu, RenderAssets};
use starstrata::render::graphics::framebuffer::FrameBuffer;
use starstrata::render::graphics::gpu::OffscreenGpu;
use starstrata::render::graphics::native::TILE_PX;
use starstrata::render::snapshot::{build_snapshot, RenderSnapshot, SiteView};
use starstrata::render::ui::{Anchor, UiElement};

const W: u32 = 1280;
const H: u32 = 960;
/// The zoom at which a pixel of the art is a pixel of the picture.
const ART: f32 = TILE_PX as f32;
const BLOCK: u32 = 8;

/// A GPU of its own for one test at a time: opening several at once can
/// lock up for good inside the driver.
struct Gpu {
    gpu: OffscreenGpu,
    _turn: MutexGuard<'static, ()>,
}

impl Deref for Gpu {
    type Target = OffscreenGpu;
    fn deref(&self) -> &OffscreenGpu {
        &self.gpu
    }
}

impl DerefMut for Gpu {
    fn deref_mut(&mut self) -> &mut OffscreenGpu {
        &mut self.gpu
    }
}

fn gpu() -> Option<Gpu> {
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    match OffscreenGpu::new().map(|gpu| Gpu { gpu, _turn: turn }) {
        Ok(gpu) => Some(gpu),
        Err(e) => {
            eprintln!("skipping GPU parity test: {e}");
            None
        }
    }
}

fn assets(with_sprites: bool) -> RenderAssets {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let mut assets = RenderAssets::new();
    assets.per_tile_light = true;
    assets.no_effects = true;
    if with_sprites {
        assets.load_from(&root, Defs::builtin());
    } else {
        let font =
            starstrata::render::graphics::asset_loader::load_font(&root.join("fonts/default.ttf"))
                .expect("font file");
        assets.load_font(&font).expect("font loads");
    }
    assets
}

fn scene() -> RenderSnapshot {
    let engine = GameEngine::new_demo_scene();
    let mut snapshot = build_snapshot(&engine);
    snapshot.sites.push(SiteView {
        x: 90,
        y: 91,
        label: "Wall".to_string(),
        progress: 10,
        deconstruct: false,
    });
    snapshot.sites.push(SiteView {
        x: 92,
        y: 91,
        label: "Wall".to_string(),
        progress: 15,
        deconstruct: true,
    });
    snapshot.ui.push(UiElement::Menu {
        anchor: Anchor::TopLeft,
        x: 20,
        y: 60,
        title: "Build".to_string(),
        rows: vec!["Wall".into(), "Door".into()],
        dimmed: vec![false, true],
        selected: Some(1),
        size: 1600,
        closable: false,
        look: Default::default(),
        hint: String::new(),
    });
    snapshot.ui.push(UiElement::Panel {
        x: 300,
        y: 400,
        w: 200,
        h: 40,
        fill: (200, 50, 50, 160),
    });
    snapshot.debug_text = "tick 0\npos 90,90".to_string();
    snapshot
}

fn camera(zoom: f32, x: f32, y: f32) -> Camera {
    let mut camera = Camera::new(W, H);
    camera.set_zoom(zoom);
    camera.set_position(x, y);
    camera
}

/// Render with both backends; returns the share of 8x8 blocks whose mean
/// colour differs by more than 12 in any channel, and the largest such
/// difference.
fn compare(
    gpu: &mut OffscreenGpu,
    assets: &mut RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
) -> (f64, f64) {
    let mut fb = FrameBuffer::new(W, H).unwrap();
    draw_frame_cpu(assets, snapshot, camera, &mut fb).unwrap();
    let cpu = fb.as_bytes();
    let gpu_px = gpu.render(assets, snapshot, camera).unwrap();
    assert_eq!(gpu_px.len(), cpu.len());

    let (bw, bh) = (W / BLOCK, H / BLOCK);
    let mut bad = 0usize;
    let mut worst = 0f64;
    for by in 0..bh {
        for bx in 0..bw {
            let mut sum = [[0f64; 3]; 2];
            for y in by * BLOCK..(by + 1) * BLOCK {
                for x in bx * BLOCK..(bx + 1) * BLOCK {
                    let i = ((y * W + x) * 4) as usize;
                    for c in 0..3 {
                        sum[0][c] += cpu[i + c] as f64;
                        sum[1][c] += gpu_px[i + c] as f64;
                    }
                }
            }
            let n = (BLOCK * BLOCK) as f64;
            let d = (0..3)
                .map(|c| (sum[0][c] - sum[1][c]).abs() / n)
                .fold(0f64, f64::max);
            worst = worst.max(d);
            if d > 12.0 {
                bad += 1;
            }
        }
    }
    (bad as f64 / (bw * bh) as f64, worst)
}

fn check(name: &str, result: (f64, f64)) {
    let (bad_share, worst) = result;
    eprintln!(
        "{name}: {:.2}% blocks differ, worst {worst:.1}",
        bad_share * 100.0
    );
    assert!(
        bad_share < 0.02,
        "{name}: {:.2}% of blocks differ (worst {worst:.1}); the GPU picture does not match the CPU one",
        bad_share * 100.0
    );
}

#[test]
/// At one texel to a pixel: the backends scale sprites
/// differently (the CPU averages texels, the GPU takes the nearest), and
/// at other zooms the station's thin cable lines would differ for that
/// alone. This test is about light.
fn gpu_matches_cpu_lit_station() {
    let Some(mut gpu) = gpu() else { return };
    let mut assets = assets(true);
    let snapshot = scene();
    check(
        "lit station",
        compare(&mut gpu, &mut assets, &snapshot, &camera(ART, 90.5, 90.5)),
    );
}

#[test]
/// One texel to a pixel too (see [`gpu_matches_cpu_lit_station`]).
fn gpu_matches_cpu_zoomed_in_with_overlay() {
    let Some(mut gpu) = gpu() else { return };
    let mut assets = assets(true);
    let mut snapshot = scene();
    snapshot.atmos_overlay = AtmosOverlayMode::Pressure;
    check(
        "pressure overlay",
        compare(&mut gpu, &mut assets, &snapshot, &camera(ART, 91.0, 85.0)),
    );
}

#[test]
fn gpu_matches_cpu_lighting_off() {
    let Some(mut gpu) = gpu() else { return };
    let mut assets = assets(true);
    let mut snapshot = scene();
    snapshot.lighting_enabled = false;
    // 1:1 with the art (see the module note on shrinking).
    check(
        "lighting off",
        compare(&mut gpu, &mut assets, &snapshot, &camera(ART, 96.0, 80.0)),
    );
}

/// Paint every floor plate of the engine's level: each with a colour or
/// none, and each pattern every way round in turn.
fn paint_all(engine: &mut GameEngine) {
    use starstrata::game::world::{Heading, Marking, Paint};
    let defs = Defs::builtin();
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

#[test]
fn gpu_matches_cpu_on_painted_floors() {
    let Some(mut gpu) = gpu() else { return };
    let mut assets = assets(true);
    let mut engine = GameEngine::new_demo_scene();
    paint_all(&mut engine);
    let mut snapshot = build_snapshot(&engine);
    snapshot.lighting_enabled = false;
    // The medbay: beds, machines and bare floor.
    let view = camera(ART, 100.0, 84.0);
    check(
        "painted floors",
        compare(&mut gpu, &mut assets, &snapshot, &view),
    );
}

#[test]
fn gpu_matches_cpu_colour_styles_without_sprites() {
    // No sprites: plating lines, solid colours, magenta entities and site
    // outlines.
    let Some(mut gpu) = gpu() else { return };
    let mut assets = assets(false);
    let snapshot = scene();
    check(
        "colour styles",
        compare(&mut gpu, &mut assets, &snapshot, &camera(20.0, 90.5, 90.5)),
    );
}

/// Every kind of glowing shape, over empty space: `gpu/shape.wgsl` and its
/// copy for the CPU, `shape_pixels.rs`, kept alike. Not what only moves:
/// the CPU's stands still.
#[test]
fn gpu_matches_cpu_shapes() {
    use starstrata::render::ui::shape::{Kind, Shape};
    use starstrata::render::ui::{theme, Rect};
    let Some(mut gpu) = gpu() else { return };
    let mut assets = assets(false);
    let mut snapshot = build_snapshot(&GameEngine::new_demo_scene());
    snapshot.ui.clear();
    let (blue, orange) = (theme::HOLO, theme::HEAT);
    let glass = theme::GLASS;
    let at = |column: i32, row: i32| Rect::new(20 + 155 * column, 20 + 155 * row, 135, 135);
    let bar = Rect::new(20, 350, 290, 20);
    let shapes = [
        Shape::plate(at(0, 0), [14, 0, 14, 0], blue, glass).glow(8),
        Shape::plate(at(1, 0), [0, 30, 0, 6], orange, blue),
        Shape::arc(at(2, 0), (-130, 260), 700, orange, blue).width(40),
        Shape::arc(at(3, 0), (0, 360), 1000, blue, blue)
            .width(12)
            .pieces(24)
            .glow(5),
        Shape::fade(at(0, 1), false, blue, orange),
        Shape::fade(at(1, 1), true, blue, glass),
        Shape::of(at(2, 1), Kind::Grid { step: 18 }, blue),
        Shape::line((490, 180), (610, 300), orange)
            .width(12)
            .glow(6),
        Shape::meter(bar, 30, 400, blue, glass),
    ];
    snapshot.ui.extend(shapes.map(UiElement::Shape));
    check(
        "shapes",
        compare(
            &mut gpu,
            &mut assets,
            &snapshot,
            &camera(20.0, -500.0, -500.0),
        ),
    );
}

#[test]
fn gpu_matches_cpu_looking_down_the_hole() {
    // From the upper deck: level 0 darkened through the hole, its ledges,
    // and the deck's floor around it.
    let Some(mut gpu) = gpu() else { return };
    let mut assets = assets(true);
    let mut engine = GameEngine::new_demo_scene();
    let (hx, hy) = starstrata::game::demo_levels::UPPER_DECK_HOLE.min;
    let player = engine.player().unwrap();
    *engine
        .ecs
        .get_mut::<starstrata::game::Position>(player)
        .unwrap() =
        starstrata::game::Position::new(starstrata::game::GridId::PRIMARY, hx - 1, hy, 1);
    let mut snapshot = build_snapshot(&engine);
    snapshot.lighting_enabled = false;
    assert_eq!(snapshot.below.len(), 1, "level 0 shows through the hole");
    check(
        "looking down the hole",
        compare(
            &mut gpu,
            &mut assets,
            &snapshot,
            &camera(ART, f32::from(hx) + 0.5, f32::from(hy) + 0.5),
        ),
    );
}

/// The demo with the shuttle docked to the outpost's west port upside down
/// (half a turn), the player aboard by its helm, facing its nose.
fn aboard_the_shuttle_docked_upside_down() -> GameEngine {
    use starstrata::game::dock::{compose, dock, ports, undock, DockLink, PortRef};
    use starstrata::game::{GridId, Position};
    let mut engine = GameEngine::new_demo_scene();
    let (shuttle, outpost) = (GridId(1), GridId(2));
    undock(engine.grids_mut(), shuttle, |_| false).expect("the demo shuttle starts docked");
    let port = |engine: &GameEngine, g: GridId| {
        ports(&engine.grids().get(g).unwrap().level(0).unwrap().tile_map)
    };
    let (ot, on) = *port(&engine, outpost)
        .iter()
        .find(|(_, n)| *n == (-1, 0))
        .expect("the outpost's west port");
    let (st, sn) = *port(&engine, shuttle)
        .iter()
        .find(|(_, n)| *n == (-1, 0))
        .expect("the shuttle's west port");
    let link = DockLink::new(
        PortRef {
            grid: outpost,
            tile: ot,
            normal: on,
            z: 0,
        },
        PortRef {
            grid: shuttle,
            tile: st,
            normal: sn,
            z: 0,
        },
    );
    assert_eq!(link.turn, 2, "upside down");
    let at = compose(
        &engine.grids().get(outpost).unwrap().transform,
        &link.relative_transform(),
    );
    let ship = engine.grids_mut().get_mut(shuttle).unwrap();
    ship.transform = at;
    ship.previous_transform = at;
    dock(engine.grids_mut(), shuttle).expect("the ports are face to face");
    let player = engine.player().unwrap();
    engine.ecs.entity_mut(player).insert((
        Position::new(shuttle, 5, 4, 0),
        starstrata::game::world::Heading::N,
    ));
    engine
}

#[test]
fn gpu_matches_cpu_aboard_a_ship_docked_upside_down() {
    // The view turns half round to keep the outpost's up at the top, and
    // the shuttle's tiles stand upright along it.
    let Some(mut gpu) = gpu() else { return };
    let mut assets = assets(true);
    let engine = aboard_the_shuttle_docked_upside_down();
    let mut snapshot = build_snapshot(&engine);
    snapshot.lighting_enabled = false;
    assert_eq!(snapshot.grids.view_turn(), 0x8000);
    let mut camera = camera(ART, 3.5, 2.5);
    camera.set_turn(snapshot.grids.view_turn());
    check(
        "aboard a ship docked upside down",
        compare(&mut gpu, &mut assets, &snapshot, &camera),
    );
}

/// The demo's corridor with a box on fire beside the player.
fn burning() -> RenderSnapshot {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    engine.debug_start_fire().expect("room for a fire");
    let mut snapshot = build_snapshot(&engine);
    let age = std::time::Duration::from_millis(400);
    assert!(starstrata::render::flames::push_flames(
        &mut snapshot,
        &engine,
        age
    ));
    snapshot
}

#[test]
fn gpu_matches_cpu_beside_a_fire() {
    let Some(mut gpu) = gpu() else { return };
    let mut assets = assets(true);
    let (snapshot, camera) = (burning(), camera(ART, 90.5, 90.5));
    check("fire", compare(&mut gpu, &mut assets, &snapshot, &camera));
}

/// Firelight colours the floor round it: with the game's own lighting, more
/// red than blue, which the lamps' white is not.
#[test]
fn firelight_is_orange_on_the_floor() {
    let Some(mut gpu) = gpu() else { return };
    let mut assets = assets(true);
    (assets.per_tile_light, assets.no_effects) = (false, false);
    let mut snapshot = burning();
    let camera = camera(ART, 90.5, 90.5);
    let lit = gpu.render(&mut assets, &snapshot, &camera).unwrap();
    let warmth = |px: &[u8]| -> f64 {
        // Bare floor two to four tiles left of the fire, in the corridor.
        let near = |i: usize| {
            (400..540).contains(&(i % W as usize)) && (360..600).contains(&(i / W as usize))
        };
        let sum = |c: usize| -> f64 {
            let px = px.chunks(4).enumerate().filter(|(i, _)| near(*i));
            px.map(|(_, p)| f64::from(p[c])).sum()
        };
        sum(0) / sum(2)
    };
    let picture = |name: &str, px: &[u8]| {
        if let Some(folder) = std::env::var_os("STARSTRATA_UI_PICTURES") {
            let to = Path::new(&folder).join(name);
            image::save_buffer(to, px, W, H, image::ColorType::Rgba8).unwrap();
        }
    };
    picture("fire-gpu.png", &lit);
    let with_fire = warmth(&lit);
    snapshot.light_hue.clear();
    let without = warmth(&gpu.render(&mut assets, &snapshot, &camera).unwrap());
    assert!(with_fire > without * 1.2, "{with_fire} against {without}");
}

/// A renderer keeps what it can from frame to frame; every frame must still
/// be the one a new renderer draws. With the smooth light and effects, as
/// in the window.
#[test]
fn a_frame_after_others_is_as_a_new_renderer_draws_it() {
    let Some(mut used) = gpu() else { return };
    let mut assets = assets(true);
    assets.per_tile_light = false;
    assets.no_effects = false;
    let mut engine = GameEngine::new_demo_scene();
    let (near, moved) = (camera(ART, 90.0, 90.0), camera(24.0, 91.5, 90.0));
    let plain = build_snapshot(&engine);
    let mut dark = plain.clone();
    dark.lighting_enabled = false;
    let mut titled = plain.clone();
    titled.debug_text = "another line".to_string();
    engine.tick();
    let later = build_snapshot(&engine);
    paint_all(&mut engine);
    let painted = build_snapshot(&engine);
    let frames = [
        ("first", &plain, &near),
        ("again", &plain, &near),
        ("camera moved", &plain, &moved),
        ("back", &plain, &near),
        ("lights off", &dark, &near),
        ("text", &titled, &near),
        ("a tick later", &later, &near),
        ("painted", &painted, &near),
    ];
    for (what, snapshot, camera) in frames {
        let kept = used.render(&mut assets, snapshot, camera).unwrap();
        let mut new = OffscreenGpu::new().expect("one opened before");
        let fresh = new.render(&mut assets, snapshot, camera).unwrap();
        assert!(kept == fresh, "{what}");
    }
}
