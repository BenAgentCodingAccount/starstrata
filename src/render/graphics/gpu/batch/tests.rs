//! Unit tests for the frame quads.

use super::*;
use crate::game::GameEngine;
use crate::render::atmos_colors::{AtmosOverlayMode, OVERLAY_ALPHA};
use crate::render::graphics::heading_images::HeadingImages;
use crate::render::graphics::sprite_loader::Sprite;
use crate::render::graphics::sprite_renderer::SpriteDef;
use crate::render::graphics::tilemap_renderer::{TileSource, TileVisual, MACHINE_OFF_DIM};
use crate::render::snapshot::{build_snapshot, SpriteId};
use crate::render::ui::UiElement;

fn demo() -> RenderSnapshot {
    let engine = GameEngine::new_demo_scene();
    build_snapshot(&engine)
}

fn camera(zoom: f32, x: f32, y: f32) -> Camera {
    let mut camera = Camera::new(320, 240);
    camera.set_zoom(zoom);
    camera.set_position(x, y);
    camera
}

fn no_glyphs(_: u64) -> bool {
    false
}

/// The demo seen from the upper deck beside its hole, lighting off.
fn from_the_upper_deck() -> (RenderSnapshot, (u16, u16)) {
    let mut engine = GameEngine::new_demo_scene();
    let (hx, hy) = crate::game::demo_levels::UPPER_DECK_HOLE.min;
    let player = engine.player().unwrap();
    *engine.ecs.get_mut::<crate::game::Position>(player).unwrap() =
        crate::game::Position::new(crate::game::GridId::PRIMARY, hx - 1, hy, 1);
    let mut snapshot = build_snapshot(&engine);
    snapshot.lighting_enabled = false;
    (snapshot, (hx, hy))
}

/// The whole-tile world quads drawn at tile `(x, y)`, back to front.
fn quads_at(batch: &FrameBatch, x: u16, y: u16) -> Vec<Quad> {
    let (x, y) = (f32::from(x), f32::from(y));
    batch
        .quads
        .iter()
        .filter(|q| q.space == Space::World && q.rect == [x, y, x + 1.0, y + 1.0])
        .copied()
        .collect()
}

#[test]
fn the_level_below_shows_through_the_hole_darkened() {
    let mut assets = RenderAssets::new();
    assets.per_tile_light = true;
    let (snapshot, (hx, hy)) = from_the_upper_deck();
    let view = camera(20.0, f32::from(hx), f32::from(hy));
    let batch = build_frame(&mut assets, &snapshot, &view, &no_glyphs).unwrap();
    // The hole: level 0's tile, drawn DEPTH_DIM levels darker, and no
    // Open fill over it (no ledge art is loaded).
    let stack = stack_views(&snapshot, &snapshot);
    let below = &stack[0];
    let look = assets
        .tilemap
        .tile_look(below, u32::from(hx), u32::from(hy), &HashSet::new());
    assert_eq!(look.level, 15 - crate::render::snapshot::DEPTH_DIM);
    let TileSource::Style(style) = look.source else {
        panic!("colour styles only");
    };
    let quads = quads_at(&batch, hx, hy);
    assert_eq!(quads.len(), 1, "one quad: the floor below");
    let c = crate::render::lighting::darken(style.base(), look.level);
    assert_eq!(quads[0].mul, [c.r, c.g, c.b, c.a]);
    // Beside the hole the upper deck's floor hides level 0.
    assert_eq!(quads_at(&batch, hx - 1, hy).len(), 1);
}

