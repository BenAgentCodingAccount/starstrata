//! How a selection looks: corner brackets on the tile of each selected
//! person, and the box dragged out to select several.

use crate::game::world::Position;
use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::shots::place::{layer_of, middle};
use crate::render::snapshot::{Color, Dab, RenderSnapshot};
use crate::render::ui::UiElement;

/// The brackets' colour, and that of those round what was looked for.
const RING: Color = (120, 255, 140, 255);
const FOUND: Color = (255, 255, 255, 255);
/// The box's edge and inside.
const BOX_EDGE: Color = (120, 255, 140, 220);
const BOX_FILL: Color = (120, 255, 140, 40);

/// From the middle of the tile to the middle of a bracket's line.
const REACH: i64 = TILE * 15 / 32;
/// The length of each arm of a bracket.
const ARM: i64 = TILE / 4;
/// The lines' width, on a tile drawn large.
const LINE: i64 = TILE / 16;
/// The fewest screen pixels the lines are wide, zoomed out.
const LEAST_PIXELS: f32 = 1.5;

/// Bracket the tiles of the people with `PersistId`s `selected`, on every
/// grid in view. The brackets are marks on the floor, so people are drawn
/// over them; they are as bright in the dark. `zoom` is in pixels per tile.
pub fn push_rings(snapshot: &mut RenderSnapshot, engine: &GameEngine, selected: &[u64], zoom: f32) {
    let at = selected.iter().filter_map(|&id| engine.person_position(id));
    push_brackets(snapshot, engine, at, zoom, RING);
}

/// The same round the tiles of the things `picked`.
pub fn push_picked(snapshot: &mut RenderSnapshot, engine: &GameEngine, picked: &[u64], zoom: f32) {
    let at = picked.iter().filter_map(|&id| engine.item_at(id));
    push_brackets(snapshot, engine, at, zoom, RING);
}

/// White ones round the tile `at`, where what was looked for is.
pub fn push_found(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    at: Option<Position>,
    zoom: f32,
) {
    push_brackets(snapshot, engine, at.into_iter(), zoom, FOUND);
}

fn push_brackets(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    tiles: impl Iterator<Item = Position>,
    zoom: f32,
    color: Color,
) {
    let least = (LEAST_PIXELS / zoom.max(0.01) * TILE as f32) as i64;
    let line = LINE.max(least);
    for at in tiles {
        if let Some((layer, _)) = layer_of(snapshot, engine, at) {
            layer
                .marks
                .extend(brackets(middle(at.x), middle(at.y), line, color));
        }
    }
}

/// Four corner brackets around the tile with its middle at `(x, y)`.
fn brackets(x: i64, y: i64, line: i64, color: Color) -> impl Iterator<Item = Dab> {
    let corners = [(-1, -1), (1, -1), (-1, 1), (1, 1)];
    // Each arm runs from the corner's outer edge inwards.
    let length = ARM + line / 2;
    let along = REACH + line / 2 - length / 2;
    corners.into_iter().flat_map(move |(sx, sy)| {
        let bar = |at, size| Dab {
            at,
            size,
            angle: 0,
            picture: None,
            color,
            glow: false,
        };
        [
            bar((x + sx * along, y + sy * REACH), (length, line)),
            bar((x + sx * REACH, y + sy * along), (line, length)),
        ]
    })
}

