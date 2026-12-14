//! Sprite layers in the frame quads: a character's layers draw bottom to
//! top on its foot, and layers with no images add nothing.

use super::*;
use crate::game::GameEngine;
use crate::render::graphics::heading_images::HeadingImages;
use crate::render::graphics::sprite_loader::Sprite;
use crate::render::graphics::sprite_renderer::SpriteDef;
use crate::render::snapshot::{build_snapshot, SpriteId, SpriteLayers};

/// A sprite id no defs use.
const GEAR: SpriteId = 9_000;
/// Another, never registered.
const MISSING: SpriteId = 9_001;

fn no_glyphs(_: u64) -> bool {
    false
}

/// The test room's first entity alone, with its body registered, and a
/// camera on it.
fn one_entity() -> (RenderAssets, RenderSnapshot, Camera) {
    let engine = GameEngine::new_with_test_room();
    let mut snapshot = build_snapshot(&engine);
    snapshot.entities.truncate(1);
    let mut assets = RenderAssets::new();
    let white = Sprite::new_test(16, 24, 255, 255, 255, 255);
    let body = snapshot.entities[0].sprite;
    assets
        .sprites
        .register_images(body, HeadingImages::single(white), SpriteDef::default());
    let (ex, ey) = snapshot.entities[0].position;
    let mut camera = Camera::new(320, 240);
    camera.set_zoom(20.0);
    camera.set_position(ex as f32 + 0.5, ey as f32 + 0.5);
    (assets, snapshot, camera)
}

fn layers(ids: &[SpriteId]) -> SpriteLayers {
    let mut out = SpriteLayers::NONE;
    for &id in ids {
        out.push(id);
    }
    out
}

fn quads(assets: &mut RenderAssets, snapshot: &RenderSnapshot, camera: &Camera) -> Vec<Quad> {
    build_frame(assets, snapshot, camera, &no_glyphs)
        .unwrap()
        .quads
}

#[test]
fn layers_with_no_images_add_no_quads() {
    let (mut assets, mut snapshot, camera) = one_entity();
    let plain = quads(&mut assets, &snapshot, &camera);
    let body = snapshot.entities[0].sprite;
    snapshot.entities[0].layers = layers(&[body, MISSING]);
    assert_eq!(quads(&mut assets, &snapshot, &camera), plain);
}

#[test]
fn layers_draw_bottom_to_top_on_the_same_foot() {
    let (mut assets, mut snapshot, camera) = one_entity();
    let body = snapshot.entities[0].sprite;
    let red = Sprite::new_test(16, 24, 255, 0, 0, 255);
    assets
        .sprites
        .register_images(GEAR, HeadingImages::single(red), SpriteDef::default());
    snapshot.entities[0].layers = layers(&[body, MISSING, GEAR]);
    let all = quads(&mut assets, &snapshot, &camera);
    let n = all.len();
    let (under, over) = (&all[n - 2], &all[n - 1]);
    assert_eq!(under.image, ImageKey::Entity(body, Heading::S));
    assert_eq!(over.image, ImageKey::Entity(GEAR, Heading::S));
    assert_eq!((under.rect, under.pose), (over.rect, over.pose));
}