#[test]
fn with_smooth_light_the_level_below_is_darkened_in_its_light() {
    let mut assets = RenderAssets::new();
    let (snapshot, (hx, hy)) = from_the_upper_deck();
    let view = camera(20.0, f32::from(hx), f32::from(hy));
    let batch = build_frame(&mut assets, &snapshot, &view, &no_glyphs).unwrap();
    let below = &stack_views(&snapshot, &snapshot)[0];
    let look = assets
        .tilemap
        .tile_look(below, u32::from(hx), u32::from(hy), &HashSet::new());
    let TileSource::Style(style) = look.source else {
        panic!("colour styles only");
    };
    let quads = quads_at(&batch, hx, hy);
    assert_eq!(quads.len(), 1, "one quad: the floor below");
    let c = style.base();
    assert_eq!(quads[0].mul, [c.r, c.g, c.b, c.a], "drawn at full light");
    // Its light, in its layer's region, is the dimmed level's.
    let light = quads[0].light.expect("lit per pixel");
    let region = crate::render::graphics::gpu::light_field::LightRegion {
        x: light.x,
        y: light.y,
        w: below.width as u16,
        h: below.height as u16,
    };
    let at = (f32::from(hx) + 0.5, f32::from(hy) + 0.5);
    let m = batch.light.sample(region, at.0, at.1)[0] * 255.0;
    assert_eq!(
        m.round() as u8,
        brightness(15 - crate::render::snapshot::DEPTH_DIM)
    );
}

#[test]
fn ledges_draw_on_the_hole_where_it_meets_the_deck() {
    let mut assets = RenderAssets::new();
    let sprite = Sprite::new_test(4, 4, 9, 9, 9, 255);
    for mask in 1..16 {
        assets.tilemap.set_ledge_sprite(mask, sprite.clone());
    }
    let (snapshot, (hx, hy)) = from_the_upper_deck();
    let view = camera(20.0, f32::from(hx), f32::from(hy));
    let batch = build_frame(&mut assets, &snapshot, &view, &no_glyphs).unwrap();
    // The hole's top-left tile has deck to its north and west.
    let mask = crate::render::graphics::tilemap_renderer::ledge_mask(
        &snapshot,
        u32::from(hx),
        u32::from(hy),
    );
    assert_eq!(mask, 1 | 8);
    let images: Vec<ImageKey> = quads_at(&batch, hx, hy).iter().map(|q| q.image).collect();
    assert_eq!(images, vec![ImageKey::White, ImageKey::Ledge(mask)]);
}

#[test]
fn every_visible_tile_gets_one_world_quad() {
    let mut assets = RenderAssets::new();
    let mut snapshot = demo();
    snapshot.entities.clear();
    for layer in &mut snapshot.grids.others {
        layer.snapshot.entities.clear();
    }
    // 320x240 at zoom 20 shows 16x12 tiles; culling keeps one extra
    // tile on the left and top edges.
    let batch = build_frame(
        &mut assets,
        &snapshot,
        &camera(20.0, 90.0, 90.0),
        &no_glyphs,
    )
    .unwrap();
    // Distinct whole-tile rectangles (plating lines are thin, and an
    // unpowered machine's dark overlay repeats its tile's rectangle).
    let tiles: HashSet<(i32, i32)> = batch
        .quads
        .iter()
        .filter(|q| q.space == Space::World && q.pose == Pose::IDENTITY)
        .filter(|q| q.rect[2] - q.rect[0] == 1.0 && q.rect[3] - q.rect[1] == 1.0)
        .map(|q| (q.rect[0] as i32, q.rect[1] as i32))
        .collect();
    assert_eq!(tiles.len(), 17 * 13);
    assert!(tiles.contains(&(81, 83)) && tiles.contains(&(97, 95)));
}

