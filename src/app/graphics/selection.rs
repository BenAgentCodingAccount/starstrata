//! Selecting people in the free camera: a click selects one (Shift adds or
//! takes away), dragging the left button out selects everyone in the box
//! (Shift adds them), and a click on nobody clears the selection, or opens
//! the window of what is there: an item, a machine, a locker. With Shift, a
//! click on an item picks it (`picks.rs`).
//!
//! A press starts a [`Drag`]; what it was, a click or a box, is known when
//! the button is up again ([`follow`]).

use bevy_ecs::entity::Entity;
use starstrata::game::grid::TRANSFORM_UNITS_PER_TILE;
use starstrata::game::view::PersonInView;
use starstrata::game::world::Position;
use starstrata::game::GameEngine;
use starstrata::render::graphics::camera::Camera;
use starstrata::render::ui::UiElement;
use starstrata::render::RenderBackend;

use super::glue::{camera, window_to_fb};
use super::screens::{FabricatorScreen, ItemScreen, MachineScreen, TileScreen, WallScreen};
use super::state::UiState;
use super::system_map::SystemMapScreen;
use crate::app::winit_input::WinitInputHandler;

/// How far the cursor moves, in window pixels, before a press is a box.
const BOX_FROM: f64 = 5.0;

/// The left button held down since a press on the world.
#[derive(Debug, Clone, Copy)]
struct Drag {
    /// Where it went down, on the view grid in tiles: the box's corner
    /// stays on the world when the camera pans.
    from: (f32, f32),
    /// Where it went down, in window pixels.
    pressed: (f64, f64),
    /// Where the cursor was last, in window pixels.
    to: (f64, f64),
    /// The cursor has moved far enough: a box, also if it comes back.
    boxing: bool,
}

/// The people selected. Presentation only, never saved.
#[derive(Debug, Default)]
pub(super) struct SelectedPawns {
    /// Their `PersistId`s, ascending. Not entities: those change over a load
    /// and may be used again for something else.
    ids: Vec<u64>,
    drag: Option<Drag>,
}

impl SelectedPawns {
    /// The `PersistId`s of the selected, ascending.
    pub fn ids(&self) -> &[u64] {
        &self.ids
    }

    /// The selected, as entities.
    pub fn people(&self, engine: &GameEngine) -> Vec<Entity> {
        let found = self.ids.iter().filter_map(|&id| engine.body_by_id(id));
        found.collect()
    }

    /// A click on `id`, or on nobody.
    pub(super) fn click(&mut self, id: Option<u64>, shift: bool) {
        match (id, shift) {
            (Some(id), true) => match self.ids.binary_search(&id) {
                Ok(i) => {
                    self.ids.remove(i);
                }
                Err(i) => self.ids.insert(i, id),
            },
            (Some(id), false) => self.ids = vec![id],
            // Missing someone with Shift keeps the rest.
            (None, true) => {}
            (None, false) => self.ids.clear(),
        }
    }

    /// Select `ids` and nobody else.
    pub(super) fn select(&mut self, ids: Vec<u64>) {
        self.select_box(ids, false);
    }

    /// A box with `boxed` in it.
    fn select_box(&mut self, boxed: Vec<u64>, shift: bool) {
        if !shift {
            self.ids.clear();
        }
        self.ids.extend(boxed);
        self.ids.sort_unstable();
        self.ids.dedup();
    }

    /// Drop whoever is gone or can't be commanded any more.
    fn prune(&mut self, engine: &GameEngine) {
        self.ids
            .retain(|&id| engine.body_by_id(id).is_some_and(|w| engine.can_command(w)));
    }

    /// The box being dragged out, if any.
    pub fn box_elements(
        &self,
        handler: &WinitInputHandler,
        backend: &mut RenderBackend,
    ) -> Vec<UiElement> {
        let Some(drag) = self.drag.filter(|d| d.boxing) else {
            return Vec::new();
        };
        let to = window_to_fb(handler, backend, drag.to.0 as i32, drag.to.1 as i32);
        match camera(backend) {
            Some(cam) => starstrata::render::selection::box_elements(
                cam.world_to_screen(drag.from.0, drag.from.1),
                to,
            ),
            None => Vec::new(),
        }
    }
}

/// A length in tiles, in 1/65536 tiles.
pub(super) fn units(tiles: f32) -> i64 {
    (f64::from(tiles) * TRANSFORM_UNITS_PER_TILE as f64) as i64
}

/// Who stands at `(x, y)`, in tiles of the view grid.
pub(super) fn person_under(engine: &GameEngine, (x, y): (f32, f32)) -> Option<PersonInView> {
    engine.person_at_point(units(x), units(y))
}

