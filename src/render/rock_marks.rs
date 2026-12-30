//! Rock marked to be mined, outlined as the ship's displays draw: one bright
//! line round all that lie together, glowing, and the rock pointed at. Only
//! at the helm of a ship in mining mode.

use crate::game::world::Position;
use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::shots::place::{layer_of, middle, seen_from};
use crate::render::snapshot::{Color, Dab, RenderSnapshot};
use crate::render::square::square;

/// The line and the glow round it, each its width and colour, and the fill.
const LINE: (i64, Color) = (TILE / 14, (90, 195, 255, 255));
const GLOW: [(i64, Color); 2] = [
    (TILE / 6, (70, 180, 255, 70)),
    (TILE / 3, (70, 180, 255, 34)),
];
const FILL: Color = (70, 180, 255, 44);
/// What is pointed at.
const POINTED: (Color, Color) = ((190, 236, 255, 26), (190, 236, 255, 170));

/// The sides of a tile, and where the line along each lies.
const SIDES: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// Put the marks on `snapshot`, and an outline on the rock `pointed` at.
pub fn push_rock_marks(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    pointed: Option<Position>,
) {
    let marked = engine.marked_rock();
    let is_marked = |at: Position, (dx, dy): (i32, i32)| {
        let x = u16::try_from(i32::from(at.x) + dx).ok();
        let y = u16::try_from(i32::from(at.y) + dy).ok();
        x.zip(y)
            .is_some_and(|(x, y)| marked.contains(&at.with_xy(x, y)))
    };
    let mut shown = Vec::new();
    for &at in &marked {
        let Some((_, pose)) = layer_of(snapshot, engine, at) else {
            continue;
        };
        let open = SIDES.into_iter().filter(|&side| !is_marked(at, side));
        let lines = open.flat_map(|side| {
            GLOW.into_iter()
                .chain([LINE])
                .map(move |l| edge(at, side, l))
        });
        let fill = dab((middle(at.x), middle(at.y)), (TILE, TILE), FILL);
        shown.extend(
            std::iter::once(fill)
                .chain(lines)
                .map(|d| seen_from(pose, d)),
        );
    }
    if let Some(at) = pointed {
        if let Some((_, pose)) = layer_of(snapshot, engine, at) {
            let outline = square(at.x, at.y, POINTED.0, POINTED.1);
            shown.extend(outline.map(|d| seen_from(pose, d)));
        }
    }
    snapshot.shots.extend(shown);
}

/// The line along the side `(dx, dy)` of the tile `at`.
fn edge(at: Position, (dx, dy): (i32, i32), (wide, color): (i64, Color)) -> Dab {
    let on = |v: u16, d: i32| middle(v) + i64::from(d) * TILE / 2;
    let long = TILE + wide;
    let size = if dx == 0 { (long, wide) } else { (wide, long) };
    dab((on(at.x, dx), on(at.y, dy)), size, color)
}

fn dab(at: (i64, i64), size: (i64, i64), color: Color) -> Dab {
    Dab {
        at,
        size,
        angle: 0,
        picture: None,
        color,
        glow: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::demo_scene::SHUTTLE_HELM;
    use crate::game::world::{Heading, Piloting, TileKind, TileMap};
    use crate::game::{GridId, GridTransform};

    #[test]
    fn marks_that_touch_share_one_line_and_show_only_in_mining_mode() {
        let mut engine = GameEngine::new_demo_scene();
        let ship = GridId(1);
        let player = engine.player().unwrap();
        let (x, y) = SHUTTLE_HELM;
        engine.ecs.entity_mut(player).insert((
            Position::new(ship, x, y + 1, 0),
            Heading::N,
            Piloting::new(ship, 0, SHUTTLE_HELM),
        ));
        let grids = engine.grids_mut();
        let pose = grids.get(ship).unwrap().transform;
        let mut map = TileMap::filled(2, 1, TileKind::AsteroidRock);
        map.mark(0, 0, true);
        map.mark(1, 0, true);
        let at = GridTransform {
            x: pose.x + 20 * TILE,
            ..pose
        };
        let rock = grids.spawn_grid(map, at, true);
        let point = (20 * TILE + TILE / 2, TILE / 2);
        assert_eq!(engine.rock_at(point), Some(Position::new(rock, 0, 0, 0)));
        assert_eq!(engine.rock_at((3 * TILE, 3 * TILE)), None, "the ship's");
        let shown = |engine: &GameEngine| {
            let mut snapshot = crate::render::build_snapshot(engine);
            push_rock_marks(&mut snapshot, engine, None);
            snapshot.shots.iter().filter(|d| d.color == LINE.1).count()
        };
        assert_eq!(shown(&engine), 0);
        engine.grids_mut().get_mut(ship).unwrap().mining_on = true;
        assert_eq!(shown(&engine), 6, "round both");
        let lines = engine.rock_lines(Position::new(rock, 0, 0, 0));
        assert_eq!(lines[0], "Plain rock");
        assert!(lines[1].starts_with("Holds: 2 Iron Ore"), "{lines:?}");
    }
}
