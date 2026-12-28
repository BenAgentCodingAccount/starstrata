//! The winit window and its input: window creation, window events, and the
//! keys held down right now. Key-to-input mapping lives in `keys.rs`.

mod bindings;
mod keys;
mod text;

pub(crate) use bindings::help_lines;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

use starstrata::render::StarstrataInput;
use winit::keyboard::KeyCode;

/// Receives winit events and turns them into [`StarstrataInput`]s.
#[derive(Default)]
pub(crate) struct WinitInputHandler {
    pub(crate) window: Option<winit::window::Window>,
    pub(crate) inputs: Vec<StarstrataInput>,
    pub(crate) resize: Option<(u32, u32)>,
    pub(crate) close: bool,
    pub(crate) modifiers: winit::keyboard::ModifiersState,
    /// Movement keys held down that walk the player or pan the camera.
    pub(crate) pressed_movement_keys: HashSet<KeyCode>,
    /// The most recently pressed movement key still held.
    pub(crate) last_pressed_movement_key: Option<KeyCode>,
    /// The walk key pressed since the game last looked, held still or not:
    /// a press between two updates is a step too.
    pub(crate) walk_tap: Option<KeyCode>,
    /// Zoom keys held down, for continuous zoom.
    pub(crate) pressed_zoom_keys: HashSet<KeyCode>,
    /// The most recently pressed zoom key still held.
    pub(crate) last_pressed_zoom_key: Option<KeyCode>,
    /// Whether a menu or screen is open (changes what keys do).
    pub(crate) menu_open: bool,
    /// Whether the open screen takes the wheel's notches itself, instead of
    /// its selection moving.
    pub(crate) wheel_taken: bool,
    /// In the open menu A and D do nothing; only the arrows go left and
    /// right.
    pub(crate) arrows_only: bool,
    /// Every movement key (WASD and arrows) held down right now, menu open or
    /// not: the helm controls read these.
    pub(crate) held_keys: HashSet<KeyCode>,
    /// The mouse cursor in window pixels, while it is over the window.
    pub(crate) cursor: Option<(f64, f64)>,
    /// The cursor moved since the game last looked (for menu hover).
    pub(crate) cursor_moved: bool,
    /// The left mouse button is down (dragging the inventory panel).
    pub(crate) left_down: bool,
    /// The middle mouse button is down (dragging the free camera).
    pub(crate) middle_down: bool,
    /// How far the cursor was dragged with the middle button since the game
    /// last looked, in window pixels.
    pub(crate) dragged: (f64, f64),
    /// The notches the wheel was turned since the game last looked, up
    /// counting up, with no menu open.
    pub(crate) wheel: i32,
    /// A text field is open: key presses type into it (`text.rs`).
    pub(crate) text_entry: bool,
    /// The window's inner size in pixels (cursor positions are in these).
    pub(crate) window_size: (u32, u32),
}

impl winit::application::ApplicationHandler<()> for WinitInputHandler {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let monitor = event_loop
            .primary_monitor()
            .or_else(|| event_loop.available_monitors().next());
        let window = event_loop
            .create_window(super::window_size::attributes(monitor.as_ref()))
            .expect("failed to create winit window");
        let size = window.inner_size();
        self.window_size = (size.width, size.height);
        self.window = Some(window);
    }

    fn window_event(
        &mut self,
        _event_loop: &winit::event_loop::ActiveEventLoop,
        _id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        use winit::event::WindowEvent;
        match event {
            WindowEvent::Resized(size) => {
                self.resize = Some((size.width, size.height));
                self.window_size = (size.width, size.height);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.drag_to((position.x, position.y));
                self.cursor = Some((position.x, position.y));
                self.cursor_moved = true;
            }
            WindowEvent::MouseWheel { delta, .. } => self.on_wheel(delta),
            WindowEvent::CursorLeft { .. } => self.cursor = None,
            WindowEvent::MouseInput {
                state: winit::event::ElementState::Pressed,
                button,
                ..
            } => self.on_mouse_press(button),
            WindowEvent::MouseInput {
                state: winit::event::ElementState::Released,
                button: winit::event::MouseButton::Left,
                ..
            } => self.left_down = false,
            WindowEvent::MouseInput {
                state: winit::event::ElementState::Released,
                button: winit::event::MouseButton::Middle,
                ..
            } => self.middle_down = false,
            WindowEvent::CloseRequested => self.close = true,
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput { event, .. } => self.on_key(&event),
            WindowEvent::Focused(false) => {
                // Lost focus: forget held keys so nothing keeps moving.
                self.release_held_movement();
                self.held_keys.clear();
                self.pressed_zoom_keys.clear();
                self.left_down = false;
                self.middle_down = false;
            }
            _ => {}
        }
    }
}