#[test]
fn other_grids_draw_at_their_pose_behind_the_player_grid() {
    let mut assets = RenderAssets::new();
    let mut snapshot = demo();
    // The demo shuttle starts docked (unturned): float it free, turned
    // about 20 degrees, clear of the station and the outpost.
    snapshot.grids.others[0].pose = crate::game::grid::GridTransform::at_tile(136, 70, 0x0E39);
    let layer = &snapshot.grids.others[0];
    let pose = Pose::from_transform(&layer.pose);
    assert!(pose.sin > 0.3 && pose.sin < 0.36, "about 20 degrees");
    // Look at the shuttle's centre, zoomed out enough to see all of it.
    let (cx, cy) = pose.apply(7.5, 9.5);
    let batch = build_frame(&mut assets, &snapshot, &camera(12.0, cx, cy), &no_glyphs).unwrap();
    let first_posed = batch.quads.iter().position(|q| q.pose == pose);
    let first_station_solid = batch
        .quads
        .iter()
        .position(|q| q.pose == Pose::IDENTITY && q.space == Space::World);
    let first_posed = first_posed.expect("shuttle quads in view");
    // The shuttle's 16 x 11 tiles and the nine modules on its hull are all on screen. The space round its
    // hull, though light from its windows falls there, is not drawn: it
    // would fly along with the ship.
    let space = |i: usize| layer.snapshot.tiles[i] == crate::game::world::TileKind::Space;
    let lit = |i: usize| layer.snapshot.light[i] > 0;
    assert!((0..layer.snapshot.tiles.len()).any(|i| space(i) && lit(i)));
    let shuttle: HashSet<(i32, i32)> = batch
        .quads
        .iter()
        .filter(|q| q.pose == pose)
        .filter(|q| q.rect[2] - q.rect[0] == 1.0 && q.rect[1].fract() == 0.0)
        .map(|q| (q.rect[0] as i32, q.rect[1] as i32))
        .collect();
    assert_eq!(shuttle.len(), 16 * 11 + 9);
    assert!(shuttle
        .iter()
        .all(|(x, y)| (2..13).contains(x) && (1..19).contains(y)));
    // Grids the player is not on draw first.
    if let Some(station) = first_station_solid {
        assert!(first_posed < station);
    }
}

#[test]
fn a_pose_rounds_to_whole_quarter_turns() {
    use crate::game::grid::GridTransform;
    for (angle, turns) in [
        (0, 0),
        (0x4000, 1),
        (0x8000, 2),
        (0xC000, 3),
        (0x0E39, 0),
        (0xF000, 0),
    ] {
        let pose = Pose::from_transform(&GridTransform::at_tile(0, 0, angle));
        assert_eq!(pose.quarter_turns(), turns, "angle {angle:#x}");
    }
}

/// Where a quad's rectangle lands in the frame, through its pose: the
/// bounding box of its four corners.
fn frame_rect(quad: &Quad) -> [f32; 4] {
    let [l, t, r, b] = quad.rect;
    let corners = [(l, t), (r, t), (l, b), (r, b)].map(|(x, y)| quad.pose.apply(x, y));
    let xs = corners.map(|c| c.0);
    let ys = corners.map(|c| c.1);
    let min = |v: [f32; 4]| v.into_iter().fold(f32::MAX, f32::min);
    let max = |v: [f32; 4]| v.into_iter().fold(f32::MIN, f32::max);
    [min(xs), min(ys), max(xs), max(ys)]
}

fn assert_near(got: [f32; 4], want: [f32; 4]) {
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-4, "{got:?} vs {want:?}");
    }
}

