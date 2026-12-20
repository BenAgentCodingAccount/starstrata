//! Where the selected people are ordered to go: a faint line from each
//! through the tiles their orders are about, first to last, with a dot on
//! each tile. Straight lines, not the way they will walk.

use crate::game::pawn_orders::OrderQueue;
use crate::game::world::Position;
use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::shots::place::{angle_of, layer_of, middle};
use crate::render::snapshot::{Color, Dab, RenderSnapshot};

const LINE_COLOR: Color = (120, 255, 140, 70);
const DOT_COLOR: Color = (120, 255, 140, 170);
/// The line's width and the dot's side, on a tile drawn large.
const LINE: i64 = TILE / 20;
const DOT: i64 = TILE / 5;
/// The fewest screen pixels each is, zoomed out.
const LINE_PIXELS: f32 = 1.0;
const DOT_PIXELS: f32 = 4.0;

/// Draw the orders of the people with `PersistId`s `selected`, under
/// people, as bright in the dark. Orders on a level not in view are left
/// out, with the lines to and from them. `zoom` is in pixels per tile.
pub fn push_order_lines(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    selected: &[u64],
    zoom: f32,
) {
    let at_least =
        |size: i64, pixels: f32| size.max((pixels / zoom.max(0.01) * TILE as f32) as i64);
    let (line, dot) = (at_least(LINE, LINE_PIXELS), at_least(DOT, DOT_PIXELS));
    for &id in selected {
        let orders = engine
            .body_by_id(id)
            .and_then(|who| engine.ecs.get::<OrderQueue>(who));
        let (Some(orders), Some(from)) = (orders, engine.person_position(id)) else {
            continue;
        };
        let mut from = in_frame(snapshot, engine, from);
        for order in &orders.orders {
            let to = in_frame(snapshot, engine, order.at());
            if let (Some(a), Some(b)) = (from, to) {
                snapshot.marks.extend(leg(a, b, line));
            }
            snapshot.marks.extend(to.map(|at| dot_at(at, dot)));
            from = to;
        }
    }
}

/// The middle of tile `at` in the view frame, if its level is in view.
fn in_frame(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    at: Position,
) -> Option<(i64, i64)> {
    let (_, pose) = layer_of(snapshot, engine, at)?;
    Some(pose.to_parent(middle(at.x), middle(at.y)))
}

/// The line from `a` to `b`; none between orders on one tile.
fn leg(a: (i64, i64), b: (i64, i64), width: i64) -> Option<Dab> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = (dx as f64).hypot(dy as f64) as i64;
    (length > 0).then(|| Dab {
        at: (a.0 + dx / 2, a.1 + dy / 2),
        size: (length, width),
        angle: angle_of(dx, dy),
        picture: None,
        color: LINE_COLOR,
        glow: false,
    })
}

/// A dot, standing on its corner.
fn dot_at(at: (i64, i64), side: i64) -> Dab {
    Dab {
        at,
        size: (side, side),
        angle: 0x2000,
        picture: None,
        color: DOT_COLOR,
        glow: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::pawn_orders::PawnOrder;
    use crate::game::world::PersistId;
    use crate::render::build_snapshot;

    /// The marks drawn for the demo's first person, given `orders` as tiles
    /// and levels away from where they stand.
    fn marks(orders: &[(i32, i32, i16)]) -> ((i64, i64), Vec<Dab>) {
        let mut engine = GameEngine::new_demo_scene();
        let who = engine.player().unwrap();
        let id = engine.ecs.get::<PersistId>(who).unwrap().0;
        let home = engine.player_position().unwrap();
        engine.release_player();
        for &(dx, dy, dz) in orders {
            let on = |v: u16, d: i32| (i32::from(v) + d) as u16;
            let to = Position::new(home.grid, on(home.x, dx), on(home.y, dy), home.z + dz);
            assert!(engine.order(who, PawnOrder::Move(to)));
        }
        let mut snapshot = build_snapshot(&engine);
        snapshot.marks.clear();
        push_order_lines(&mut snapshot, &engine, &[], 32.0);
        assert!(snapshot.marks.is_empty(), "only the selected");
        push_order_lines(&mut snapshot, &engine, &[id], 32.0);
        ((middle(home.x), middle(home.y)), snapshot.marks)
    }

    #[test]
    fn lines_join_the_orders_in_turn_with_a_dot_on_each() {
        let ((x, y), marks) = marks(&[(4, 0, 0), (4, 2, 0)]);
        let looks: Vec<_> = marks.iter().map(|m| (m.at, m.size.0, m.angle)).collect();
        let expected = [
            ((x + 2 * TILE, y), 4 * TILE, 0),
            ((x + 4 * TILE, y), DOT, 0x2000),
            ((x + 4 * TILE, y + TILE), 2 * TILE, 0x4000),
            ((x + 4 * TILE, y + 2 * TILE), DOT, 0x2000),
        ];
        assert_eq!(looks, expected);
    }

    #[test]
    fn orders_on_another_level_are_left_out_with_their_lines() {
        let ((x, y), marks) = marks(&[(1, 0, 1), (3, 0, 0)]);
        let at: Vec<_> = marks.iter().map(|m| m.at).collect();
        assert_eq!(at, [(x + 3 * TILE, y)], "one dot and no line");
    }

    #[test]
    fn nobody_with_orders_draws_nothing() {
        assert!(marks(&[]).1.is_empty());
    }
}
