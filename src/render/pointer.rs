//! The arrow that leads the possessed person to a place
//! ([`crate::game::view::WayView`]): on a ring round them, clear of the
//! panels, or just short of the place once that is nearer. Under it, what is
//! there, how far it is, and what to do where the way leaves their level.

use crate::game::view::{Leads, WayView};
use crate::game::world::Position;
use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::graphics::camera::Camera;
use crate::render::shots::place::middle;
use crate::render::ui::shape::Shape;
use crate::render::ui::widgets::{label, text_width};
use crate::render::ui::{theme, Align, Rect, UiElement};

/// The ring's radius, in thousandths of the window's shorter side.
const RING: f32 = 0.29;
/// From the arrow's tip to its tail, and how far its head's arms reach out.
const LENGTH: f32 = 44.0;
const ARM: f32 = 20.0;
/// How far the tip stays off the place, in tiles.
const OFF: f32 = 0.7;
/// A line of the words, and the room at their sides.
const LINE_H: i32 = 22;
const SIDE: i32 = 10;

/// What the words under the arrow say of `way` to `name`.
fn words(name: &str, way: &WayView) -> [String; 2] {
    let steps = way.steps.unwrap_or(0);
    let steps = match steps {
        1 => "1 step".to_string(),
        n => format!("{n} steps"),
    };
    let next = match &way.leads {
        Leads::There => steps,
        Leads::Climb { up, level } => {
            let way = if *up { "Up" } else { "Down" };
            format!("{way} to level {level}, {steps}")
        }
        Leads::Into(grid) => format!("Into {grid}, {steps}"),
        Leads::Apart(place) => format!("{place}, no way there on foot"),
    };
    [name.to_string(), next]
}

/// Where the middle of `at`'s tile is on the screen; `None` in another sector
/// or on another level than the one in view.
fn on_screen(engine: &GameEngine, camera: &Camera, at: Position) -> Option<(f32, f32)> {
    let view = engine.view_grid();
    let grid = engine.grids().get(at.grid)?;
    let level = grid.transform.level + at.z;
    if grid.sector != view.sector || level != view.transform.level + engine.view_z() {
        return None;
    }
    let pose = grid.transform.relative_to(&view.transform);
    let (x, y) = pose.to_parent(middle(at.x), middle(at.y));
    let tiles = |v: i64| v as f32 / TILE as f32;
    Some(camera.world_to_screen(tiles(x), tiles(y)))
}

/// The arrow along `way` to `name`, and its words.
pub fn arrow(engine: &GameEngine, camera: &Camera, name: &str, way: &WayView) -> Vec<UiElement> {
    let (w, h) = camera.viewport();
    let here = engine.player_position();
    let from = here
        .and_then(|at| on_screen(engine, camera, at))
        .unwrap_or((w as f32 / 2.0, h as f32 / 2.0));
    let ring = w.min(h) as f32 * RING;
    let to = on_screen(engine, camera, way.toward);
    let off = to.map(|to| (to.0 - from.0, to.1 - from.1));
    let far = off.map_or(0.0, |(x, y)| x.hypot(y));
    let (dir, tip) = match (off, &way.leads) {
        // On the ladder itself.
        (Some(_), Leads::Climb { up, .. }) if far < 1.0 => {
            (Some((0.0, if *up { -1.0 } else { 1.0 })), ring / 2.0)
        }
        (Some((x, y)), _) if far >= 1.0 => {
            let near = (far - camera.zoom() * OFF).max(LENGTH);
            (Some((x / far, y / far)), near.min(ring))
        }
        _ => (None, ring / 2.0),
    };
    let mut out = Vec::new();
    if let Some(dir) = dir {
        out.extend(drawn(from, dir, tip));
    }
    // The words go on inwards from its tail, clear of the arrow.
    let lines = words(name, way);
    let wide = lines.iter().map(|l| text_width(l, theme::SMALL)).max();
    let (box_w, box_h) = (wide.unwrap_or(0) + 2 * SIDE, 2 * LINE_H + 6);
    let (dx, dy) = dir.unwrap_or((0.0, -1.0));
    // Beside the arrow's tip, further out: never over the person.
    let reach = box_w as f32 / 2.0 * dx.abs() + box_h as f32 / 2.0 * dy.abs() + 14.0;
    let at = (from.0 + dx * (tip + reach), from.1 + dy * (tip + reach));
    let x = at.0.round() as i32 - box_w / 2;
    let y = at.1.round() as i32 - box_h / 2;
    let x = x.clamp(0, (w as i32 - box_w).max(0));
    let y = y.clamp(0, (h as i32 - box_h).max(0));
    out.push(UiElement::Frame {
        rect: Rect::new(x, y, box_w, box_h),
        fill: theme::GLASS,
        edge: theme::EDGE,
        cut: 4,
        raised: true,
    });
    for (i, (line, color)) in lines.iter().zip([theme::TEXT, theme::TEXT_DIM]).enumerate() {
        let r = Rect::new(
            x + SIDE,
            y + 3 + i as i32 * LINE_H,
            box_w - 2 * SIDE,
            LINE_H,
        );
        out.push(label(r, Align::Centre, theme::SMALL, color, &**line));
    }
    out
}

