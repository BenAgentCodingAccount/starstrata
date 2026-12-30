//! What building would do, before it is done: each thing that would be
//! planned as its ghost (`snapshot/ghosts.rs`), red where it can't go and
//! amber where it could not be used, its front blocked;
//! floor paint as it will look, outlined; and
//! for the tools that take a box a see-through square on each tile, amber
//! where something would be taken down or a blueprint cancelled. Drawn on
//! each tile's own grid.

use crate::game::blueprint::designate::Plan;
use crate::game::construction::SiteAction;
use crate::game::heading::Heading;
use crate::game::world::{Paint, Position};
use crate::game::GameEngine;
use crate::render::shots::place::layer_of;
use crate::render::snapshot::{ArtLook, Color, Ghost, RenderSnapshot};
use crate::render::sprite_registry::SpriteRegistry;
use crate::render::square::square;

/// How a tile of the preview looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewTile {
    /// It can be planned there.
    Ok,
    /// It can't.
    Blocked,
    /// Something there would be taken down, or a blueprint cancelled.
    Remove,
}

impl PreviewTile {
    /// Its fill and its outline.
    pub fn colors(self) -> (Color, Color) {
        match self {
            Self::Ok => ((90, 230, 120, 70), (120, 255, 150, 190)),
            Self::Blocked => ((240, 70, 70, 70), (255, 100, 100, 190)),
            Self::Remove => ((255, 170, 60, 70), (255, 190, 90, 190)),
        }
    }
}

/// Draw `plans`, each on its grid's layer if its level is in view.
pub fn push_plan_preview(snapshot: &mut RenderSnapshot, engine: &GameEngine, plans: &[Plan]) {
    for plan in plans {
        let ghost = plan_ghost(engine, plan);
        if let Some((layer, _)) = layer_of(snapshot, engine, plan.at) {
            layer.ghosts.push(ghost);
        }
    }
}

/// How `plan` shows.
fn plan_ghost(engine: &GameEngine, plan: &Plan) -> Ghost {
    let action = plan.action.unwrap_or(plan.wanted);
    let ghost = Ghost::planned(engine.defs(), plan.at.xy(), action, plan.facing);
    if plan.can_be_built() {
        if !plan.front_blocked {
            return ghost;
        }
        let (fill, edge) = PreviewTile::Remove.colors();
        return Ghost {
            color: (255, 200, 120, 235),
            front: Some(edge),
            fill: Some(fill),
            edge: Some(edge),
            ..ghost
        };
    }
    let (fill, edge) = PreviewTile::Blocked.colors();
    // A fixture that can't hang anywhere there has no side to show on.
    let hung = matches!(action, SiteAction::Mount { .. });
    Ghost {
        at: plan.at.xy(),
        picture: ghost.picture.filter(|_| !hung),
        color: (255, 110, 110, 235),
        front: ghost.front.map(|_| edge),
        fill: Some(fill),
        edge: Some(edge),
        ..ghost
    }
}

/// Draw `tiles`, each on its grid's layer if its level is in view.
pub fn push_build_preview(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    tiles: &[(Position, PreviewTile)],
) {
    for &(at, look) in tiles {
        let (fill, edge) = look.colors();
        if let Some((layer, _)) = layer_of(snapshot, engine, at) {
            layer.marks.extend(square(at.x, at.y, fill, edge));
        }
    }
}

