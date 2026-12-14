//! How the simulation's things are drawn as entities: the sprite of each
//! [`ThingKind`] and its layer. The simulation lists what stands where
//! ([`GameEngine::things_on`]); only the renderer knows sprites.

use crate::game::grid::GridId;
use crate::game::routine::CrewRole;
use crate::game::view::{Thing, ThingKind};
use crate::game::GameEngine;
use crate::render::RenderEntity;

/// Sprite IDs for entity types, matching the registration order in
/// `SpriteRenderer::register_default_sprites` (player=2, crew=3, item=4,
/// reactor=5, wrench=6, ration=7, battery=8, engineer=9, quartermaster=10).
///
/// Tiles are not drawn as entity sprites: they have tile visuals of their
/// own (`TileVisual`).
pub const PLAYER_SPRITE: u32 = 2;

pub const CREW_SPRITE: u32 = 3;

pub const ITEM_SPRITE: u32 = 4;

pub const REACTOR_SPRITE: u32 = 5;

pub const WRENCH_SPRITE: u32 = 6;

pub const RATION_SPRITE: u32 = 7;

pub const BATTERY_SPRITE: u32 = 8;

pub const ENGINEER_SPRITE: u32 = 9;

pub const QUARTERMASTER_SPRITE: u32 = 10;

/// Sprite IDs for the construction materials added in #121, following the
/// existing item sprite ids (wrench=6, ration=7, battery=8).
pub const STEEL_SHEET_SPRITE: u32 = 11;

pub const CABLE_COIL_SPRITE: u32 = 12;

pub const MACHINE_PARTS_SPRITE: u32 = 13;

/// Returns the sprite ID for an item of the given type.
/// Wrench (1), ration (2) and battery (3) get dedicated sprites, and so do
/// the construction materials (4 to 6); anything else falls back to the
/// generic `ITEM_SPRITE`.
pub fn item_sprite(item_type_id: u16) -> u32 {
    match item_type_id {
        1 => WRENCH_SPRITE,
        2 => RATION_SPRITE,
        3 => BATTERY_SPRITE,
        4 => STEEL_SHEET_SPRITE,
        5 => CABLE_COIL_SPRITE,
        6 => MACHINE_PARTS_SPRITE,
        _ => ITEM_SPRITE,
    }
}

/// The decoration kind drawn as the reactor.
const REACTOR_KIND: u16 = 1;

/// The sprite and layer a thing is drawn with, or `None` for a thing with
/// no sprite (a decoration other than the reactor). Layers: items 0, crew
/// and the reactor 1, the player 2 (on top).
pub fn thing_sprite(kind: ThingKind) -> Option<(u32, u8)> {
    match kind {
        ThingKind::Player => Some((PLAYER_SPRITE, 2)),
        ThingKind::Crew(role) => Some((
            match role {
                Some(CrewRole::Engineer) => ENGINEER_SPRITE,
                Some(CrewRole::Quartermaster) => QUARTERMASTER_SPRITE,
                None => CREW_SPRITE,
            },
            1,
        )),
        ThingKind::Decoration(REACTOR_KIND) => Some((REACTOR_SPRITE, 1)),
        ThingKind::Decoration(_) => None,
        ThingKind::Item(item_type_id) => Some((item_sprite(item_type_id), 0)),
    }
}

/// Entities on level `z` of `grid`, as render data in that grid's tile
/// coordinates, sorted by layer (stable: in [`GameEngine::things_on`]
/// order within a layer).
pub fn render_entities_on(engine: &GameEngine, grid: GridId, z: i16) -> Vec<RenderEntity> {
    let mut entities: Vec<RenderEntity> = engine
        .things_on(grid, z)
        .into_iter()
        .filter_map(
            |Thing {
                 kind,
                 position,
                 heading,
             }| {
                thing_sprite(kind).map(|(sprite, layer)| RenderEntity {
                    sprite,
                    position,
                    layer,
                    tint: (0, 0, 0, 0),
                    heading,
                    footprint: match kind {
                        ThingKind::Decoration(k) => crate::game::objects::size(engine.defs(), k),
                        _ => (1, 1),
                    },
                })
            },
        )
        .collect();
    entities.sort_by_key(|e| e.layer);
    entities
}