/// The demo with the shuttle posed at `pose` and its sprites standing up
/// along `up`, one east-facing entity on it with a white image at every
/// heading. Returns the frame's quad for that entity, the point its tile's
/// own bottom centre lands on, and its tile's rectangle in the frame.
fn shuttle_sprite(pose: u16, up: u16) -> (Quad, SpriteId, (f32, f32), [f32; 4]) {
    let mut assets = RenderAssets::new();
    let mut snapshot = demo();
    snapshot.entities.clear();
    let layer = &mut snapshot.grids.others[0];
    layer.pose = crate::game::grid::GridTransform::at_tile(124, 79, pose);
    layer.sprite_up = up;
    layer.snapshot.entities.truncate(1);
    let entity = &mut layer.snapshot.entities[0];
    entity.heading = Heading::E;
    entity.footprint = (1, 1);
    let (sprite, (ex, ey)) = (entity.sprite, entity.position);
    let white = Sprite::new_test(16, 16, 255, 255, 255, 255);
    assets.sprites.register_images(
        sprite,
        HeadingImages::new(
            white.clone(),
            Some(white.clone()),
            Some(white.clone()),
            Some(white),
        ),
        SpriteDef::default(),
    );
    let layer_pose = Pose::from_transform(&layer.pose);
    let (fx, fy) = layer_pose.apply(ex as f32 + 0.5, ey as f32 + 1.0);
    let mut tile = Quad::solid(
        Space::World,
        [ex as f32, ey as f32, ex as f32 + 1.0, ey as f32 + 1.0],
        MACHINE_OFF_DIM,
    );
    tile.pose = layer_pose;
    let tile = frame_rect(&tile);
    let batch = build_frame(&mut assets, &snapshot, &camera(20.0, fx, fy), &no_glyphs).unwrap();
    let quad = *batch
        .quads
        .iter()
        .find(|q| matches!(q.image, ImageKey::Entity(s, _) if s == sprite))
        .expect("the entity is drawn");
    (quad, sprite, (fx, fy), tile)
}

#[test]
fn sprites_on_a_grid_docked_a_quarter_turn_stand_upright_to_its_root() {
    // Docked a quarter turn clockwise to the station: up is the station's.
    let (quad, sprite, _, [l, _, _, b]) = shuttle_sprite(0x4000, 0);
    // Facing east on a grid turned a quarter clockwise, it faces south in
    // the frame; its quad is not turned, and stands on the bottom centre of
    // its tile as the frame sees it (not the tile's own turned bottom).
    // Updated on purpose: it used to stand on the tile's side.
    assert_eq!(quad.image, ImageKey::Entity(sprite, Heading::S));
    assert!(quad.pose.is_unturned());
    let (fx, fy) = (l + 0.5, b);
    assert_near(frame_rect(&quad), [fx - 0.5, fy - 1.0, fx + 0.5, fy]);
}

#[test]
fn sprites_on_a_free_ship_turn_with_it() {
    // Flying free, turned a quarter clockwise: its sprites turn with it, so
    // an east-facing one keeps its east image and lies along the ship.
    let (quad, sprite, (fx, fy), _) = shuttle_sprite(0x4000, 0x4000);
    assert_eq!(quad.image, ImageKey::Entity(sprite, Heading::E));
    assert!((quad.pose.sin - 1.0).abs() < 1e-6, "turned a quarter");
    // Its "up" points along the frame's +x: the sprite reaches right of
    // its foot, one tile, and spans half a tile either side.
    assert_near(frame_rect(&quad), [fx, fy - 0.5, fx + 1.0, fy + 0.5]);
}

#[test]
fn layers_take_the_frames_presentation_toggles() {
    let mut snapshot = demo();
    snapshot.lighting_enabled = false;
    snapshot.atmos_overlay = AtmosOverlayMode::Temperature;
    let stack = stack_views(&snapshot, &snapshot.grids.others[0].snapshot);
    let view = stack.last().unwrap();
    assert!(!view.lighting_enabled);
    assert_eq!(view.atmos_overlay, AtmosOverlayMode::Temperature);
}

#[test]
fn sprite_tile_is_darkened_by_its_light_level() {
    for per_tile in [true, false] {
        sprite_tile_darkened(per_tile);
    }
}

