//! [`GraphicsApp`]: the window game as a winit application. winit runs the
//! event loop (`run_app`) and calls in:
//!
//! - **window events** go to the input handler, and mark the frame stale;
//! - **`about_to_wait`**, once a batch of events is handled, is the update
//!   step: route input, act on held keys, run the ticks owed
//!   ([`TickClock`]), then ask for a redraw if anything may look different
//!   (input, a tick, a grid gliding) and sleep until the next tick is due;
//! - **`RedrawRequested`** is the only place a frame is drawn.
//!
//! While Windows drags or resizes the window it runs its own loop, so no
//! `about_to_wait` comes and the game pauses (the clock drops the debt past
//! a few ticks); redraws still come, so a resized window is drawn at its
//! new size as it changes.

use std::io;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use starstrata::game::GameEngine;
use starstrata::render::{RenderBackend, StarstrataInput, Viewport};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::{Fullscreen, Window, WindowId};

use super::clock::TickClock;
use super::state::UiState;
use super::{
    apply_resize, frame, glue, held, inventory_panel, menu_mouse, route_inputs, selection,
};
use crate::app::winit_input::WinitInputHandler;
use crate::app::SHUTDOWN;

/// Everything the window game holds while winit runs it.
pub(super) struct GraphicsApp {
    pub(super) engine: GameEngine,
    pub(super) backend: RenderBackend,
    pub(super) handler: Box<WinitInputHandler>,
    /// The window, to ask it for redraws.
    pub(super) window: Arc<Window>,
    pub(super) ui: UiState,
    pub(super) viewport: Viewport,
    pub(super) tick_duration: Duration,
    pub(super) clock: TickClock,
    /// When the clock last took the time.
    pub(super) last_update: Instant,
    /// A window event came since the last redraw request: the frame may
    /// look different (a key, the cursor, a resize).
    pub(super) stale: bool,
    /// Something was pressed, let go of or typed since the last update,
    /// which may change the world between ticks: the snapshot kept for the
    /// next frames is made again.
    pub(super) acted: bool,
    /// Why the game stopped, when it failed: returned once winit is done.
    pub(super) error: Option<io::Error>,
}

impl GraphicsApp {
    /// The update step. Returns `true` to quit.
    fn update(&mut self) -> UpdateResult {
        // The time since the last update passed at the speed picked by
        // then: count it before this update's input can change the speed,
        // so going on after a long pause owes nothing for it.
        let now = Instant::now();
        let elapsed = now - self.last_update;
        self.clock.add(elapsed);
        self.last_update = now;
        self.take_full_screen();
        let quit = route_inputs(
            &mut self.engine,
            &mut self.backend,
            &mut self.handler,
            &mut self.ui,
        );
        menu_mouse::wheel(
            &self.engine,
            &mut self.backend,
            &mut self.handler,
            &mut self.ui,
        );
        super::activity_panel::wheel(&self.engine, &self.backend, &mut self.handler, &mut self.ui);
        super::skills_panel::wheel(&self.engine, &self.backend, &mut self.handler, &mut self.ui);
        super::zoom::wheel(
            &self.engine,
            &mut self.backend,
            &mut self.handler,
            &mut self.ui,
        );
        let panning = held::apply_held_keys(
            &mut self.engine,
            &mut self.backend,
            &mut self.handler,
            &mut self.ui,
            elapsed,
        );
        if quit || self.handler.close {
            return UpdateResult::Quit;
        }
        selection::follow(&self.engine, &mut self.backend, &self.handler, &mut self.ui);
        super::skills_panel::paint(&mut self.engine, &self.backend, &self.handler, &mut self.ui);
        super::build_mode::follow(
            &mut self.engine,
            &mut self.backend,
            &self.handler,
            &mut self.ui,
        );
        inventory_panel::follow_mouse(&self.engine, &mut self.backend, &self.handler, &mut self.ui);
        // Opened containers out of reach close.
        self.ui.inventory.prune(&self.engine);
        menu_mouse::hover(
            &self.engine,
            &mut self.backend,
            &mut self.handler,
            &mut self.ui,
        );
        apply_resize(&mut self.backend, &mut self.handler, &mut self.viewport);
        super::ui_scale::follow(
            self.handler.window_size,
            self.window.scale_factor() as f32,
            &mut self.backend,
            &mut self.ui,
        );

        // Fixed timestep: every whole tick of real time owed runs a tick (a
        // few at most after a stall), and what is left over carries on.
        // Paused, by the player or the escape menu, real time is not owed;
        // a tick already due waits too, so nothing moves once paused.
        self.clock.set_speed(self.ui.speed().factor());
        let mut ticked = false;
        while let Some(real_tick) = self.clock.real_tick() {
            if !self.clock.take_tick() {
                break;
            }
            self.engine.tick();
            self.ui.shots.tick(&self.engine, Instant::now(), real_tick);
            self.ui.turret_heads.tick(&self.engine);
            if let Some(news) = self.engine.take_bulletin() {
                self.ui.say(news);
            }
            if let Some(notice) = self.engine.take_notice() {
                self.ui.say(notice.to_string());
            }
            ticked = true;
        }
        // Every update, not only ticks: someone may be possessed while paused.
        glue::settle_camera(&mut self.backend, &self.engine);
        // Screens that no longer apply close (no items left to pick up:
        // a failed pick-up, a full inventory, leaves them; off the helm).
        self.ui.screens.close_stale(&self.engine, &mut self.handler);
        // The possessed person died: the view goes free.
        super::death_input::after_deaths(&mut self.engine, &mut self.ui);
        self.handler.menu_open = self.ui.screens.any_open();
        self.handler.wheel_taken = self.ui.screens.top().is_some_and(|s| s.takes_wheel());
        self.handler.text_entry = self.ui.screens.wants_text()
            || (self.ui.activity.wants_text() && !self.ui.screens.any_open());
        self.handler.arrows_only = self.ui.screens.arrows_only();
        // Last, so nothing done above is missed.
        if std::mem::take(&mut self.acted) {
            self.ui.world.forget();
        }
        UpdateResult::Running { ticked, panning }
    }