/// Everyone to command whose tile the box between framebuffer pixels `a`
/// and `b` touches.
fn people_in_box(engine: &GameEngine, cam: &Camera, a: (f32, f32), b: (f32, f32)) -> Vec<u64> {
    let half = cam.zoom() / 2.0;
    let within = |v: f32, a: f32, b: f32| v >= a.min(b) - half && v <= a.max(b) + half;
    let tiles = |v: i64| v as f32 / TRANSFORM_UNITS_PER_TILE as f32;
    engine
        .people_in_view()
        .into_iter()
        .filter(|p| {
            let (x, y) = cam.world_to_screen(tiles(p.middle.0), tiles(p.middle.1));
            within(x, a.0, b.0) && within(y, a.1, b.1)
        })
        .filter(|p| engine.can_command(p.who))
        .map(|p| p.id)
        .collect()
}

/// The left button went down at window pixel `at`, over `from` on the view
/// grid.
pub(super) fn press(
    at: (i32, i32),
    from: (f32, f32),
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) {
    // Let go and pressed again since the last update.
    finish(engine, backend, handler, ui);
    let at = (f64::from(at.0), f64::from(at.1));
    ui.selection.drag = Some(Drag {
        from,
        pressed: at,
        to: at,
        boxing: false,
    });
}

/// Follow the mouse, once an update: grow the box, and select once the
/// button is up. A screen opening, or someone being possessed, ends it.
pub(super) fn follow(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) {
    if ui.screens.any_open() || !engine.is_camera_free() {
        ui.selection.drag = None;
    }
    if let Some(drag) = &mut ui.selection.drag {
        drag.to = handler.cursor.unwrap_or(drag.to);
        let (dx, dy) = (drag.to.0 - drag.pressed.0, drag.to.1 - drag.pressed.1);
        drag.boxing |= dx.hypot(dy) >= BOX_FROM;
    }
    if !handler.left_down {
        finish(engine, backend, handler, ui);
    }
    ui.selection.prune(engine);
    ui.picks.prune(engine);
}

/// Open the console of the machine at `at`: a fabricator's, a sensor
/// console's system map, any other's own. Returns whether it has one.
pub(super) fn open_console(engine: &GameEngine, at: Position, ui: &mut UiState) -> bool {
    if let Some(screen) = FabricatorScreen::open(engine, at, &ui.last_made) {
        ui.screens.push(screen);
    } else if engine.is_players_console(at) {
        ui.screens.push(SystemMapScreen::open(engine, false));
    } else if let Some(screen) = MachineScreen::open(engine, at) {
        ui.screens.push(screen);
    } else {
        return false;
    }
    true
}

/// Pick the item at `point` with Shift, or not any more; of the only thing
/// on its tile, anywhere on the tile will do. Returns whether one is there.
fn pick(engine: &GameEngine, point: (f32, f32), ui: &mut UiState) -> bool {
    let at = engine.tile_at_point(units(point.0), units(point.1));
    let Some(at) = at.filter(|&at| engine.sees_things_at(at)) else {
        return false;
    };
    let only = || {
        let lying = engine.tile_things(at)?.lying;
        (lying.len() == 1).then(|| lying[0].id)
    };
    let item = engine.item_at_point(point).or_else(only);
    if let Some(id) = item {
        ui.picks.toggle(id);
    }
    item.is_some()
}

/// Open the window of what is at `point`, in tiles of the view grid: of the
/// item pointed at, else the console of the machine there, else all that
/// lies or is stored on the tile, else the screen on the wall. Returns whether there is anything.
fn open_thing(engine: &GameEngine, point: (f32, f32), ui: &mut UiState) -> bool {
    let Some(at) = engine.tile_at_point(units(point.0), units(point.1)) else {
        return false;
    };
    let seen = engine.sees_things_at(at);
    let item = engine.item_at_point(point).filter(|_| seen);
    let who = ui.selection.ids().first().copied();
    if let Some(screen) = item.and_then(|id| ItemScreen::open(engine, id, who)) {
        ui.screens.push(screen);
    } else if open_console(engine, at, ui) {
    } else if let Some(screen) = TileScreen::open(engine, at, ui.picks.ids()) {
        ui.screens.push(screen);
    } else if let Some(screen) = WallScreen::open(engine, at) {
        ui.screens.push(screen);
    } else if !seen && engine.has_things_at(at) {
        ui.say("None of your people can see what is there");
    } else {
        return false;
    }
    true
}