/// The box dragged between framebuffer pixels `a` and `b`.
pub fn box_elements(a: (f32, f32), b: (f32, f32)) -> Vec<UiElement> {
    let edge = |v: f32| v.round().max(0.0) as i32;
    let (left, right) = (edge(a.0.min(b.0)), edge(a.0.max(b.0)));
    let (top, bottom) = (edge(a.1.min(b.1)), edge(a.1.max(b.1)));
    let (w, h) = ((right - left).max(1) as u32, (bottom - top).max(1) as u32);
    let panel = |x: i32, y: i32, w: u32, h: u32, fill| UiElement::Panel {
        x,
        y: y as u32,
        w,
        h,
        fill,
    };
    vec![
        panel(left, top, w, h, BOX_FILL),
        panel(left, top, w, 1, BOX_EDGE),
        panel(left, bottom, w, 1, BOX_EDGE),
        panel(left, top, 1, h, BOX_EDGE),
        panel(right, top, 1, h, BOX_EDGE),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::PersistId;
    use crate::render::build_snapshot;

    fn id_of(engine: &GameEngine) -> u64 {
        let who = engine.first_person().unwrap();
        engine.ecs.get::<PersistId>(who).unwrap().0
    }

    #[test]
    fn brackets_go_on_the_layer_the_person_is_on() {
        let mut engine = GameEngine::new_demo_scene();
        engine.release_player();
        crate::game::test_support::clear_stockpiles(&mut engine);
        let id = id_of(&engine);
        let mut shown = build_snapshot(&engine);
        push_rings(&mut shown, &engine, &[id], 32.0);
        assert_eq!(shown.marks.len(), 8, "two arms a corner");

        // Aboard another grid.
        let level = engine.view_grid().transform.level + engine.view_z();
        let ship = engine.grids().iter().nth(1).unwrap();
        let (grid, z) = (ship.id, level - ship.transform.level);
        let who = engine.body_by_id(id).unwrap();
        engine
            .ecs
            .entity_mut(who)
            .insert(Position::new(grid, 2, 3, z));
        let mut shown = build_snapshot(&engine);
        push_rings(&mut shown, &engine, &[id], 32.0);
        assert!(shown.marks.is_empty());
        let layer = shown.grids.others.iter().find(|l| l.id == grid).unwrap();
        assert_eq!(layer.snapshot.marks.len(), 8);
    }

    #[test]
    fn brackets_stay_visible_zoomed_out() {
        let narrowest = |zoom: f32| {
            let mut engine = GameEngine::new_demo_scene();
            engine.release_player();
            let mut shown = build_snapshot(&engine);
            push_rings(&mut shown, &engine, &[id_of(&engine)], zoom);
            let least = shown.marks.iter().map(|m| m.size.0.min(m.size.1)).min();
            least.unwrap() as f32 / TILE as f32 * zoom
        };
        assert!(narrowest(4.0) >= 1.49);
        assert!((narrowest(64.0) - 4.0).abs() < 0.01);
    }

    #[test]
    fn a_box_is_the_same_dragged_either_way_and_stays_on_screen() {
        let there = box_elements((10.0, 20.0), (110.0, 60.0));
        assert_eq!(there, box_elements((110.0, 60.0), (10.0, 20.0)));
        assert_eq!(
            there[0],
            UiElement::Panel {
                x: 10,
                y: 20,
                w: 100,
                h: 40,
                fill: BOX_FILL
            }
        );
        let off = box_elements((-50.0, -50.0), (10.0, 10.0));
        assert!(matches!(
            off[0],
            UiElement::Panel {
                x: 0,
                y: 0,
                w: 10,
                h: 10,
                ..
            }
        ));
    }

    /// Both renderers draw marks under people; the CPU one is the reference.
    #[test]
    fn a_person_is_drawn_over_their_brackets() {
        use crate::render::graphics::camera::Camera;
        use crate::render::graphics::frame::{draw_frame_cpu, RenderAssets};
        use crate::render::graphics::framebuffer::FrameBuffer;

        let engine = GameEngine::new_demo_scene();
        let at = engine.player_position().unwrap();
        let mut shown = build_snapshot(&engine);
        let zoom = 64.0;
        push_rings(&mut shown, &engine, &[id_of(&engine)], zoom);
        let mut camera = Camera::new(320, 320);
        camera.set_zoom(zoom);
        camera.set_position(f32::from(at.x) + 0.5, f32::from(at.y) + 0.5);
        // The middle of the top left bracket's corner.
        let corner = (160.0 - REACH as f32 / TILE as f32 * zoom) as u32;
        let pixel = |shown: &RenderSnapshot| {
            let mut fb = FrameBuffer::new(320, 320).unwrap();
            draw_frame_cpu(&mut RenderAssets::new(), shown, &camera, &mut fb).unwrap();
            let p = fb.pixel(corner, corner).unwrap();
            (p.r, p.g, p.b, p.a)
        };
        // With no sprites loaded a person is a magenta square over the tile.
        assert_eq!(pixel(&shown), (255, 0, 255, 255));
        shown.entities.clear();
        assert_eq!(pixel(&shown), RING);
    }
}