impl WinitInputHandler {
    /// The scroll wheel moves an open menu's selection, one row per notch
    /// (up is up). With no menu open, or one that zooms, its notches are counted, for whatever
    /// panel is under the mouse.
    fn on_wheel(&mut self, delta: winit::event::MouseScrollDelta) {
        use winit::event::MouseScrollDelta;
        let up = match delta {
            MouseScrollDelta::LineDelta(_, y) => y > 0.0,
            MouseScrollDelta::PixelDelta(p) => p.y > 0.0,
        };
        let down = match delta {
            MouseScrollDelta::LineDelta(_, y) => y < 0.0,
            MouseScrollDelta::PixelDelta(p) => p.y < 0.0,
        };
        if !self.menu_open || self.wheel_taken {
            self.wheel += i32::from(up) - i32::from(down);
            return;
        }
        if up {
            self.inputs.push(StarstrataInput::Up);
        } else if down {
            self.inputs.push(StarstrataInput::Down);
        }
    }

    /// The cursor is moving to `(x, y)`: count it as dragged while the
    /// middle button is down.
    pub(crate) fn drag_to(&mut self, (x, y): (f64, f64)) {
        if let Some((from_x, from_y)) = self.cursor.filter(|_| self.middle_down) {
            self.dragged.0 += x - from_x;
            self.dragged.1 += y - from_y;
        }
    }

    /// Which way the held movement keys (WASD and arrows) point along the
    /// screen: opposite ones cancel out.
    pub(crate) fn held_direction(&self) -> (i8, i8) {
        use KeyCode as K;
        let held = |a, b| i8::from(self.held_keys.contains(&a) || self.held_keys.contains(&b));
        (
            held(K::KeyD, K::ArrowRight) - held(K::KeyA, K::ArrowLeft),
            held(K::KeyS, K::ArrowDown) - held(K::KeyW, K::ArrowUp),
        )
    }

    /// A mouse button went down at the cursor.
    fn on_mouse_press(&mut self, button: winit::event::MouseButton) {
        match button {
            winit::event::MouseButton::Left => self.left_down = true,
            winit::event::MouseButton::Middle => self.middle_down = true,
            _ => {}
        }
        let Some((x, y)) = self.cursor else {
            return;
        };
        let (x, y) = (x as i32, y as i32);
        match button {
            winit::event::MouseButton::Left => {
                self.inputs.push(StarstrataInput::MouseLeft { x, y })
            }
            winit::event::MouseButton::Right => {
                self.inputs.push(StarstrataInput::MouseRight { x, y })
            }
            _ => {}
        }
    }

    /// Forget the held movement keys, so a key held while a screen was open
    /// doesn't start walking the player when it closes.
    pub(crate) fn release_held_movement(&mut self) {
        self.pressed_movement_keys.clear();
        self.last_pressed_movement_key = None;
        self.walk_tap = None;
    }

    /// Which helm keys are held right now.
    pub(crate) fn helm_keys(&self) -> starstrata::render::ui::HelmKeys {
        let held = |code| self.held_keys.contains(&code);
        starstrata::render::ui::HelmKeys {
            forward: held(KeyCode::KeyW),
            back: held(KeyCode::KeyS),
            left: held(KeyCode::KeyA),
            right: held(KeyCode::KeyD),
            turn_left: held(KeyCode::ArrowLeft),
            turn_right: held(KeyCode::ArrowRight),
        }
    }
}
