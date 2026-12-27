//! A mark beside the head of anyone unhappy or asleep: amber in a bad mood,
//! red near breaking or broken down, a blue "z" for the sleeping. Screen-sized, and none where the possessed person
//! can't see.

use crate::game::view::MoodMark;
use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::graphics::camera::Camera;
use crate::render::snapshot::RenderSnapshot;
use crate::render::ui::widgets::label;
use crate::render::ui::{theme, Align, Rect, UiElement};

/// How wide a mark is, in pixels.
const SIZE: i32 = 18;

/// Put the marks on `snapshot`, under what UI comes after.
pub fn push_mood_marks(snapshot: &mut RenderSnapshot, engine: &GameEngine, camera: &Camera) {
    let sight = snapshot.grids.sight.as_ref();
    let tile = |v: i64| v.div_euclid(TILE) as i32;
    let seen =
        |&(at, _): &((i64, i64), MoodMark)| sight.is_none_or(|s| s.sees(tile(at.0), tile(at.1)));
    let unhappy = engine.unhappy_in_view().into_iter().filter(seen);
    let marks: Vec<UiElement> = unhappy.flat_map(|(at, m)| mark(at, m, camera)).collect();
    snapshot.ui.extend(marks);
}

/// The mark of someone whose tile's middle is `at`; nothing off the screen.
fn mark(at: (i64, i64), mark: MoodMark, camera: &Camera) -> Vec<UiElement> {
    let tiles = |v: i64| v as f32 / TILE as f32;
    let (x, y) = camera.world_to_screen(tiles(at.0), tiles(at.1));
    let zoom = camera.zoom();
    // Right of the head, clear of a job's bar above it.
    let left = (x + zoom * 0.32).round() as i32;
    let top = (y - zoom * 0.95).round() as i32;
    let (win_w, win_h) = camera.viewport();
    if left < 0 || top < 0 || left + SIZE > win_w as i32 || top + SIZE > win_h as i32 {
        return Vec::new();
    }
    let (fill, sign) = match mark {
        MoodMark::Unhappy => (theme::WARN, "!"),
        MoodMark::Breaking => (theme::BAD, "!"),
        MoodMark::Asleep => (theme::PERSON, "z"),
    };
    let r = Rect::new(left, top, SIZE, SIZE);
    vec![
        UiElement::Frame {
            rect: r,
            fill,
            edge: theme::WINDOW,
            cut: SIZE as u32 / 2,
            raised: false,
        },
        label(r, Align::Centre, theme::SMALL, theme::WINDOW, sign),
    ]
}