/// An arrow from `from` towards `(dx, dy)`, its tip `tip` pixels off: white on
/// a dark rim, to be seen on any floor.
fn drawn(from: (f32, f32), (dx, dy): (f32, f32), tip: f32) -> Vec<UiElement> {
    // `along` pixels short of the tip, and `aside` of the line.
    let at = |along: f32, aside: f32| {
        let along = tip - along;
        let x = from.0 + dx * along - dy * aside;
        let y = from.1 + dy * along + dx * aside;
        (x.round() as i32, y.round() as i32)
    };
    let lines = [
        (at(LENGTH, 0.0), at(2.0, 0.0)),
        (at(ARM, ARM), at(0.0, 0.0)),
        (at(ARM, -ARM), at(0.0, 0.0)),
    ];
    let mut out = Vec::new();
    for (color, width) in [(theme::WELL, 40), (theme::TEXT, 20)] {
        out.extend(lines.iter().map(|&(a, b)| {
            let line = Shape::line(a, b, color);
            UiElement::Shape(Shape { width, ..line })
        }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(at: impl Fn(Position) -> Position) -> (Vec<UiElement>, WayView) {
        let engine = GameEngine::new_demo_scene();
        let here = engine.player_position().unwrap();
        let mut camera = Camera::new(1280, 720);
        camera.set_zoom(32.0);
        camera.set_position(f32::from(here.x) + 0.5, f32::from(here.y) + 0.5);
        let way = WayView {
            goal: at(here),
            toward: at(here),
            leads: Leads::There,
            steps: Some(12),
        };
        (arrow(&engine, &camera, "Vacuum", &way), way)
    }

    /// Where the lines of the arrow meet: its tip.
    fn tip(all: &[UiElement]) -> Option<(i32, i32)> {
        all.iter().rev().find_map(|e| match e {
            UiElement::Shape(s) => match s.kind {
                crate::render::ui::shape::Kind::Line { to, .. } => {
                    Some((s.rect.x + i32::from(to.0), s.rect.y + i32::from(to.1)))
                }
                _ => None,
            },
            _ => None,
        })
    }

    #[test]
    fn it_stays_on_the_ring_and_stops_short_of_what_is_near() {
        let ring = (720.0 * RING).round() as i32;
        let (far, _) = shown(|at| at.with_xy(at.x + 40, at.y));
        assert_eq!(tip(&far), Some((640 + ring, 360)));
        let (up, _) = shown(|at| at.with_xy(at.x, at.y - 40));
        assert_eq!(tip(&up), Some((640, 360 - ring)));
        let (near, _) = shown(|at| at.with_xy(at.x + 4, at.y));
        let x = tip(&near).unwrap().0;
        assert!(x > 640 && x < 640 + 4 * 32, "{x}");
    }

    #[test]
    fn it_says_what_is_there_and_what_to_do() {
        let (_, mut way) = shown(|at| at);
        assert_eq!(words("Fire", &way), ["Fire", "12 steps"]);
        way.leads = Leads::Climb { up: true, level: 1 };
        assert_eq!(words("Fire", &way)[1], "Up to level 1, 12 steps");
        way.leads = Leads::Apart("Titan".into());
        assert_eq!(words("Fire", &way)[1], "Titan, no way there on foot");
    }
}
