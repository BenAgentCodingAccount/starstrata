//! Sprite layer tests: the order from `layers.ron`, the per-heading
//! changes, and gear showing as soon as it is equipped.

use super::*;
use crate::game::defs::Layer;
use crate::game::equipment::rules;
use crate::game::view::ThingKind;
use crate::game::world::{Item, Position};
use crate::game::GameEngine;
use crate::render::snapshot::render_entities;

/// Hard hat (13), backpack (18), wrench (1) and screwdriver (24).
const HAT: u16 = 13;
const BACKPACK: u16 = 18;
const WRENCH: u16 = 1;
const SCREWDRIVER: u16 = 24;

/// Leave the engine's items no gear pictures.
fn without_gear_art(engine: &mut GameEngine) {
    for d in &mut engine.ecs.resource_mut::<Defs>().items {
        d.worn_sprite.clear();
        d.held_sprite.clear();
    }
}

/// Give the engine's items gear pictures on just these (no files: ids only).
fn with_gear_art(engine: &mut GameEngine) {
    without_gear_art(engine);
    let mut defs = engine.ecs.resource_mut::<Defs>();
    for d in &mut defs.items {
        match d.id {
            HAT => d.worn_sprite = "entities/worn/hard_hat".into(),
            BACKPACK => d.worn_sprite = "entities/worn/backpack".into(),
            WRENCH => d.held_sprite = "entities/held/wrench".into(),
            SCREWDRIVER => d.held_sprite = "entities/held/screwdriver".into(),
            _ => {}
        }
    }
}

/// Put a new `kind` at the player's feet and pick it up (into the
/// active hand, else the other).
fn pick_up(engine: &mut GameEngine, kind: u16) -> bevy_ecs::entity::Entity {
    let player = engine.player().expect("player");
    let pos = *engine.ecs.get::<Position>(player).expect("position");
    let item = engine.spawn_with_id((pos, Item::new(kind, 1, 1)));
    rules::pick_up(&mut engine.ecs, player, item, 1).expect("picked up");
    item
}

/// The player's sprite layers in the next snapshot.
fn player_layers(engine: &GameEngine) -> Vec<SpriteId> {
    let body = SpriteRegistry::new(engine.defs())
        .id(ThingKind::Player)
        .expect("player sprite");
    let e = render_entities(engine)
        .into_iter()
        .find(|e| e.sprite == body && e.layer == 2)
        .expect("the player is drawn");
    e.layers.as_slice().to_vec()
}

fn set_heading(engine: &mut GameEngine, heading: Heading) {
    let player = engine.player().expect("player");
    *engine.ecs.get_mut::<Heading>(player).expect("heading") = heading;
}

#[test]
fn with_no_gear_art_a_character_is_just_its_body() {
    let mut engine = GameEngine::new_with_test_room();
    without_gear_art(&mut engine);
    let body = SpriteRegistry::new(engine.defs()).id(ThingKind::Player);
    assert_eq!(player_layers(&engine), vec![body.unwrap()]);
    // Things that are not characters have no layers.
    assert!(render_entities(&engine)
        .iter()
        .filter(|e| e.layer != 2)
        .all(|e| e.layers.is_empty()));
}

#[test]
fn equipping_shows_in_the_next_snapshot_in_layer_order() {
    let mut engine = GameEngine::new_with_test_room();
    with_gear_art(&mut engine);
    let sprites = |engine: &GameEngine, kind, slot| {
        SpriteRegistry::new(engine.defs())
            .gear(kind, slot)
            .expect("gear sprite")
    };
    let body = SpriteRegistry::new(engine.defs())
        .id(ThingKind::Player)
        .unwrap();
    let pack = sprites(&engine, BACKPACK, EquipSlot::Back);
    // The outfit's backpack is already worn.
    assert_eq!(player_layers(&engine), vec![body, pack]);

    let hat = pick_up(&mut engine, HAT);
    let player = engine.player().unwrap();
    rules::equip(&mut engine.ecs, player, hat, EquipSlot::Head).expect("hat on");
    let hat = sprites(&engine, HAT, EquipSlot::Head);
    assert_eq!(player_layers(&engine), vec![body, pack, hat]);

    // Held in the left hand, then the right: hands draw on top.
    pick_up(&mut engine, WRENCH);
    pick_up(&mut engine, SCREWDRIVER);
    let left = sprites(&engine, WRENCH, EquipSlot::LeftHand);
    let right = sprites(&engine, SCREWDRIVER, EquipSlot::RightHand);
    assert_eq!(player_layers(&engine), vec![body, pack, hat, left, right]);

    // Facing north the hands swap places.
    set_heading(&mut engine, Heading::N);
    assert_eq!(player_layers(&engine), vec![body, pack, hat, right, left]);
}

