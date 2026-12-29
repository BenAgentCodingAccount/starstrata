//! The free camera keeping to one of the crew, from a click on their card
//! until anything else moves it: panning, another place looked at, another
//! level, somebody possessed. What else moves it need not say so: the
//! camera is then no longer where it was left.

use starstrata::game::grid::{GridId, TRANSFORM_UNITS_PER_TILE};
use starstrata::game::GameEngine;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::RenderBackend;

use super::camera_mode;
use super::glue::camera;
use super::state::UiState;

/// How fast it catches up: what is left shrinks by this factor of `e` a
/// second. A step of theirs is a glide and not a jerk.
const GLIDE: f32 = 9.0;
/// Closer than this, in tiles, it is there.
const THERE: f32 = 0.01;

/// A view: a grid, a level of it and the camera's place on it.
type View = (GridId, i16, (f32, f32));

/// Whom the camera follows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Following {
    /// Their `PersistId`.
    id: u64,
    /// Where the camera was left.
    left: View,
}

/// Go to the person `id` at once, and follow them from now on.
pub(super) fn start(
    id: u64,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) {
    ui.following = None;
    let Some(at) = place(id, engine) else {
        return;
    };
    if let Some(left) = look(at, engine, backend) {
        ui.pointer.view_moved();
        ui.following = Some(Following { id, left });
    }
}

/// Keep up with whom it follows, `dt` seconds after the last frame. Returns
/// whether the camera still moves.
pub(super) fn keep_up(
    dt: f32,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) -> bool {
    let Some(following) = ui.following.take() else {
        return false;
    };
    let now = camera(backend).map(|cam| view(cam, engine));
    let to = place(following.id, engine);
    let (Some(now), Some(to)) = (now.filter(|&v| v == following.left), to) else {
        return false;
    };
    let (dx, dy) = (to.2 .0 - now.2 .0, to.2 .1 - now.2 .1);
    // Onto another grid or level they went all at once, so it does too.
    let there = dx.abs().max(dy.abs()) < THERE || (now.0, now.1) != (to.0, to.1);
    let part = if there {
        1.0
    } else {
        1.0 - (-GLIDE * dt).exp()
    };
    let step = if (now.0, now.1) == (to.0, to.1) {
        (now.2 .0 + dx * part, now.2 .1 + dy * part)
    } else {
        to.2
    };
    let left = look((to.0, to.1, step), engine, backend);
    ui.following = left.map(|left| Following { left, ..following });
    // At the edge of what may be looked at it stays short of them, at rest.
    !there && left.is_some_and(|left| left != now)
}

/// Where the person `id` is.
fn place(id: u64, engine: &GameEngine) -> Option<View> {
    let (grid, z, (x, y)) = engine.whereabouts(engine.body_by_id(id)?)?;
    let tiles = |v: i64| v as f32 / TRANSFORM_UNITS_PER_TILE as f32;
    Some((grid, z, (tiles(x), tiles(y))))
}

fn view(cam: &Camera, engine: &GameEngine) -> View {
    (engine.view_grid().id, engine.view_z(), cam.position())
}

/// Look at `at`, as near as the camera may; where that is. Not with
/// somebody possessed.
fn look(at: View, engine: &mut GameEngine, backend: &mut RenderBackend) -> Option<View> {
    let (grid, z, (x, y)) = at;
    let place = starstrata::game::world::Position::new(grid, 0, 0, z);
    let cam = camera(backend)?;
    if !engine.look_at_place(place) {
        return None;
    }
    cam.set_position(x, y);
    camera_mode::settle(cam, engine);
    Some(view(cam, engine))
}

#[cfg(test)]
mod tests {
    use super::super::pictures::Shown;
    use super::*;
    use starstrata::game::world::Position;

    /// The demo seen from the free camera, and a crew member on the station.
    fn shown() -> (Shown, u64) {
        let mut s = Shown::new((1280, 720), false);
        s.free();
        let id = s.engine.roster()[2].id;
        (s, id)
    }

    fn at(s: &mut Shown) -> View {
        view(camera(&mut s.backend).unwrap(), &s.engine)
    }

    fn put(s: &mut Shown, id: u64, to: Position) {
        let who = s.engine.body_by_id(id).unwrap();
        s.engine.ecs.entity_mut(who).insert(to);
    }

    fn frames(s: &mut Shown) {
        for _ in 0..200 {
            keep_up(0.016, &mut s.engine, &mut s.backend, &mut s.ui);
        }
    }

    #[test]
    fn it_goes_there_and_glides_after_them() {
        let (mut s, id) = shown();
        start(id, &mut s.engine, &mut s.backend, &mut s.ui);
        let there = place(id, &s.engine).unwrap();
        assert_eq!(at(&mut s), there, "at once");
        let who = s.engine.body_by_id(id).unwrap();
        let was = *s.engine.ecs.get::<Position>(who).unwrap();
        put(
            &mut s,
            id,
            Position {
                x: was.x + 1,
                ..was
            },
        );
        assert!(keep_up(0.016, &mut s.engine, &mut s.backend, &mut s.ui));
        let on_the_way = at(&mut s).2 .0 - there.2 .0;
        assert!(on_the_way > 0.0 && on_the_way < 0.5, "{on_the_way}");
        frames(&mut s);
        assert_eq!(at(&mut s), place(id, &s.engine).unwrap());
        assert!(!keep_up(0.016, &mut s.engine, &mut s.backend, &mut s.ui));
        assert!(s.ui.following.is_some(), "at rest it still follows");
    }

    #[test]
    fn it_follows_onto_another_ship() {
        let (mut s, id) = shown();
        start(id, &mut s.engine, &mut s.backend, &mut s.ui);
        put(&mut s, id, Position::new(GridId(1), 5, 8, 0));
        keep_up(0.016, &mut s.engine, &mut s.backend, &mut s.ui);
        assert_eq!(at(&mut s), (GridId(1), 0, (5.5, 8.5)));
    }

    #[test]
    fn anything_else_that_moves_the_view_ends_it() {
        for case in ["pan", "level", "possessed"] {
            let (mut s, id) = shown();
            start(id, &mut s.engine, &mut s.backend, &mut s.ui);
            match case {
                "pan" => camera(&mut s.backend).unwrap().pan_screen(1.0, 0.0),
                "level" => assert!(s.engine.look_at_next_level(true)),
                _ => {
                    let who = s.engine.body_by_id(id).unwrap();
                    super::super::possession::possess(who, &mut s.engine, &mut s.ui);
                }
            }
            let before = at(&mut s);
            keep_up(0.016, &mut s.engine, &mut s.backend, &mut s.ui);
            assert_eq!(s.ui.following, None, "{case}");
            assert_eq!(at(&mut s), before, "{case}: left where it is");
        }
    }

    #[test]
    fn zooming_keeps_them_in_the_middle() {
        let (mut s, id) = shown();
        start(id, &mut s.engine, &mut s.backend, &mut s.ui);
        let before = at(&mut s);
        let corner = Some((10.0, 10.0));
        super::super::zoom::by(1.3, corner, &s.engine, &mut s.backend, &mut s.ui);
        keep_up(0.016, &mut s.engine, &mut s.backend, &mut s.ui);
        assert_eq!(at(&mut s), before);
        assert!(s.ui.following.is_some());
    }
}