fn sprite_tile_darkened(per_tile: bool) {
    let mut assets = RenderAssets::new();
    assets.per_tile_light = per_tile;
    assets.tilemap.set_tile_sprite(
        TileVisual::Floor,
        Sprite::new_test(4, 4, 200, 200, 200, 255),
    );
    let mut snapshot = demo();
    snapshot.entities.clear();
    let idx = 90 * snapshot.width as usize + 90;
    snapshot.light[idx] = 0;
    let batch = build_frame(
        &mut assets,
        &snapshot,
        &camera(20.0, 90.5, 90.5),
        &no_glyphs,
    )
    .unwrap();
    let quad = batch
        .quads
        .iter()
        .find(|q| q.rect[0] == 90.0 && q.rect[1] == 90.0)
        .expect("quad for tile (90, 90)");
    assert_eq!(
        quad.image,
        ImageKey::Tile(TileVisual::Floor.index() as u8, Heading::S)
    );
    let m = brightness(0);
    assert_eq!(quad.tint[3], 0, "not tinted");
    if per_tile {
        assert_eq!(quad.mul, [m, m, m, 255]);
        assert_eq!(quad.light, None);
        return;
    }
    // Smooth: full colour, darkened in the shader by the light texture.
    assert_eq!(quad.mul, [255; 4]);
    let light = quad.light.expect("lit per pixel");
    let region = crate::render::graphics::gpu::light_field::LightRegion {
        x: light.x,
        y: light.y,
        w: snapshot.width as u16,
        h: snapshot.height as u16,
    };
    // In the colour of the light there (red channel).
    let hue = snapshot.light_hue.get(idx).map_or(255, |h| h[0]);
    let got = batch.light.sample(region, 90.5, 90.5)[0] * 255.0;
    assert_eq!(
        got.round() as u8,
        (u16::from(m) * u16::from(hue) / 255) as u8
    );
}

#[test]
fn overlay_tints_sprite_tiles_unlit() {
    let mut assets = RenderAssets::new();
    assets.tilemap.set_tile_sprite(
        TileVisual::Floor,
        Sprite::new_test(4, 4, 200, 200, 200, 255),
    );
    let mut snapshot = demo();
    snapshot.atmos_overlay = AtmosOverlayMode::Pressure;
    let batch = build_frame(
        &mut assets,
        &snapshot,
        &camera(20.0, 90.5, 90.5),
        &no_glyphs,
    )
    .unwrap();
    let quad = batch
        .quads
        .iter()
        .find(|q| q.rect[0] == 90.0 && q.rect[1] == 90.0)
        .unwrap();
    assert_eq!(quad.mul, [255; 4], "tinted tiles are drawn unlit");
    assert_eq!(quad.tint[3], OVERLAY_ALPHA);
}

#[test]
fn entities_draw_after_tiles_and_west_mirrors_east() {
    let mut assets = RenderAssets::new();
    let mut snapshot = demo();
    let sprite = snapshot.entities[0].sprite;
    let white = Sprite::new_test(16, 16, 255, 255, 255, 255);
    assets.sprites.register_images(
        sprite,
        HeadingImages::new(white.clone(), None, Some(white), None),
        SpriteDef::default(),
    );
    snapshot.entities.truncate(1);
    snapshot.entities[0].heading = Heading::W;
    let (ex, ey) = snapshot.entities[0].position;
    let cam = camera(20.0, ex as f32 + 0.5, ey as f32 + 0.5);
    let batch = build_frame(&mut assets, &snapshot, &cam, &no_glyphs).unwrap();
    let last = batch.quads.last().unwrap();
    assert_eq!(last.image, ImageKey::Entity(sprite, Heading::E));
    assert!(last.flip_x, "west draws the east image mirrored");
    // A 1x1 sprite stands on its tile: it covers exactly that tile.
    assert!(last.pose.is_unturned());
    assert_near(
        frame_rect(last),
        [ex as f32, ey as f32, ex as f32 + 1.0, ey as f32 + 1.0],
    );
}