#[test]
fn facing_north_raises_the_back_over_the_hair() {
    let orders = LayerOrders::new(Defs::builtin());
    let at = |h: Heading, layer| {
        orders.by_heading[usize::from(h.quarter_turns())]
            .iter()
            .position(|&l| l == layer)
            .expect("in the order")
    };
    let back = Layer::Slot(EquipSlot::Back);
    assert!(at(Heading::S, back) < at(Heading::S, Layer::Hair));
    assert_eq!(at(Heading::N, back), at(Heading::N, Layer::Hair) + 1);
    let (l, r) = (
        Layer::Slot(EquipSlot::LeftHand),
        Layer::Slot(EquipSlot::RightHand),
    );
    assert!(at(Heading::S, l) < at(Heading::S, r));
    assert!(at(Heading::N, r) < at(Heading::N, l));
}

#[test]
fn layers_hold_at_most_the_full_list() {
    let mut layers = SpriteLayers::NONE;
    for id in 0..(MAX_LAYERS as SpriteId + 3) {
        layers.push(id);
    }
    assert_eq!(layers.as_slice().len(), MAX_LAYERS);
    assert!(Defs::builtin().layers.base.len() <= MAX_LAYERS);
}

#[test]
fn crew_wear_their_outfits_gear_too() {
    // The demo's engineer starts in a hard hat (outfits.ron).
    let mut engine = GameEngine::new_demo_scene();
    with_gear_art(&mut engine);
    let hat = SpriteRegistry::new(engine.defs())
        .gear(HAT, EquipSlot::Head)
        .unwrap();
    let engineer = SpriteRegistry::new(engine.defs())
        .id(ThingKind::Crew(Some(
            crate::game::routine::CrewRole::Engineer,
        )))
        .unwrap();
    let engineers: Vec<_> = render_entities(&engine)
        .into_iter()
        .filter(|e| e.sprite == engineer)
        .collect();
    assert!(!engineers.is_empty(), "an engineer on the view level");
    for e in engineers {
        assert_eq!(e.layers.as_slice()[0], engineer);
        assert!(e.layers.as_slice().contains(&hat), "{e:?}");
    }
}

#[test]
fn a_gun_in_both_hands_has_its_own_picture_and_is_under_the_body_from_behind() {
    const PISTOL: u16 = 85;
    let defs = Defs::builtin();
    let sprites = SpriteRegistry::new(defs);
    let body = sprites.id(ThingKind::Player).unwrap();
    let hand = EquipSlot::RightHand;
    let one = Gear::NONE.with(hand, Some(PISTOL));
    let both = one.with_wielded(hand);
    let drawn = |gear: &Gear, heading| {
        let orders = LayerOrders::new(defs);
        orders
            .layers(&sprites, body, heading, gear)
            .as_slice()
            .to_vec()
    };
    let (held, wielded) = (
        sprites.gear(PISTOL, hand).unwrap(),
        sprites.wielded_gear(PISTOL).unwrap(),
    );
    assert_eq!(drawn(&one, Heading::N), [body, held]);
    for heading in [Heading::S, Heading::E, Heading::W] {
        assert_eq!(drawn(&both, heading), [body, wielded], "{heading:?}");
    }
    assert_eq!(drawn(&both, Heading::N), [wielded, body]);
}
