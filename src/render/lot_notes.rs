//! Small notes that rise from a drill as ore comes in: "+7 Copper Ore".

use crate::game::mining::{Lot, LOT_SHOWS};
use crate::game::GameEngine;
use crate::game::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::render::graphics::camera::Camera;
use crate::render::shots::place::{layer_of, middle};
use crate::render::snapshot::RenderSnapshot;
use crate::render::ui::widgets::{label, text_width};
use crate::render::ui::{filled, theme, Align, Rect, UiElement};

/// How far a note rises, and how tall it is, in pixels.
const RISE: f32 = 46.0;
const HIGH: i32 = 18;

/// Put the notes on `snapshot`, under what UI comes after.
pub fn push_lot_notes(snapshot: &mut RenderSnapshot, engine: &GameEngine, camera: &Camera) {
    let lots = engine.recent_lots();
    let notes: Vec<UiElement> = lots
        .iter()
        .flat_map(|lot| note(snapshot, engine, lot, camera))
        .collect();
    snapshot.ui.extend(notes);
}

/// The note of `lot`; nothing for one whose drill is not in view.
fn note(
    snapshot: &mut RenderSnapshot,
    engine: &GameEngine,
    lot: &Lot,
    camera: &Camera,
) -> Vec<UiElement> {
    let Some((_, pose)) = layer_of(snapshot, engine, lot.module) else {
        return Vec::new();
    };
    let (x, y) = pose.to_parent(middle(lot.module.x), middle(lot.module.y));
    let tiles = |v: i64| v as f32 / TILE as f32;
    let (x, y) = camera.world_to_screen(tiles(x), tiles(y));
    let age = engine.tick_count().saturating_sub(lot.tick).min(LOT_SHOWS);
    let gone = age as f32 / LOT_SHOWS as f32;
    let says = format!("+{} {}", lot.count, engine.defs().item_name(lot.ore));
    let wide = text_width(&says, theme::SMALL) + 12;
    let top = y - camera.zoom() * 0.5 - RISE * gone;
    let r = Rect::new(x as i32 - wide / 2, top as i32 - HIGH, wide, HIGH);
    // It fades over its last third.
    let left = ((1.0 - gone) * 3.0).min(1.0);
    let faded = |(r, g, b, a): theme::Rgba| (r, g, b, (f32::from(a) * left) as u8);
    vec![
        filled(r, faded(theme::READOUT)),
        label(
            r,
            Align::Centre,
            theme::SMALL,
            faded(theme::HEAT_BRIGHT),
            says,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::mining::RecentLots;
    use crate::game::world::Position;

    #[test]
    fn a_note_rises_from_the_drill() {
        let mut engine = GameEngine::new_demo_scene();
        let module = Position::new(engine.view_grid().id, 5, 5, engine.view_z());
        let camera = Camera::new(1280, 720);
        let mut shown = |tick| {
            engine.ecs.insert_resource(RecentLots(vec![Lot {
                module,
                ore: 147,
                count: 7,
                tick: 0,
            }]));
            engine
                .ecs
                .resource_mut::<crate::game::schedule::TickCount>()
                .0 = tick;
            let mut snapshot = crate::render::build_snapshot(&engine);
            let before = snapshot.ui.len();
            push_lot_notes(&mut snapshot, &engine, &camera);
            let words = snapshot.ui[before..].iter().find_map(|e| e.text());
            assert_eq!(words, Some("+7 Copper Ore"));
            let UiElement::Panel { y, .. } = &snapshot.ui[before] else {
                panic!("a dark back");
            };
            *y
        };
        assert!(shown(0) > shown(20));
    }
}
