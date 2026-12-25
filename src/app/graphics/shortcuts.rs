//! What the free camera's shortcut keys do ([`FreeKey`]): take a tool in
//! hand, plan another of what is under the mouse, select everyone, and
//! point the view at who is selected or at the next alert.

use starstrata::game::world::Position;
use starstrata::game::GameEngine;
use starstrata::render::input::FreeKey;
use starstrata::render::rts_bar::alert_label;
use starstrata::render::RenderBackend;

use super::build_mode::{BuildMode, BuildTool};
use super::glue::{camera, look_at, window_to_fb};
use super::screens::TradeScreen;
use super::selection::units;
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// Open the trade window, or say that nobody is there to trade with.
pub(super) fn open_trade(engine: &GameEngine, ui: &mut UiState) {
    match TradeScreen::open(engine) {
        Some(screen) => ui.screens.push(screen),
        None => ui.say("No trader is docked"),
    }
}

/// Do what `key` does.
pub(super) fn press(
    key: FreeKey,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) {
    match key {
        FreeKey::Deconstruct => take(BuildTool::DeconstructRect, ui),
        FreeKey::Cancel => take(BuildTool::CancelRect, ui),
        FreeKey::Another => {
            let under = under_mouse(engine, backend, handler);
            match under.and_then(|at| engine.build_of(at)) {
                Some((action, turned)) => {
                    ui.build = BuildMode::with(BuildTool::Place(action));
                    ui.build.turned = turned;
                }
                None => ui.say("Nothing there to build another of"),
            }
        }
        FreeKey::Everyone => {
            let all = engine.roster().into_iter().map(|r| r.id);
            ui.selection.select(all.collect());
        }
        FreeKey::ToSelected => {
            let first = ui.selection.ids().first();
            match first.and_then(|&id| engine.person_position(id)) {
                Some(at) => {
                    look_at(at, engine, backend);
                }
                None => ui.say("Select someone first"),
            }
        }
        FreeKey::Alarm => toggle_alarm(engine),
        FreeKey::Trade => open_trade(engine, ui),
        FreeKey::NextAlert => {
            let all = ui.alerts.get().clone();
            if all.is_empty() {
                ui.say("No alerts");
                return;
            }
            let alert = all[ui.next_alert % all.len()];
            ui.next_alert = (ui.next_alert + 1) % all.len();
            look_at(alert.at, engine, backend);
            ui.say(alert_label(alert.kind));
        }
    }
}

/// Raise the alarm, or call it off.
pub(super) fn toggle_alarm(engine: &mut GameEngine) {
    engine.set_alarm(!engine.alarm());
}

/// Take a box tool in hand, or put it away when it is.
pub(super) fn take(tool: BuildTool, ui: &mut UiState) {
    if ui.build.tool == tool {
        ui.build.stop();
    } else {
        ui.build = BuildMode::with(tool);
    }
}

/// The tile under the mouse, on whichever grid is there.
fn under_mouse(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
) -> Option<Position> {
    let (x, y) = handler.cursor?;
    let (fx, fy) = window_to_fb(handler, backend, x as i32, y as i32);
    let (wx, wy) = camera(backend)?.screen_to_world(fx, fy);
    engine.tile_at_point(units(wx), units(wy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::graphics::pictures::Shown;
    use starstrata::game::pawn_orders::OrderQueue;
    use starstrata::render::StarstrataInput as I;
    use winit::keyboard::ModifiersState;

    /// The free camera with the crew selected, their old orders gone.
    fn free() -> Shown {
        let mut s = Shown::new((1280, 720), false);
        s.free();
        s
    }

    /// How many orders each of the selected has.
    fn orders(s: &Shown) -> Vec<usize> {
        let who = s.ui.selection.people(&s.engine).into_iter();
        let queue = |w| s.engine.ecs.get::<OrderQueue>(w);
        who.map(|w| queue(w).map_or(0, |q| q.orders.len()))
            .collect()
    }

    #[test]
    fn a_right_click_on_the_floor_sends_the_selected_at_once() {
        let mut s = free();
        let floor = s.on(Position::primary(80, 91));
        s.click(floor, true);
        assert!(!s.ui.screens.any_open());
        assert!(orders(&s).iter().all(|&n| n == 1), "{:?}", orders(&s));
        s.handler.modifiers = ModifiersState::SHIFT;
        s.click(floor, true);
        assert!(orders(&s).iter().all(|&n| n == 2), "Shift adds one");
        s.handler.modifiers = ModifiersState::ALT;
        s.click(floor, true);
        assert!(s.ui.screens.any_open(), "Alt has the menu");
        // Its first row, "Move here", by number.
        s.handler.modifiers = ModifiersState::empty();
        s.send(&[I::SlotKey(0)]);
        assert!(!s.ui.screens.any_open());
        assert!(orders(&s).iter().all(|&n| n == 1));
    }

    #[test]
    fn a_right_click_on_a_thing_has_the_menu() {
        let mut s = free();
        let wrench = s.on(Position::primary(77, 100));
        s.click(wrench, true);
        assert!(s.ui.screens.any_open());
        assert!(orders(&s).iter().all(|&n| n == 0));
    }

    #[test]
    fn keys_take_tools_in_hand_and_put_them_away() {
        let mut s = free();
        s.send(&[I::Free(FreeKey::Deconstruct)]);
        assert_eq!(s.ui.build.tool, BuildTool::DeconstructRect);
        s.send(&[I::Free(FreeKey::Cancel)]);
        assert_eq!(s.ui.build.tool, BuildTool::CancelRect);
        s.send(&[I::Free(FreeKey::Cancel)]);
        assert!(!s.ui.build.active());
        // Another of the station's wall under the mouse.
        let wall = s.on(Position::primary(82, 88));
        s.point(wall);
        s.send(&[I::Free(FreeKey::Another)]);
        assert!(matches!(s.ui.build.tool, BuildTool::Place(_)));
    }

    #[test]
    fn keys_select_the_crew_and_look_at_them() {
        let mut s = free();
        s.ui.selection.select(Vec::new());
        s.send(&[I::Free(FreeKey::ToSelected)]);
        assert_eq!(s.ui.current_message(), Some("Select someone first"));
        s.send(&[I::Free(FreeKey::Everyone)]);
        let crew = s.engine.roster().len();
        assert_eq!(s.ui.selection.ids().len(), crew);
        s.send(&[I::Free(FreeKey::ToSelected)]);
        let first = s.ui.selection.ids()[0];
        let at = s.engine.person_position(first).unwrap();
        let (x, y) = s.on(at);
        assert!(x.abs_diff(640) < 40 && y.abs_diff(360) < 40, "{x}, {y}");
    }

    #[test]
    fn n_goes_round_the_alerts() {
        use starstrata::game::view::{Alert, AlertKind};
        let mut s = free();
        s.send(&[I::Free(FreeKey::NextAlert)]);
        assert_eq!(s.ui.current_message(), Some("No alerts"));
        let alert = |kind, x| Alert {
            kind,
            at: Position::primary(x, 90),
        };
        let all = vec![
            alert(AlertKind::LowFuel, 60),
            alert(AlertKind::Hostiles, 100),
        ];
        let now = s.engine.tick_count() + 1;
        s.ui.alerts.refresh(now, 1, || all);
        for says in ["LOW FUEL", "HOSTILES", "LOW FUEL"] {
            s.send(&[I::Free(FreeKey::NextAlert)]);
            assert_eq!(s.ui.current_message(), Some(says));
        }
    }
}