#[test]
fn unregistered_entity_draws_a_magenta_tile() {
    let mut assets = RenderAssets::new();
    let mut snapshot = demo();
    snapshot.entities.truncate(1);
    let (ex, ey) = snapshot.entities[0].position;
    let cam = camera(20.0, ex as f32, ey as f32);
    let batch = build_frame(&mut assets, &snapshot, &cam, &no_glyphs).unwrap();
    let last = batch.quads.last().unwrap();
    assert_eq!(last.image, ImageKey::White);
    assert_eq!(last.mul, [255, 0, 255, 255]);
}

#[test]
fn ui_text_becomes_screen_glyph_quads_and_new_glyphs_are_collected_once() {
    let font = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts/default.ttf"),
    )
    .unwrap();
    let mut assets = RenderAssets::new();
    assets.load_font(&font).unwrap();
    let mut snapshot = demo();
    // The station's screens are letters too, in the world.
    snapshot.screens = Default::default();
    snapshot.ui.push(UiElement::Text {
        x: 5,
        y: 5,
        size: 1600,
        color: (255, 255, 255, 255),
        text: "aaa".to_string(),
    });
    let cam = camera(20.0, 90.0, 90.0);
    let batch = build_frame(&mut assets, &snapshot, &cam, &no_glyphs).unwrap();
    let glyphs: Vec<_> = batch
        .quads
        .iter()
        .filter(|q| matches!(q.image, ImageKey::Glyph(_)))
        .collect();
    assert_eq!(glyphs.len(), 3);
    assert!(glyphs.iter().all(|q| q.space == Space::Screen));
    assert_eq!(batch.new_glyphs.len(), 1, "one bitmap for three 'a's");

    // Glyphs the atlas already holds are not sent again.
    let batch = build_frame(&mut assets, &snapshot, &cam, &|_| true).unwrap();
    assert!(batch.new_glyphs.is_empty());
}

#[test]
fn all_grids_layers_draw_together_deepest_first() {
    // From the upper deck: the station's, the shuttle's, the outpost's and
    // the derelict's level 0 are all one level down, so they come before the
    // upper deck itself.
    let (snapshot, _) = from_the_upper_deck();
    let others = other_stacks(&snapshot);
    let own = stack_views(&snapshot, &snapshot);
    let layers = layers_back_to_front(&others, &own, Uprights::all(Pose::IDENTITY));
    let order: Vec<(u8, bool)> = layers.iter().map(|l| (l.layer.depth, l.own)).collect();
    assert!(
        order.windows(2).all(|w| w[0].0 >= w[1].0),
        "deepest first: {order:?}"
    );
    let depth_one: Vec<bool> = order.iter().filter(|o| o.0 == 1).map(|o| o.1).collect();
    assert_eq!(
        depth_one,
        [false, false, false, true],
        "the shuttle, the outpost, the derelict, then the station"
    );
    assert_eq!(order.last(), Some(&(0, true)), "the upper deck last");
}

#[test]
fn what_flies_off_into_space_is_drawn_first_and_smaller() {
    use crate::game::remains::flung::Flung;
    let mut engine = GameEngine::new_demo_scene();
    let who = engine.player().unwrap();
    engine.release_player();
    let tile = crate::game::TRANSFORM_UNITS_PER_TILE;
    let flung = Flung {
        sector: engine.view_grid().sector,
        x: 80 * tile,
        y: 90 * tile,
        vx: tile,
        vy: 0,
        angle: 0,
        spin: 0,
        flown: 50,
        of: 100,
    };
    engine
        .ecs
        .entity_mut(who)
        .remove::<crate::game::world::Position>()
        .insert(flung);
    let snapshot = build_snapshot(&engine);
    let others = other_stacks(&snapshot);
    let own = stack_views(&snapshot, &snapshot);
    let layers = layers_back_to_front(&others, &own, Uprights::all(Pose::IDENTITY));
    let first = &layers[0];
    assert_eq!(first.layer.entities.len(), 1, "them, beneath every grid");
    assert_eq!(first.pose.cos, 0.75, "half way to half their size");
    let ahead = first.pose.apply(0.5, 0.5).0 - first.pose.dx;
    assert_eq!(ahead, 0.375);
    assert!(layers[1..].iter().all(|l| l.layer.width > 1));
}

