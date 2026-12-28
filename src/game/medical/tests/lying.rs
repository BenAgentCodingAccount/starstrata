//! Tests of lying down: resting, crawling, what can be done lying, beds,
//! and who lies on a tile.

use super::*;
use crate::game::world::{MoveIntent, StepCooldown, TileKind};

fn rest(engine: &mut GameEngine, down: bool) {
    engine.enqueue(PlayerCommand::Rest { down });
    engine.tick();
}

#[test]
fn resting_lies_you_down_until_you_get_up() {
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    assert!(!is_lying(&engine.ecs, player));
    rest(&mut engine, true);
    assert!(engine.resting(player) && is_lying(&engine.ecs, player));
    assert_eq!(engine.rest_toggle(), PlayerCommand::Rest { down: false });
    rest(&mut engine, false);
    assert!(!is_lying(&engine.ecs, player));
}

#[test]
fn lying_you_crawl() {
    let mut engine = engine_with_test_room();
    let player = engine.player().unwrap();
    rest(&mut engine, true);
    engine.enqueue_move(MoveIntent::left());
    engine.tick();
    assert_eq!(
        player_pos(&engine),
        crate::game::world::Position::primary(4, 5)
    );
    let wait = engine.ecs.get::<StepCooldown>(player).map(|c| c.0);
    assert_eq!(wait, Some(def().lying_step_ticks));
}

#[test]
fn lying_you_cannot_work_but_can_treat_yourself() {
    use crate::game::medical::lying::allowed_lying;
    assert!(!allowed_lying(&PlayerCommand::Interact));
    assert!(!allowed_lying(&PlayerCommand::Pull { target: Some(1) }));
    let own = PlayerCommand::Treat {
        item: 1,
        part: BodyPart::Chest,
        patient: None,
    };
    assert!(allowed_lying(&own));
    let other = PlayerCommand::Treat {
        item: 1,
        part: BodyPart::Chest,
        patient: Some(2),
    };
    assert!(!allowed_lying(&other));
    assert!(allowed_lying(&PlayerCommand::Rest { down: false }));
    // In the game: a tile use while lying is dropped.
    let mut engine = GameEngine::new_demo_scene();
    rest(&mut engine, true);
    engine.enqueue(PlayerCommand::Interact);
    engine.tick();
    assert!(engine
        .ecs
        .resource::<crate::game::orders::TickCommands>()
        .0
        .is_empty());
}

#[test]
fn a_medical_bed_heals_faster_than_a_bunk_but_only_lying_in_it() {
    let mut engine = engine_with_test_room();
    let player = engine.player().unwrap();
    let at = player_pos(&engine);
    engine
        .tile_map_mut()
        .set_tile(at.x, at.y, TileKind::MedicalBed)
        .expect("a tile of the room");
    let bed = |engine: &GameEngine| {
        crate::game::medical::lying::bed_of(&engine.ecs, engine.grids(), player)
    };
    assert_eq!(bed(&engine), life::Bed::No, "standing on it");
    rest(&mut engine, true);
    assert_eq!(bed(&engine), life::Bed::Medical);
    let def = def();
    assert!(def.heal.medical_bed_per_tick > def.heal.bed_per_tick);
    let air = exposure::Exposure {
        breath_ok: true,
        ..Default::default()
    };
    let mut body = Body::default();
    body.hurt(&def, DamageKind::Burn, Some(BodyPart::Chest), 1000);
    life::live(rules(&def), &mut body, &air, life::Bed::Medical, 0);
    assert_eq!(
        body.part(BodyPart::Chest).burn,
        1000 - def.heal.medical_bed_per_tick
    );
}

#[test]
fn who_lies_on_a_tile_is_found_and_lying_lets_go_of_a_pull() {
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    let at = player_pos(&engine);
    assert_eq!(lying_on(&engine.ecs, at), None);
    engine
        .ecs
        .entity_mut(player)
        .insert(crate::game::pull::Pulling(1));
    rest(&mut engine, true);
    assert_eq!(lying_on(&engine.ecs, at), Some(player));
    assert!(engine
        .ecs
        .get::<crate::game::pull::Pulling>(player)
        .is_none());
    let look = engine.look_at(at.x, at.y).unwrap();
    let id = engine
        .ecs
        .get::<crate::game::world::PersistId>(player)
        .unwrap()
        .0;
    assert_eq!(look.lying, Some(id));
}

#[test]
fn in_a_bed_the_head_is_on_the_pillow_however_the_bed_is_turned() {
    use crate::game::heading::Heading;
    let mut engine = engine_with_test_room();
    let player = engine.player().unwrap();
    let at = player_pos(&engine);
    assert_eq!(head_of(&engine.ecs, engine.grids(), player), None);
    rest(&mut engine, true);
    let head = |e: &GameEngine| head_of(&e.ecs, e.grids(), player);
    assert_eq!(head(&engine), Some(Heading::E), "on the floor");
    for kind in [TileKind::Bunk, TileKind::MedicalBed] {
        for facing in Heading::ALL {
            let map = engine.tile_map_mut();
            map.set_tile(at.x, at.y, kind).unwrap();
            map.set_heading(at.x, at.y, facing).unwrap();
            assert_eq!(head(&engine), Some(facing.opposite()), "{kind:?}");
        }
    }
}