/// The button is up: select what was clicked or boxed.
fn finish(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) {
    let Some(drag) = ui.selection.drag.take() else {
        return;
    };
    let shift = handler.modifiers.shift_key();
    if !drag.boxing {
        let clicked = person_under(engine, drag.from).filter(|p| engine.can_command(p.who));
        // On nobody: what is there opens, and who is selected stays so.
        let picks = clicked.is_none() && shift;
        if picks && pick(engine, drag.from, ui) {
            return;
        }
        if clicked.is_some() || picks || !open_thing(engine, drag.from, ui) {
            ui.selection.click(clicked.map(|p| p.id), shift);
        }
        return;
    }
    let to = window_to_fb(handler, backend, drag.to.0 as i32, drag.to.1 as i32);
    if let Some(cam) = camera(backend) {
        let from = cam.world_to_screen(drag.from.0, drag.from.1);
        let boxed = people_in_box(engine, cam, from, to);
        ui.selection.select_box(boxed, shift);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use starstrata::render::terminal::TerminalRenderer;

    #[test]
    fn clicks_select_one_and_shift_toggles() {
        let mut s = SelectedPawns::default();
        s.click(Some(5), false);
        s.click(Some(2), true);
        assert_eq!(s.ids(), [2, 5]);
        s.click(None, true);
        assert_eq!(s.ids(), [2, 5], "a miss with Shift keeps them");
        s.click(Some(5), true);
        assert_eq!(s.ids(), [2]);
        s.click(Some(7), false);
        assert_eq!(s.ids(), [7]);
        s.click(None, false);
        assert!(s.ids().is_empty());
    }

    #[test]
    fn a_box_replaces_and_shift_adds() {
        let mut s = SelectedPawns::default();
        s.select_box(vec![3, 4], false);
        s.select_box(vec![1, 4], true);
        assert_eq!(s.ids(), [1, 3, 4]);
        s.select_box(vec![], false);
        assert!(s.ids().is_empty());
    }

    #[test]
    fn a_box_takes_whoever_it_touches() {
        let mut engine = GameEngine::new_demo_scene();
        let at = engine.player_position().unwrap();
        engine.release_player();
        let mut cam = Camera::new(400, 400);
        cam.set_zoom(20.0);
        cam.set_position(f32::from(at.x) + 0.5, f32::from(at.y) + 0.5);
        // Their tile is 190 to 210 both ways.
        let boxed = |a, b| people_in_box(&engine, &cam, a, b).len();
        assert_eq!(boxed((150.0, 150.0), (195.0, 195.0)), 1);
        assert_eq!(boxed((195.0, 195.0), (150.0, 150.0)), 1);
        assert_eq!(boxed((150.0, 150.0), (185.0, 250.0)), 0);
        cam.set_zoom(2.0);
        // Everyone of ours: not the derelict's raider, also in view.
        let everyone = people_in_box(&engine, &cam, (0.0, 0.0), (400.0, 400.0));
        let ours = engine.people_in_view().into_iter();
        let ours = ours.filter(|p| engine.can_command(p.who)).count();
        assert_eq!(everyone.len(), ours);
        assert!(everyone.len() > 1);
    }

    /// A click at `from`, on a window with whoever `ui` has selected.
    fn click_on(engine: &GameEngine, from: (f32, f32), ui: &mut UiState) {
        let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
        let mut handler = WinitInputHandler {
            cursor: Some((50.0, 50.0)),
            left_down: true,
            ..Default::default()
        };
        press((50, 50), from, engine, &mut backend, &handler, ui);
        handler.left_down = false;
        follow(engine, &mut backend, &handler, ui);
    }

    #[test]
    fn a_click_on_a_thing_opens_its_window_and_keeps_the_selection() {
        let mut engine = GameEngine::new_demo_scene();
        let me = engine.player_position().unwrap();
        engine.release_player();
        let at = me.with_xy(me.x + 1, me.y);
        engine.spawn_with_id((at, engine.defs().new_item(1, 1)));
        let mut ui = UiState::default();
        let who = engine.first_person().unwrap();
        ui.selection.click(engine.persist_id(who), false);
        let middle = |at: Position| (f32::from(at.x) + 0.5, f32::from(at.y) + 0.5);
        click_on(&engine, middle(at), &mut ui);
        assert!(ui.screens.any_open());
        assert_eq!(ui.selection.ids().len(), 1, "still selected");
        // What is stored opens as a list.
        let mut ui = UiState::default();
        let (unit, _) = engine.nearest_resource(4, false, (0, 0)).unwrap();
        assert_eq!(unit.grid, engine.view_grid().id);
        click_on(&engine, middle(unit), &mut ui);
        assert!(ui.screens.any_open());
    }

    /// Press on the player's tile, then let the button go.
    #[test]
    fn a_press_selects_once_the_button_is_up() {
        let mut engine = GameEngine::new_demo_scene();
        let at = engine.player_position().unwrap();
        engine.release_player();
        let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
        let mut ui = UiState::default();
        let mut handler = WinitInputHandler {
            cursor: Some((50.0, 50.0)),
            left_down: true,
            ..Default::default()
        };
        let from = (f32::from(at.x) + 0.5, f32::from(at.y) + 0.5);
        press((50, 50), from, &engine, &mut backend, &handler, &mut ui);
        follow(&engine, &mut backend, &handler, &mut ui);
        assert!(ui.selection.ids().is_empty(), "still down");
        handler.left_down = false;
        follow(&engine, &mut backend, &handler, &mut ui);
        assert_eq!(ui.selection.ids().len(), 1);
        // Possessing someone ends a drag, and keeps the selection.
        handler.left_down = true;
        press(
            (50, 50),
            (0.0, 0.0),
            &engine,
            &mut backend,
            &handler,
            &mut ui,
        );
        let who = engine.first_person().unwrap();
        engine.set_player(who);
        follow(&engine, &mut backend, &handler, &mut ui);
        assert!(ui.selection.drag.is_none());
        assert_eq!(ui.selection.ids().len(), 1);
    }
}