    /// Fill the whole screen, or go back to a window, for each press of its
    /// key: the window's own business, whatever is open in the game.
    fn take_full_screen(&mut self) {
        let before = self.handler.inputs.len();
        let ours = |input: &StarstrataInput| *input != StarstrataInput::ToggleFullScreen;
        self.handler.inputs.retain(ours);
        if (before - self.handler.inputs.len()) % 2 == 1 {
            let full = self.window.fullscreen().is_none();
            self.window
                .set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
        }
    }

    /// Draw a frame, with moving grids posed where they are by now.
    fn draw(&mut self) -> io::Result<()> {
        let blend = self.clock.blend_after(self.last_update.elapsed());
        let snapshot = frame::compose_frame(
            &mut self.engine,
            &mut self.backend,
            &self.handler,
            &mut self.ui,
            blend,
        );
        self.window.set_cursor_visible(!self.ui.aiming);
        self.backend.draw(&snapshot)
    }

    /// Stop the event loop, keeping `error` to return.
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: io::Error) {
        self.error = Some(error);
        event_loop.exit();
    }
}

/// Whether `event` may have something done to the world. Moving the mouse
/// alone changes nothing in it.
fn may_act(event: &WindowEvent) -> bool {
    !matches!(event, WindowEvent::CursorMoved { .. })
}

/// What the update step decided.
enum UpdateResult {
    Quit,
    Running {
        ticked: bool,
        /// Held keys are moving the camera.
        panning: bool,
    },
}

impl ApplicationHandler for GraphicsApp {
    /// The window was made before the loop started (`app::renderer`).
    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {}

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let WindowEvent::RedrawRequested = event {
            if let Err(e) = self.draw() {
                self.fail(event_loop, e);
            }
            return;
        }
        self.acted |= may_act(&event);
        self.handler.window_event(event_loop, id, event);
        self.stale = true;
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if SHUTDOWN.load(Ordering::SeqCst) {
            event_loop.exit();
            return;
        }
        let UpdateResult::Running { ticked, panning } = self.update() else {
            event_loop.exit();
            return;
        };
        // A grid or someone adrift glides between ticks, or swings to a new up, or a shot
        // flies, or something burns, or held keys move the camera, or the picture moves on its
        // own (the reactor's distortion). Paused, grids stand still.
        let until_tick = self.clock.until_next(Duration::ZERO);
        let gliding = panning
            || (until_tick.is_some() && self.engine.glides())
            || self.ui.screens.top().is_some_and(|s| s.animating())
            || self.ui.reorient.swinging()
            || self.ui.landing.swinging()
            || self.ui.shots.animating(Instant::now())
            || self.ui.flames.animating()
            || self.ui.drilling.animating()
            || self.ui.exhaust.animating()
            || self.ui.turret_heads.animating()
            || self.backend.animating();
        // No tick redraws a paused game: a message running out must.
        let fading = until_tick.is_none() && self.ui.message.is_some();
        if self.stale || ticked || gliding || fading {
            self.window.request_redraw();
            self.stale = false;
        }
        // Sleep until the next tick is due, or the next frame while a grid
        // glides or swings; input wakes it sooner. Paused, it still wakes now
        // and then (a message running out, a shutdown).
        let mut wait = until_tick.unwrap_or(self.tick_duration);
        if gliding {
            wait = wait.min(frame::FRAME_INTERVAL);
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + wait));
    }
}
