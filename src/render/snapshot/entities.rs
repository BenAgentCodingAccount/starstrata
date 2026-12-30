//! How the simulation's things are drawn as entities: the sprite of each
//! [`ThingKind`] (from the sprite keys in the defs, through
//! [`SpriteRegistry`]), its layer and its terminal glyph. The simulation
//! lists what stands where ([`GameEngine::things_on`]); only the renderer
//! knows sprites.

use crate::game::grid::GridId;
use crate::game::view::{Thing, ThingKind, Tone};
use crate::game::{Defs, GameEngine};
use crate::render::snapshot::{LayerOrders, SpriteLayers};
use crate::render::sprite_registry::{FixtureLook, SpriteRegistry};
use crate::render::RenderEntity;

/// The layer a thing is drawn on: items 0, crew and objects 1, the
/// player 2 (on top).
pub fn thing_layer(kind: ThingKind) -> u8 {
    match kind {
        ThingKind::Item(_) => 0,
        ThingKind::Crew(_) | ThingKind::Hostile | ThingKind::Decoration(_) => 1,
        ThingKind::Player => 2,
    }
}

/// Whether people walk over it: a rug, rubbish.
fn lies_flat(defs: &Defs, kind: ThingKind) -> bool {
    match kind {
        ThingKind::Decoration(k) => defs.decoration(k).is_some_and(|d| d.walkable),
        _ => false,
    }
}

/// The terminal glyph of a thing nobody possesses: `@` the player's own body `c` crew, `h` another
/// side's people, `!` items, and
/// an object the first letter of its name (`R` the reactor; `?` unknown).
pub fn thing_glyph(defs: &Defs, kind: ThingKind) -> char {
    match kind {
        ThingKind::Player => '@',
        ThingKind::Crew(_) => 'c',
        ThingKind::Hostile => 'h',
        ThingKind::Item(_) => '!',
        ThingKind::Decoration(k) => defs
            .decoration(k)
            .and_then(|d| d.name.chars().next())
            .map_or('?', |c| c.to_ascii_uppercase()),
    }
}

/// The wall fixtures of level `z` of `grid` as entities on layer 0, in
/// where-they-hang order: each on the tile in front of its wall, at the
/// heading it shines toward, lit while powered and switched on.
fn fixture_entities(
    engine: &GameEngine,
    sprites: &SpriteRegistry,
    grid: GridId,
    z: i16,
) -> Vec<RenderEntity> {
    let standing = std::cell::LazyCell::new(|| engine.standing());
    let look = |kind, lit: bool| {
        let status = engine.defs().fixture(kind).status;
        match lit {
            false => FixtureLook::Dark,
            true if !status => FixtureLook::Lit,
            true => match *standing {
                Tone::Bad => FixtureLook::Alarm,
                Tone::Warn => FixtureLook::Alert,
                Tone::Plain | Tone::Good => FixtureLook::Lit,
            },
        }
    };
    let Some(level) = engine.grids().get(grid).and_then(|g| g.level(z)) else {
        return Vec::new();
    };
    level
        .tile_map
        .fixtures()
        .iter()
        .filter_map(|(&(x, y, wall), fixture)| {
            let lit = fixture.on && level.power.fixture_powered(x, y, wall);
            sprites
                .fixture(fixture.kind, look(fixture.kind, lit))
                .map(|sprite| RenderEntity {
                    lying: None,
                    spot: Default::default(),
                    sprite,
                    glyph: FIXTURE_GLYPH,
                    position: (u32::from(x), u32::from(y)),
                    layer: 0,
                    tint: (0, 0, 0, 0),
                    heading: wall.opposite(),
                    footprint: (1, 1),
                    layers: SpriteLayers::NONE,
                })
        })
        .collect()
}

/// The terminal glyph of a wall fixture.
pub const FIXTURE_GLYPH: char = 'l';