/// The demo seen from aboard a grid whose dock tree's up is turned `up`
/// from it (as if docked that way round), the camera turned to match.
fn aboard_turned(up: u16) -> (RenderSnapshot, Camera) {
    let mut snapshot = demo();
    snapshot.grids.sprite_up = up;
    snapshot.grids.tile_up = up;
    let mut camera = camera(20.0, 90.5, 90.5);
    camera.set_turn(snapshot.grids.view_turn());
    (snapshot, camera)
}

#[test]
fn tiles_of_a_grid_docked_upside_down_stand_upright_facing_the_way_they_face() {
    let mut assets = RenderAssets::new();
    let image = |v: u8| Sprite::new_test(4, 4, v, v, v, 255);
    assets.tilemap.set_tile_images(
        TileVisual::Helm,
        HeadingImages::new(image(10), Some(image(20)), Some(image(30)), None),
    );
    let (mut snapshot, camera) = aboard_turned(0x8000);
    let idx = 90 * snapshot.width as usize + 90;
    snapshot.tiles[idx] = crate::game::world::TileKind::Helm;
    snapshot.headings[idx] = Heading::N;
    let batch = build_frame(&mut assets, &snapshot, &camera, &no_glyphs).unwrap();
    let helm = batch
        .quads
        .iter()
        .find(|q| matches!(q.image, ImageKey::Tile(v, _) if v == TileVisual::Helm.index() as u8))
        .expect("the helm is drawn");
    // Facing the grid's north, which points down the screen once the view
    // turns to the tree's up: its south image, turned half round about its
    // centre (so upright on screen), on its own tile.
    assert_eq!(
        helm.image,
        ImageKey::Tile(TileVisual::Helm.index() as u8, Heading::S)
    );
    assert!((helm.pose.cos + 1.0).abs() < 1e-6, "turned half round");
    assert_near(frame_rect(helm), [90.0, 90.0, 91.0, 91.0]);
    assert!(crate::render::graphics::raster::unturned_on_screen(
        &helm.pose, &camera
    ));
    // Every tile of the grid lands upright on screen.
    assert!(batch
        .quads
        .iter()
        .filter(|q| q.space == Space::World && matches!(q.image, ImageKey::Tile(..)))
        .all(|q| crate::render::graphics::raster::unturned_on_screen(&q.pose, &camera)));
}

#[test]
fn the_reactor_draws_over_its_own_tiles_whichever_way_its_grid_turns() {
    for up in [0, 0x4000, 0x8000, 0xC000] {
        let mut assets = RenderAssets::new();
        let (snapshot, _) = aboard_turned(up);
        let reactor = snapshot
            .entities
            .iter()
            .find(|e| e.footprint == (2, 2))
            .expect("the station's reactor");
        let (x, y) = (reactor.position.0 as f32, reactor.position.1 as f32);
        assets.sprites.register_images(
            reactor.sprite,
            HeadingImages::single(Sprite::new_test(32, 32, 255, 255, 255, 255)),
            SpriteDef {
                size_tiles: (2.0, 2.0),
                anchor: (0.25, 1.0),
            },
        );
        let camera = {
            let mut c = Camera::new(320, 240);
            c.set_zoom(20.0);
            c.set_position(x + 1.0, y);
            c.set_turn(snapshot.grids.view_turn());
            c
        };
        let batch = build_frame(&mut assets, &snapshot, &camera, &no_glyphs).unwrap();
        let quad = batch
            .quads
            .iter()
            .find(|q| matches!(q.image, ImageKey::Entity(s, _) if s == reactor.sprite))
            .expect("the reactor is drawn");
        // Its 2 x 2: its own tile, the one right of it, and the two above.
        assert_near(frame_rect(quad), [x, y - 1.0, x + 2.0, y + 1.0]);
    }
}