/// Draw how `floors` would be painted, outlined, each on its grid's layer
/// if its level is in view.
pub fn push_paint_preview(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    floors: &[(Position, Paint)],
) {
    let defs = engine.defs();
    let sprites = SpriteRegistry::new(defs);
    let rgb = |id| defs.paint.color(id).map(|d| d.color);
    for &(at, paint) in floors {
        let Some((layer, _)) = layer_of(snapshot, engine, at) else {
            continue;
        };
        let ghost = |picture, (r, g, b): (u8, u8, u8), facing| Ghost {
            at: at.xy(),
            size: (1, 1),
            picture: Some(picture),
            color: (r, g, b, 235),
            facing: Some(facing),
            front: None,
            fill: None,
            edge: Some(PreviewTile::Ok.colors().1),
            laid: None,
            shaped: None,
            art: None,
        };
        let floor = paint.floor.and_then(rgb);
        let floor = floor.map(|c| ghost(sprites.painted_plate(), c, Heading::N));
        let marking = paint.marking.and_then(|m| {
            let picture = sprites.paint_pattern(m.pattern)?;
            Some(ghost(picture, rgb(m.color)?, m.turn))
        });
        // An emblem and words are seen whole over what is painted there.
        if let Some(art) = paint.art.and_then(|art| ArtLook::of(defs, art)) {
            layer.ghosts.push(Ghost {
                picture: None,
                art: Some(art),
                fill: Some(PreviewTile::Ok.colors().0),
                edge: None,
                ..ghost(sprites.painted_plate(), art.color, Heading::N)
            });
            continue;
        }
        layer.ghosts.extend(floor.into_iter().chain(marking));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::build_snapshot;

    #[test]
    fn a_plan_is_the_real_thing_red_where_it_cant_go() {
        use crate::game::construction::Structure;
        let engine = GameEngine::new_demo_scene();
        let mut snapshot = build_snapshot(&engine);
        snapshot.ghosts.clear();
        let here = engine.player_position().unwrap();
        let module = SiteAction::Build(Structure::MiningModule);
        let bunk = SiteAction::Build(Structure::Bunk);
        for action in [bunk, module] {
            let plans = engine.plan_line(here, here, action, None);
            push_plan_preview(&mut snapshot, &engine, &plans);
        }
        let [good, bad] = snapshot.ghosts[..] else {
            panic!("two ghosts: {:?}", snapshot.ghosts);
        };
        assert!(good.picture.is_some() && good.fill.is_none());
        assert_eq!(bad.fill, Some(PreviewTile::Blocked.colors().0));
    }

    #[test]
    fn a_machine_facing_a_wall_is_amber() {
        use crate::game::construction::Structure;
        use crate::game::world::{Heading, TileKind};
        let mut engine = GameEngine::new_with_test_room();
        let at = Position::primary(5, 5);
        engine
            .tile_map_mut()
            .set_tile(5, 6, TileKind::Wall)
            .unwrap();
        let machine = SiteAction::Build(Structure::Machine);
        let fill = |turned| plan_ghost(&engine, &engine.plan_line(at, at, machine, turned)[0]).fill;
        assert_eq!(fill(None), Some(PreviewTile::Remove.colors().0));
        assert_eq!(fill(Some(Heading::N)), None);
    }

    #[test]
    fn paint_shows_in_its_colour_the_way_it_is_turned() {
        use crate::game::engine::Brush;
        let engine = GameEngine::new_with_test_room();
        let at = Position::primary(4, 4);
        let paint = &engine.defs().paint;
        let (border, red) = (paint.patterns[0].id, &paint.colors[4]);
        let plan = engine.plan_paint(at, at, Brush::Marking(border, red.id), Heading::W);
        let mut snapshot = build_snapshot(&engine);
        push_paint_preview(&mut snapshot, &engine, &plan);
        let [ghost] = snapshot.ghosts[..] else {
            panic!("one marking: {:?}", snapshot.ghosts);
        };
        let (r, g, b) = red.color;
        assert_eq!((ghost.at, ghost.color), ((4, 4), (r, g, b, 235)));
        assert_eq!(ghost.facing, Some(Heading::W));
    }

    #[test]
    fn each_tile_in_view_gets_a_square_of_its_look() {
        let engine = GameEngine::new_demo_scene();
        let at = engine.player_position().unwrap();
        let mut snapshot = build_snapshot(&engine);
        let before = snapshot.marks.len();
        let below = Position { z: at.z - 1, ..at };
        let tiles = [(at, PreviewTile::Ok), (below, PreviewTile::Blocked)];
        push_build_preview(&mut snapshot, &engine, &tiles);
        let added = &snapshot.marks[before..];
        assert_eq!(added.len(), 5, "one square, the other level is not in view");
        assert_eq!(added[0].color, PreviewTile::Ok.colors().0);
    }
}
