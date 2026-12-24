//! Sprite layers in the CPU renderer: with no gear art a character draws
//! exactly as it did before layers; gear with art draws over the body.

use super::*;
use crate::game::defs::Defs;
use crate::game::equipment::EquipSlot;
use crate::game::view::ThingKind;
use crate::game::GameEngine;
use crate::render::graphics::camera::Camera;
use crate::render::graphics::sprite_loader::Sprite;
use crate::render::snapshot::{build_snapshot, RenderSnapshot, SpriteLayers};
use crate::render::sprite_registry::SpriteRegistry;

/// The outfit's backpack (18) gets the only gear picture key; no file has
/// it.
const BACKPACK: u16 = 18;

const NO_FILE: &str = "entities/worn/no_such_file";

/// The test room with the backpack's worn key set, its snapshot (lighting
/// off) and a camera on the player.
fn scene() -> (GameEngine, RenderSnapshot, Camera) {
    let mut engine = GameEngine::new_with_test_room();
    for d in &mut engine.ecs.resource_mut::<Defs>().items {
        d.worn_sprite.clear();
        d.held_sprite.clear();
        if d.id == BACKPACK {
            d.worn_sprite = NO_FILE.into();
        }
    }
    let mut snapshot = build_snapshot(&engine);
    snapshot.lighting_enabled = false;
    let (px, py) = snapshot.player_position.expect("player");
    let mut camera = Camera::new(160, 160);
    camera.set_zoom(32.0);
    camera.set_position(px as f32 + 0.5, py as f32 + 0.5);
    (engine, snapshot, camera)
}

/// The renderer with every sprite the defs name, from the real assets.
fn real_sprites(defs: &Defs) -> SpriteRenderer {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/sprites");
    let mut renderer = SpriteRenderer::new();
    let warnings = renderer.register_def_sprites(&dir, defs);
    // Only the gear picture with no file is missing, and it warns once.
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains(NO_FILE));
    renderer
}

fn draw(renderer: &SpriteRenderer, snapshot: &RenderSnapshot, camera: &Camera) -> Vec<u8> {
    let mut fb = FrameBuffer::new(160, 160).unwrap();
    renderer.draw(snapshot, camera, &mut fb).unwrap();
    fb.as_bytes().to_vec()
}

#[test]
fn with_no_gear_art_layers_draw_pixel_identical_to_no_layers() {
    let (engine, snapshot, camera) = scene();
    let renderer = real_sprites(engine.defs());
    let pack = SpriteRegistry::new(engine.defs())
        .gear(BACKPACK, EquipSlot::Back)
        .unwrap();
    assert!(
        snapshot
            .entities
            .iter()
            .any(|e| e.sprites().contains(&pack)),
        "the player's layers name the backpack"
    );
    let mut plain = snapshot.clone();
    for e in &mut plain.entities {
        e.layers = SpriteLayers::NONE;
    }
    let layered = draw(&renderer, &snapshot, &camera);
    assert!(layered.iter().any(|&b| b != 0), "something is drawn");
    assert_eq!(layered, draw(&renderer, &plain, &camera));
}

#[test]
fn gear_with_art_draws_over_the_body() {
    let (engine, snapshot, camera) = scene();
    let mut renderer = real_sprites(engine.defs());
    let pack = SpriteRegistry::new(engine.defs())
        .gear(BACKPACK, EquipSlot::Back)
        .unwrap();
    let before = draw(&renderer, &snapshot, &camera);
    // A solid red "backpack" the size of a character.
    let red = Sprite::new_test(16, 24, 255, 0, 0, 255);
    let character = renderer
        .sprite(
            SpriteRegistry::new(engine.defs())
                .id(ThingKind::Player)
                .unwrap(),
        )
        .unwrap()
        .1;
    renderer.register_sprite_with_def(pack, red, character);
    let after = draw(&renderer, &snapshot, &camera);
    assert_ne!(before, after);
    // The camera is on the player: the middle of its tile is the gear's.
    let mut fb = FrameBuffer::new(160, 160).unwrap();
    renderer.draw(&snapshot, &camera, &mut fb).unwrap();
    let mid = fb.pixel(80, 80).unwrap();
    assert_eq!((mid.r, mid.g, mid.b), (255, 0, 0));
}