#[test]
fn a_swinging_grid_fades_its_old_tiles_out_over_its_new_ones() {
    // Half way through swinging upside down (`render::reorient`): the
    // helm's new picture, upright to the tree, and over it the old one,
    // upright to the grid, half faded.
    let mut assets = RenderAssets::new();
    let image = |v: u8| Sprite::new_test(4, 4, v, v, v, 255);
    assets.tilemap.set_tile_images(
        TileVisual::Helm,
        HeadingImages::new(image(10), Some(image(20)), Some(image(30)), None),
    );
    let (mut snapshot, _) = aboard_turned(0x8000);
    snapshot.grids.sprite_up = 0x4000;
    snapshot.grids.tile_fade = Some(crate::render::snapshot::TileFade {
        from_up: 0,
        alpha: 128,
    });
    let mut camera = camera(20.0, 90.5, 90.5);
    camera.set_turn(snapshot.grids.view_turn());
    snapshot.lighting_enabled = false;
    let idx = 90 * snapshot.width as usize + 90;
    snapshot.tiles[idx] = crate::game::world::TileKind::Helm;
    snapshot.headings[idx] = Heading::N;
    let batch = build_frame(&mut assets, &snapshot, &camera, &no_glyphs).unwrap();
    let helms: Vec<&Quad> = batch
        .quads
        .iter()
        .filter(|q| matches!(q.image, ImageKey::Tile(v, _) if v == TileVisual::Helm.index() as u8))
        .collect();
    assert_eq!(helms.len(), 2, "new and old");
    assert_eq!(
        helms[0].image,
        ImageKey::Tile(TileVisual::Helm.index() as u8, Heading::S)
    );
    assert!((helms[0].pose.cos + 1.0).abs() < 1e-6, "new: half round");
    assert_eq!(helms[0].mul[3], 255);
    assert_eq!(
        helms[1].image,
        ImageKey::Tile(TileVisual::Helm.index() as u8, Heading::N)
    );
    assert!(helms[1].pose.is_unturned(), "old: as the grid stands");
    assert_eq!(helms[1].mul[3], 128, "half faded");
    for helm in helms {
        assert_near(frame_rect(helm), [90.0, 90.0, 91.0, 91.0]);
    }
}

#[test]
fn a_swinging_sprite_pivots_about_the_middle_of_its_tiles() {
    let (snapshot, _) = aboard_turned(0);
    for footprint in [(1u8, 1u8), (2, 2)] {
        let mut entity = snapshot.entities[0].clone();
        entity.position = (5, 5);
        entity.footprint = footprint;
        let n = f32::from(footprint.0);
        let middle = (5.0 + n / 2.0, 6.0 - n / 2.0);
        let distance =
            |(x, y): (f32, f32)| ((x - middle.0).powi(2) + (y - middle.1).powi(2)).sqrt();
        let settled = distance(entities::foot_point(
            &entity,
            Pose::IDENTITY,
            Pose::IDENTITY,
        ));
        let mut last = entities::foot_point(&entity, Pose::IDENTITY, Pose::IDENTITY);
        // Through a half turn, a step at a time: always as far from the
        // middle, and never a jump.
        for step in 1..=64u16 {
            let foot = entities::foot_point(&entity, Pose::IDENTITY, Pose::turn(step * 0x200));
            assert!(
                (distance(foot) - settled).abs() < 1e-4,
                "{footprint:?} step {step}"
            );
            let moved = ((foot.0 - last.0).powi(2) + (foot.1 - last.1).powi(2)).sqrt();
            assert!(moved < 0.1, "{footprint:?} step {step} jumped {moved}");
            last = foot;
        }
        // Half round, on the top of its tiles as the grid has them.
        let top = 5.0 + 1.0 - n;
        assert!((last.1 - top).abs() < 1e-4, "{footprint:?}: {last:?}");
    }
}
