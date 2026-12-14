use super::*;
use starstrata::render::terminal::TerminalRenderer;

/// A stand-in screen: answers `outcome` to any input, and on input opens
/// `opens` above itself or clears the stack (as a load does). Which one is
/// on top shows through `wants_text`, its marker.
#[derive(Clone, Copy, Default)]
struct Fake {
    outcome: Option<Outcome>,
    opens: Option<bool>,
    clears: bool,
    marker: bool,
    zoom: bool,
    pause: bool,
    stale: bool,
}

impl Screen for Fake {
    fn elements(&self, _: &GameEngine, _: &mut RenderBackend) -> Vec<UiElement> {
        Vec::new()
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn handle(&mut self, _: StarstrataInput, _: Option<(f32, f32)>, cx: &mut Cx) -> Outcome {
        if self.clears {
            cx.ui.screens.clear();
        }
        if let Some(marker) = self.opens {
            cx.ui.screens.push(Fake {
                marker,
                ..Fake::default()
            });
        }
        self.outcome.unwrap_or(Outcome::Stay)
    }

    fn blocks_held_zoom(&self) -> bool {
        self.zoom
    }

    fn pauses_game(&self) -> bool {
        self.pause
    }

    fn wants_text(&self) -> bool {
        self.marker
    }

    fn stale(&self, _: &GameEngine) -> bool {
        self.stale
    }
}

/// Send one key to the top of `ui`'s stack; returns whether to quit.
fn press(ui: &mut UiState) -> bool {
    let mut engine = GameEngine::new_with_test_room();
    let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
    let mut handler = WinitInputHandler::default();
    handle_top(
        StarstrataInput::Confirm,
        None,
        &mut Cx {
            engine: &mut engine,
            backend: &mut backend,
            handler: &mut handler,
            ui,
        },
    )
}

fn depth(ui: &UiState) -> usize {
    ui.screens.iter().count()
}

#[test]
fn a_screen_that_stays_is_still_on_top() {
    let mut ui = UiState::default();
    ui.screens.push(Fake::default());
    ui.screens.push(Fake {
        marker: true,
        ..Fake::default()
    });
    assert!(!press(&mut ui));
    assert_eq!(depth(&ui), 2);
    assert!(ui.screens.wants_text(), "the marked screen is back on top");
}

#[test]
fn a_screen_that_closes_leaves_the_one_below() {
    let mut ui = UiState::default();
    ui.screens.push(Fake {
        marker: true,
        ..Fake::default()
    });
    ui.screens.push(Fake {
        outcome: Some(Outcome::Close),
        ..Fake::default()
    });
    assert!(!press(&mut ui));
    assert_eq!(depth(&ui), 1);
    assert!(ui.screens.wants_text());
}

#[test]
fn quit_is_reported() {
    let mut ui = UiState::default();
    ui.screens.push(Fake {
        outcome: Some(Outcome::Quit),
        ..Fake::default()
    });
    assert!(press(&mut ui));
}

#[test]
fn a_screen_closing_into_another_leaves_the_new_one() {
    // The right-click menu choosing "Look" opens the look window and closes.
    let mut ui = UiState::default();
    ui.screens.push(Fake {
        outcome: Some(Outcome::Close),
        opens: Some(true),
        ..Fake::default()
    });
    press(&mut ui);
    assert_eq!(depth(&ui), 1);
    assert!(ui.screens.wants_text(), "the opened screen is open");
}

#[test]
fn a_screen_it_opens_goes_above_it() {
    let mut ui = UiState::default();
    ui.screens.push(Fake {
        opens: Some(true),
        ..Fake::default()
    });
    press(&mut ui);
    assert_eq!(depth(&ui), 2);
    assert!(ui.screens.wants_text(), "the opened screen is on top");
}

#[test]
fn a_cleared_stack_stays_cleared_beneath_a_screen_that_stays() {
    let mut ui = UiState::default();
    ui.screens.push(Fake::default());
    ui.screens.push(Fake::default());
    ui.screens.push(Fake {
        clears: true,
        marker: true,
        ..Fake::default()
    });
    press(&mut ui);
    assert_eq!(depth(&ui), 1);
    assert!(ui.screens.wants_text());
}

#[test]
fn an_empty_stack_takes_no_input() {
    let mut ui = UiState::default();
    assert!(!press(&mut ui));
    assert!(!ui.screens.any_open());
}

#[test]
fn held_keys_and_the_clock_ask_every_open_screen_text_only_the_top() {
    let mut ui = UiState::default();
    ui.screens.push(Fake {
        zoom: true,
        pause: true,
        marker: true,
        ..Fake::default()
    });
    ui.screens.push(Fake::default());
    assert!(ui.screens.blocks_held_zoom());
    assert!(ui.screens.pauses_game());
    assert!(
        ui.screens.blocks_held_movement(),
        "the default blocks walking"
    );
    assert!(!ui.screens.wants_text(), "only the top screen takes text");
}

#[test]
fn stale_screens_close_and_the_rest_stay() {
    let mut ui = UiState::default();
    ui.screens.push(Fake {
        marker: true,
        ..Fake::default()
    });
    ui.screens.push(Fake {
        stale: true,
        ..Fake::default()
    });
    let engine = GameEngine::new_with_test_room();
    ui.screens
        .close_stale(&engine, &mut WinitInputHandler::default());
    assert_eq!(depth(&ui), 1);
    assert!(ui.screens.wants_text());
}

/// The inventory screen in the window: a click on the worn jumpsuit's box
/// queues taking it into the active hand.
#[test]
fn an_inventory_click_on_a_slot_queues_its_move() {
    use starstrata::game::equipment::EquipSlot;
    use starstrata::render::ui::{InventoryScreen, InventoryView, Layout, Spot};
    let mut engine = GameEngine::new_demo_scene();
    let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
    let mut handler = WinitInputHandler::default();
    let mut ui = UiState::default();
    ui.screens.push(InventoryScreen::new());
    let win = (backend.width(), backend.height());
    let view = InventoryView::of_player(&engine, &Default::default()).unwrap();
    let r = Layout::new(&view, win)
        .rect_of(Spot::Slot(EquipSlot::Jumpsuit))
        .unwrap();
    let click = (r.x as f32 + 5.0, r.y as f32 + 5.0);
    let quit = handle_top(
        StarstrataInput::MouseLeft { x: 0, y: 0 },
        Some(click),
        &mut Cx {
            engine: &mut engine,
            backend: &mut backend,
            handler: &mut handler,
            ui: &mut ui,
        },
    );
    assert!(!quit);
    assert_eq!(depth(&ui), 1, "the screen stays open");
    engine.tick();
    let player = engine.player().unwrap();
    let held = engine.equipment_of(player);
    assert!(held
        .iter()
        .any(|s| s.slot == EquipSlot::LeftHand && s.item.name == "Grey Jumpsuit"));
}