/// Entities on the view level ([`GameEngine::view_grid`] at
/// [`GameEngine::view_z`]).
pub fn render_entities(engine: &GameEngine) -> Vec<RenderEntity> {
    let (grid, z) = (engine.view_grid().id, engine.view_z());
    render_entities_on(engine, grid, z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::{Heading, MoveSpeed, OpenedDoor, Path, Position, StepCooldown};

    #[test]
    fn demo_scene_entities_stand_on_non_blocked_tiles() {
        let engine = GameEngine::new_demo_scene();
        let entities = render_entities(&engine);

        for entity in &entities {
            let (x, y) = entity.position;
            let blocked = engine.tile_map().is_blocked(x as u16, y as u16);
            assert!(
                !blocked,
                "entity at ({}, {}) with sprite {} stands on blocked tile",
                x, y, entity.sprite
            );
        }
    }

    #[test]
    fn render_entities_carry_their_heading() {
        let mut engine = GameEngine::new_with_test_room();

        // Each entity's heading picks its image when drawn.
        crate::game::spawn_with_id(
            &mut engine.ecs,
            (
                Position::primary(3, 5),
                crate::game::test_room::Crew,
                Path(vec![]),
                MoveSpeed { ticks_per_step: 1 },
                StepCooldown(0),
                OpenedDoor(Vec::new()),
                Heading::W,
            ),
        );
        // A second crew member, facing east.
        crate::game::spawn_with_id(
            &mut engine.ecs,
            (
                Position::primary(7, 5),
                crate::game::test_room::Crew,
                Path(vec![]),
                MoveSpeed { ticks_per_step: 1 },
                StepCooldown(0),
                OpenedDoor(Vec::new()),
                Heading::E,
            ),
        );

        let entities = render_entities(&engine);
        let mut crew: Vec<_> = entities
            .iter()
            .filter(|e| e.sprite == CREW_SPRITE)
            .collect();
        assert_eq!(
            crew.len(),
            2,
            "both crew members should appear in render output"
        );
        crew.sort_by_key(|e| e.position);
        assert_eq!(crew[0].position, (3, 5));
        assert_eq!(crew[0].heading, Heading::W);
        assert_eq!(crew[1].position, (7, 5));
        assert_eq!(crew[1].heading, Heading::E);
    }

    #[test]
    fn item_sprite_maps_item_types() {
        assert_eq!(item_sprite(1), WRENCH_SPRITE);
        assert_eq!(item_sprite(2), RATION_SPRITE);
        assert_eq!(item_sprite(3), BATTERY_SPRITE);
        assert_eq!(item_sprite(99), ITEM_SPRITE);
        assert_eq!(item_sprite(0), ITEM_SPRITE);
    }

    #[test]
    fn render_entities_uses_item_sprite_by_type() {
        // Item type 3 (Battery) renders as BATTERY_SPRITE.
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().expect("player");
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((pos, crate::game::Item::new(3, 1, 5)));
        let sprites: Vec<u32> = render_entities(&engine)
            .iter()
            .filter(|e| e.layer == 0)
            .map(|e| e.sprite)
            .collect();
        assert!(
            sprites.contains(&BATTERY_SPRITE),
            "battery renders as BATTERY_SPRITE"
        );
    }

    #[test]
    fn render_entities_unknown_item_type_falls_back_to_item_sprite() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().expect("player");
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((pos, crate::game::Item::new(99, 1, 1)));
        let sprites: Vec<u32> = render_entities(&engine)
            .iter()
            .filter(|e| e.layer == 0)
            .map(|e| e.sprite)
            .collect();
        assert!(
            sprites.contains(&ITEM_SPRITE),
            "unknown item renders as ITEM_SPRITE"
        );
    }

    #[test]
    fn render_entities_crew_engineer_uses_engineer_sprite() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().expect("player");
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((
            pos,
            crate::game::test_room::Crew,
            crate::game::world::CrewRole(crate::game::routine::CrewRole::Engineer),
        ));
        let sprites: Vec<u32> = render_entities(&engine)
            .iter()
            .filter(|e| e.layer == 1)
            .map(|e| e.sprite)
            .collect();
        assert!(
            sprites.contains(&ENGINEER_SPRITE),
            "engineer crew renders as ENGINEER_SPRITE"
        );
    }

    #[test]
    fn render_entities_crew_without_role_uses_crew_sprite() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().expect("player");
        let pos = engine
            .ecs
            .get::<Position>(player)
            .copied()
            .expect("player position");
        engine.spawn_with_id((pos, crate::game::test_room::Crew));
        let sprites: Vec<u32> = render_entities(&engine)
            .iter()
            .filter(|e| e.layer == 1)
            .map(|e| e.sprite)
            .collect();
        assert!(
            sprites.contains(&CREW_SPRITE),
            "role-less crew renders as CREW_SPRITE"
        );
    }
}