/// Entities on level `z` of `grid`, as render data in that grid's tile
/// coordinates, sorted by layer (stable: what lies flat first, then wall
/// fixtures, then [`GameEngine::things_on`] order within a layer). The player and crew
/// carry their sprite layers (body and gear, [`SpriteLayers`]).
pub fn render_entities_on(engine: &GameEngine, grid: GridId, z: i16) -> Vec<RenderEntity> {
    let sprites = SpriteRegistry::new(engine.defs());
    let things = engine.things_on(grid, z).into_iter();
    let (flat, things): (Vec<_>, Vec<_>) = things.partition(|t| lies_flat(engine.defs(), t.kind));
    let mut entities = render_things(engine, flat);
    entities.iter_mut().for_each(|e| e.layer = 0);
    entities.extend(fixture_entities(engine, &sprites, grid, z));
    entities.extend(render_things(engine, things));
    entities.sort_by_key(|e| e.layer);
    entities
}

/// `things` as render data, in order; none for what has no sprite.
pub(super) fn render_things(engine: &GameEngine, things: Vec<Thing>) -> Vec<RenderEntity> {
    let sprites = SpriteRegistry::new(engine.defs());
    let orders = LayerOrders::new(engine.defs());
    let drawn = things.into_iter().filter_map(
        |Thing {
             kind,
             position,
             heading,
             gear,
             possessed,
             lying,
             spot,
         }| {
            sprites.id(kind).map(|sprite| RenderEntity {
                lying,
                spot,
                sprite,
                glyph: match possessed {
                    true => '@',
                    false => thing_glyph(engine.defs(), kind),
                },
                position,
                layer: match possessed {
                    true => thing_layer(ThingKind::Player),
                    false => thing_layer(kind),
                },
                tint: (0, 0, 0, 0),
                heading,
                footprint: match kind {
                    ThingKind::Decoration(k) => crate::game::objects::size(engine.defs(), k),
                    _ => (1, 1),
                },
                layers: match kind {
                    ThingKind::Player | ThingKind::Crew(_) | ThingKind::Hostile => {
                        orders.layers(&sprites, sprite, heading, &gear)
                    }
                    _ => SpriteLayers::NONE,
                },
            })
        },
    );
    drawn.collect()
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
    use crate::game::routine::CrewRole;
    use crate::render::sprite_registry::GENERIC_ITEM;
    use crate::render::SpriteId;

    /// The sprite the built-in defs draw `kind` with.
    fn sprite_of(kind: ThingKind) -> SpriteId {
        SpriteRegistry::new(Defs::builtin())
            .id(kind)
            .expect("has a sprite")
    }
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
            .filter(|e| e.sprite == sprite_of(ThingKind::Crew(None)))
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
    fn layers_and_glyphs_by_kind() {
        let defs = Defs::builtin();
        assert_eq!(thing_layer(ThingKind::Item(1)), 0);
        assert_eq!(thing_layer(ThingKind::Crew(None)), 1);
        assert_eq!(thing_layer(ThingKind::Player), 2);
        assert_eq!(thing_glyph(defs, ThingKind::Player), '@');
        assert_eq!(thing_glyph(defs, ThingKind::Crew(None)), 'c');
        assert_eq!(thing_glyph(defs, ThingKind::Item(7)), '!');
        assert_eq!(thing_glyph(defs, ThingKind::Decoration(1)), 'R');
        assert_eq!(thing_glyph(defs, ThingKind::Decoration(99)), '?');
    }

    #[test]
    fn render_entities_uses_item_sprite_by_type() {
        // Item type 3 (Battery) renders as the battery sprite.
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
            sprites.contains(&sprite_of(ThingKind::Item(3))),
            "battery renders as the battery sprite"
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
        engine.spawn_with_id((pos, crate::game::Item::new(9999, 1, 1)));
        let sprites: Vec<u32> = render_entities(&engine)
            .iter()
            .filter(|e| e.layer == 0)
            .map(|e| e.sprite)
            .collect();
        assert!(
            sprites.contains(&GENERIC_ITEM),
            "unknown item renders as the generic item"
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
            crate::game::world::CrewRole(CrewRole::Engineer),
        ));
        let sprites: Vec<u32> = render_entities(&engine)
            .iter()
            .filter(|e| e.layer == 1)
            .map(|e| e.sprite)
            .collect();
        assert!(
            sprites.contains(&sprite_of(ThingKind::Crew(Some(CrewRole::Engineer)))),
            "engineer crew renders as the engineer sprite"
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
            sprites.contains(&sprite_of(ThingKind::Crew(None))),
            "role-less crew renders as the crew sprite"
        );
    }
}
