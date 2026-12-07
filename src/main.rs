//! Full integration binary: CLI parsing, options, fixed-timestep game loop,
//! terminal rendering, and raw input handling.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use signal_hook::consts::{SIGINT, SIGTERM};
use signal_hook::flag;
use std::path::Path;

use starstrata::game::{GameEngine, MoveIntent};
use starstrata::launcher;
use starstrata::launcher::{
    cli::RendererChoice,
    options::Options,
    save_system::{autosave_path, load_game, save_game},
    LauncherAction,
};
#[cfg(feature = "graphics")]
use starstrata::render::held_move_to_enqueue;
use starstrata::render::terminal::TerminalRenderer;
use starstrata::render::{
    build_snapshot, poll_input, GraphicsContext, RenderBackend, StarstrataInput, Viewport,
};

#[cfg(feature = "graphics")]
use starstrata::render::atmos_colors::AtmosOverlayMode;
#[cfg(feature = "graphics")]
use starstrata::render::graphics::debug_overlay_text;
#[cfg(feature = "graphics")]
use starstrata::render::graphics::gpu::WgpuRenderer;
#[cfg(feature = "graphics")]
use starstrata::render::graphics::softbuffer_renderer::SoftbufferRenderer;
#[cfg(feature = "graphics")]
use starstrata::render::graphics::GraphicsRenderer;

#[cfg(feature = "graphics")]
use winit::keyboard::KeyCode;
#[cfg(feature = "graphics")]
use winit::platform::pump_events::EventLoopExtPumpEvents;

/// Resolved renderer backend plus any graphics-specific resources.
///
/// The winit `EventLoop` is `!Send + !Sync` and must stay on the main thread,
/// which is fine since `main()` runs on the main thread. It is only present
/// for the graphics backend mode.
enum ResolvedRenderer {
    Terminal {
        backend: RenderBackend,
    },
    #[cfg(feature = "graphics")]
    Graphics {
        backend: RenderBackend,
        // Boxed: on Linux these are far larger than the Terminal variant
        // (clippy::large_enum_variant; the variant was >= 336 bytes).
        event_loop: Box<winit::event_loop::EventLoop<()>>,
        handler: Box<WinitInputHandler>,
    },
}

/// Global shutdown flag set by signal handler.
static SHUTDOWN: std::sync::LazyLock<Arc<AtomicBool>> =
    std::sync::LazyLock::new(|| Arc::new(AtomicBool::new(false)));

/// Resolve the renderer choice: explicit CLI flag > options file > Auto.
///
/// Returns the resolved renderer backend and, for graphics mode, the winit
/// event loop and input handler needed to pump window events each tick.
/// Construction happens before raw mode so renderer errors surface cleanly.
fn resolve_renderer(
    cli_renderer: Option<RendererChoice>,
    options_renderer: RendererChoice,
    options: &Options,
) -> io::Result<ResolvedRenderer> {
    let choice = cli_renderer.unwrap_or(options_renderer);
    match choice {
        RendererChoice::Terminal => Ok(ResolvedRenderer::Terminal {
            backend: RenderBackend::new(Box::new(TerminalRenderer::new())),
        }),
        RendererChoice::Graphics => resolve_graphics_choice(options),
        RendererChoice::Auto => resolve_auto_choice(options),
    }
}

/// Explicit `--renderer graphics`: construct the graphics backend via winit.
///
/// Creates a winit `EventLoop` and `Window`, then builds a
/// `SoftbufferRenderer` from them. Returns the backend plus the event loop
/// and input handler so the game loop can pump window events each tick.
#[cfg(feature = "graphics")]
fn resolve_graphics_choice(options: &Options) -> io::Result<ResolvedRenderer> {
    let mut event_loop = winit::event_loop::EventLoop::new()
        .map_err(|e| io::Error::other(format!("failed to create winit event loop: {e}")))?;

    let mut handler = WinitInputHandler::default();
    // Pump once to trigger `resumed()`, which creates the window.
    let _status = event_loop.pump_app_events(Some(Duration::ZERO), &mut handler);

    let window = handler
        .window
        .take()
        .ok_or_else(|| io::Error::other("failed to create winit window (no resumed event)"))?;

    let width = 800u32;
    let height = 600u32;
    let window = Arc::new(window);

    // Start zoomed in so the demo station fills the window.
    // Station bounds: x 64..=116 (53 tiles), y 72..=108 (37 tiles).
    // Use fit_zoom to fill 90% of the viewport on the tighter axis.
    let fit_zoom =
        starstrata::render::graphics::camera::Camera::fit_zoom(width, height, 53, 37, 0.9);

    // The GPU renderer is the default; the CPU one is used when asked for
    // (`--software-render`) or when no GPU starts.
    let gpu = if options.software_render {
        None
    } else {
        match WgpuRenderer::new(Arc::clone(&window), width, height) {
            Ok(renderer) => {
                eprintln!("Graphics: GPU renderer on {}", renderer.adapter_name());
                Some(renderer)
            }
            Err(e) => {
                eprintln!("Warning: {e}; drawing on the CPU instead");
                None
            }
        }
    };
    let renderer: Box<dyn starstrata::render::RenderTarget> = match gpu {
        Some(mut renderer) => {
            renderer.camera_mut().set_zoom(fit_zoom);
            Box::new(renderer)
        }
        None => {
            let mut renderer =
                SoftbufferRenderer::new_shared(window, width, height).map_err(|e| {
                    io::Error::other(format!("failed to create softbuffer renderer: {e}"))
                })?;
            renderer.camera_mut().set_zoom(fit_zoom);
            Box::new(renderer)
        }
    };

    Ok(ResolvedRenderer::Graphics {
        backend: RenderBackend::new(renderer),
        event_loop: Box::new(event_loop),
        handler: Box::new(handler),
    })
}

#[cfg(not(feature = "graphics"))]
fn resolve_graphics_choice(_options: &Options) -> io::Result<ResolvedRenderer> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "graphics renderer not yet available; use --renderer terminal or --renderer auto",
    ))
}

/// `--renderer auto`: try graphics once per startup, fall back to terminal.
#[cfg(feature = "graphics")]
fn resolve_auto_choice(options: &Options) -> io::Result<ResolvedRenderer> {
    match resolve_graphics_choice(options) {
        Ok(renderer) => Ok(renderer),
        Err(_) => Ok(ResolvedRenderer::Terminal {
            backend: RenderBackend::new(Box::new(TerminalRenderer::new())),
        }),
    }
}

#[cfg(not(feature = "graphics"))]
fn resolve_auto_choice(_options: &Options) -> io::Result<ResolvedRenderer> {
    Ok(ResolvedRenderer::Terminal {
        backend: RenderBackend::new(Box::new(TerminalRenderer::new())),
    })
}

#[cfg(feature = "graphics")]
#[derive(Default)]
pub(crate) struct WinitInputHandler {
    window: Option<winit::window::Window>,
    inputs: Vec<StarstrataInput>,
    resize: Option<(u32, u32)>,
    close: bool,
    modifiers: winit::keyboard::ModifiersState,
    // Track currently pressed movement keys using a set
    pressed_movement_keys: std::collections::HashSet<winit::keyboard::KeyCode>,
    // Track the most recently pressed movement key for continuous movement
    last_pressed_movement_key: Option<winit::keyboard::KeyCode>,
    // Track currently pressed zoom keys for continuous zoom
    pressed_zoom_keys: std::collections::HashSet<winit::keyboard::KeyCode>,
    // Track the most recently pressed zoom key for continuous zoom
    last_pressed_zoom_key: Option<winit::keyboard::KeyCode>,
    // Whether the inventory menu is currently open (for key handling)
    menu_open: bool,
    // Every movement key (WASD and arrows) held down right now, menu open or
    // not: the helm controls read these.
    held_keys: std::collections::HashSet<winit::keyboard::KeyCode>,
    // The mouse cursor in window pixels, while it is over the window.
    cursor: Option<(f64, f64)>,
    // The window's inner size in pixels (cursor positions are in these).
    window_size: (u32, u32),
}

#[cfg(feature = "graphics")]
impl winit::application::ApplicationHandler<()> for WinitInputHandler {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.window.is_none() {
            let attributes = winit::window::Window::default_attributes()
                .with_title("Starstrata")
                .with_inner_size(winit::dpi::LogicalSize::new(800.0, 600.0));
            let window = event_loop
                .create_window(attributes)
                .expect("failed to create winit window");
            let size = window.inner_size();
            self.window_size = (size.width, size.height);
            self.window = Some(window);
        }
    }

    fn window_event(
        &mut self,
        _event_loop: &winit::event_loop::ActiveEventLoop,
        _id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        match event {
            winit::event::WindowEvent::Resized(size) => {
                self.resize = Some((size.width, size.height));
                self.window_size = (size.width, size.height);
            }
            winit::event::WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Some((position.x, position.y));
            }
            winit::event::WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
            }
            winit::event::WindowEvent::MouseInput {
                state: winit::event::ElementState::Pressed,
                button,
                ..
            } => {
                if let Some((x, y)) = self.cursor {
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
            }
            winit::event::WindowEvent::CloseRequested => {
                self.close = true;
            }
            winit::event::WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
            }
            winit::event::WindowEvent::KeyboardInput { event, .. } => {
                self.on_key(&event);
            }
            winit::event::WindowEvent::Focused(false) => {
                // Window lost focus - clear all pressed keys to prevent stuck movement
                self.pressed_movement_keys.clear();
                self.held_keys.clear();
            }
            _ => {}
        }
    }
}

/// Map a physical key and modifiers to a StarstrataInput.
/// Uses plain arguments for testability (tests can't easily construct winit KeyEvent).
#[cfg(feature = "graphics")]
fn map_key(
    physical_key: winit::keyboard::PhysicalKey,
    modifiers: winit::keyboard::ModifiersState,
) -> Option<StarstrataInput> {
    use winit::keyboard::KeyCode;
    let shift = modifiers.shift_key();
    match physical_key {
        winit::keyboard::PhysicalKey::Code(code) => match code {
            KeyCode::KeyW => {
                if shift {
                    Some(StarstrataInput::PanUp)
                } else {
                    Some(StarstrataInput::Up)
                }
            }
            KeyCode::ArrowUp => {
                if shift {
                    Some(StarstrataInput::PanUp)
                } else {
                    Some(StarstrataInput::FaceUp)
                }
            }
            KeyCode::KeyS => {
                if shift {
                    Some(StarstrataInput::PanDown)
                } else {
                    Some(StarstrataInput::Down)
                }
            }
            KeyCode::ArrowDown => {
                if shift {
                    Some(StarstrataInput::PanDown)
                } else {
                    Some(StarstrataInput::FaceDown)
                }
            }
            KeyCode::KeyA => {
                if shift {
                    Some(StarstrataInput::PanLeft)
                } else {
                    Some(StarstrataInput::Left)
                }
            }
            KeyCode::ArrowLeft => {
                if shift {
                    Some(StarstrataInput::PanLeft)
                } else {
                    Some(StarstrataInput::FaceLeft)
                }
            }
            KeyCode::KeyD => {
                if shift {
                    Some(StarstrataInput::PanRight)
                } else {
                    Some(StarstrataInput::Right)
                }
            }
            KeyCode::ArrowRight => {
                if shift {
                    Some(StarstrataInput::PanRight)
                } else {
                    Some(StarstrataInput::FaceRight)
                }
            }
            KeyCode::KeyQ | KeyCode::Escape => Some(StarstrataInput::Quit),
            KeyCode::Space | KeyCode::Period => Some(StarstrataInput::Skip),
            KeyCode::Equal => Some(StarstrataInput::ZoomIn),
            KeyCode::Minus => Some(StarstrataInput::ZoomOut),
            KeyCode::Enter => Some(StarstrataInput::Confirm),
            KeyCode::F3 => Some(StarstrataInput::ToggleDebugOverlay),
            KeyCode::KeyG => Some(StarstrataInput::PickUp),
            KeyCode::KeyE => Some(StarstrataInput::Interact),
            KeyCode::KeyB => Some(StarstrataInput::Build),
            KeyCode::KeyI => Some(StarstrataInput::ToggleInventory),
            KeyCode::F4 => Some(StarstrataInput::TogglePathDebug),
            KeyCode::F5 => Some(StarstrataInput::CycleAtmosOverlay),
            KeyCode::F6 => Some(StarstrataInput::ToggleLighting),
            KeyCode::F7 => Some(StarstrataInput::DebugBoardNextGrid),
            KeyCode::Digit1 => Some(StarstrataInput::SlotKey(0)),
            KeyCode::Digit2 => Some(StarstrataInput::SlotKey(1)),
            KeyCode::Digit3 => Some(StarstrataInput::SlotKey(2)),
            KeyCode::Digit4 => Some(StarstrataInput::SlotKey(3)),
            KeyCode::Digit5 => Some(StarstrataInput::SlotKey(4)),
            KeyCode::Digit6 => Some(StarstrataInput::SlotKey(5)),
            KeyCode::Digit7 => Some(StarstrataInput::SlotKey(6)),
            KeyCode::Digit8 => Some(StarstrataInput::SlotKey(7)),
            KeyCode::Digit9 => Some(StarstrataInput::SlotKey(8)),
            KeyCode::Digit0 => Some(StarstrataInput::SlotKey(9)),
            _ => None,
        },
        winit::keyboard::PhysicalKey::Unidentified(_) => None,
    }
}

/// Returns movement input for the most recently pressed key that's still held.
#[cfg(feature = "graphics")]
impl WinitInputHandler {
    fn take_held_movement(&mut self) -> Vec<StarstrataInput> {
        let mut inputs = Vec::new();
        let shift = self.modifiers.shift_key();

        if let Some(code) = self.last_pressed_movement_key {
            if self.pressed_movement_keys.contains(&code) {
                let (movement, pan) = match code {
                    KeyCode::KeyW | KeyCode::ArrowUp => {
                        (StarstrataInput::Up, StarstrataInput::PanUp)
                    }
                    KeyCode::KeyS | KeyCode::ArrowDown => {
                        (StarstrataInput::Down, StarstrataInput::PanDown)
                    }
                    KeyCode::KeyA | KeyCode::ArrowLeft => {
                        (StarstrataInput::Left, StarstrataInput::PanLeft)
                    }
                    KeyCode::KeyD | KeyCode::ArrowRight => {
                        (StarstrataInput::Right, StarstrataInput::PanRight)
                    }
                    _ => return inputs,
                };
                let is_arrow = matches!(
                    code,
                    KeyCode::ArrowUp
                        | KeyCode::ArrowDown
                        | KeyCode::ArrowLeft
                        | KeyCode::ArrowRight
                );
                if shift {
                    inputs.push(pan);
                } else if !is_arrow {
                    // A held arrow without Shift does nothing: arrows turn
                    // once per press, they don't move.
                    inputs.push(movement);
                }
            }
        }
        inputs
    }

    /// Which helm keys are held right now.
    fn helm_keys(&self) -> starstrata::render::ui::HelmKeys {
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

    /// Returns zoom input for the most recently pressed zoom key that's still held.
    fn take_held_zoom(&mut self) -> Vec<StarstrataInput> {
        let mut inputs = Vec::new();

        if let Some(code) = self.last_pressed_zoom_key {
            if self.pressed_zoom_keys.contains(&code) {
                let zoom = match code {
                    KeyCode::Equal => StarstrataInput::ZoomIn,
                    KeyCode::Minus => StarstrataInput::ZoomOut,
                    _ => return inputs,
                };
                inputs.push(zoom);
            }
        }
        inputs
    }

    /// Handle a keyboard event. Extracted for testability.
    fn on_key(&mut self, event: &winit::event::KeyEvent) {
        self.on_key_inner(
            event.physical_key,
            event.state,
            event.repeat,
            self.modifiers,
        );
    }

    /// Internal key handler with plain arguments for testability.
    /// `window_event` unpacks the `KeyEvent` and calls this.
    fn on_key_inner(
        &mut self,
        physical_key: winit::keyboard::PhysicalKey,
        state: winit::event::ElementState,
        repeat: bool,
        modifiers: winit::keyboard::ModifiersState,
    ) {
        use winit::keyboard::KeyCode;
        let is_movement_key = matches!(
            physical_key,
            winit::keyboard::PhysicalKey::Code(KeyCode::KeyW)
                | winit::keyboard::PhysicalKey::Code(KeyCode::ArrowUp)
                | winit::keyboard::PhysicalKey::Code(KeyCode::KeyS)
                | winit::keyboard::PhysicalKey::Code(KeyCode::ArrowDown)
                | winit::keyboard::PhysicalKey::Code(KeyCode::KeyA)
                | winit::keyboard::PhysicalKey::Code(KeyCode::ArrowLeft)
                | winit::keyboard::PhysicalKey::Code(KeyCode::KeyD)
                | winit::keyboard::PhysicalKey::Code(KeyCode::ArrowRight)
        );
        let is_zoom_key = matches!(
            physical_key,
            winit::keyboard::PhysicalKey::Code(KeyCode::Equal)
                | winit::keyboard::PhysicalKey::Code(KeyCode::Minus)
        );

        // Helper to map movement keys to StarstrataInput
        fn movement_input(code: KeyCode, shift: bool) -> StarstrataInput {
            match code {
                KeyCode::KeyW | KeyCode::ArrowUp => {
                    if shift {
                        StarstrataInput::PanUp
                    } else {
                        StarstrataInput::Up
                    }
                }
                KeyCode::KeyS | KeyCode::ArrowDown => {
                    if shift {
                        StarstrataInput::PanDown
                    } else {
                        StarstrataInput::Down
                    }
                }
                KeyCode::KeyA | KeyCode::ArrowLeft => {
                    if shift {
                        StarstrataInput::PanLeft
                    } else {
                        StarstrataInput::Left
                    }
                }
                KeyCode::KeyD | KeyCode::ArrowRight => {
                    if shift {
                        StarstrataInput::PanRight
                    } else {
                        StarstrataInput::Right
                    }
                }
                _ => unreachable!(),
            }
        }

        if let winit::keyboard::PhysicalKey::Code(code) = physical_key {
            if is_movement_key {
                match state {
                    winit::event::ElementState::Pressed => {
                        self.held_keys.insert(code);
                    }
                    winit::event::ElementState::Released => {
                        self.held_keys.remove(&code);
                    }
                }
            }
        }

        if !is_movement_key && !is_zoom_key {
            // Non-movement, non-zoom keys: only process press (not repeat)
            if state == winit::event::ElementState::Pressed && !repeat {
                if let Some(input) = map_key(physical_key, modifiers) {
                    self.inputs.push(input);
                }
            }
        } else if is_movement_key {
            if let winit::keyboard::PhysicalKey::Code(code) = physical_key {
                match state {
                    winit::event::ElementState::Pressed => {
                        if self.menu_open {
                            // While menu is open: Up/Down push to inputs (including repeats),
                            // and Left/Right push Left/Right for navigating the quantity
                            // prompt. Not added to pressed_movement_keys.
                            // Always push Up/Down/Left/Right (not PanUp/PanDown) while
                            // menu is open, regardless of Shift modifier.
                            if matches!(
                                code,
                                KeyCode::KeyW
                                    | KeyCode::ArrowUp
                                    | KeyCode::KeyS
                                    | KeyCode::ArrowDown
                                    | KeyCode::KeyA
                                    | KeyCode::ArrowLeft
                                    | KeyCode::KeyD
                                    | KeyCode::ArrowRight
                            ) {
                                // While menu is open: Up/Down navigate the menu and
                                // Left/Right navigate the quantity prompt. Not added to
                                // pressed_movement_keys.
                                self.inputs.push(movement_input(code, false));
                            }
                        } else {
                            // Menu closed: an arrow without Shift turns the
                            // player once per press (repeats ignored). WASD,
                            // and arrows with Shift (camera pan), are tracked
                            // as held keys.
                            let face = match code {
                                KeyCode::ArrowUp => Some(StarstrataInput::FaceUp),
                                KeyCode::ArrowDown => Some(StarstrataInput::FaceDown),
                                KeyCode::ArrowLeft => Some(StarstrataInput::FaceLeft),
                                KeyCode::ArrowRight => Some(StarstrataInput::FaceRight),
                                _ => None,
                            };
                            match face {
                                Some(face) if !modifiers.shift_key() => {
                                    if !repeat {
                                        self.inputs.push(face);
                                    }
                                }
                                _ => {
                                    self.pressed_movement_keys.insert(code);
                                    self.last_pressed_movement_key = Some(code);
                                }
                            }
                        }
                    }
                    winit::event::ElementState::Released => {
                        // Always handle releases by removing from pressed_movement_keys,
                        // whether or not the menu is open. This prevents stuck keys
                        // when a key is held while opening the menu, then released while
                        // the menu is open.
                        self.pressed_movement_keys.remove(&code);
                        // If the released key was the last pressed, find a new last pressed
                        if self.last_pressed_movement_key == Some(code) {
                            self.last_pressed_movement_key =
                                self.pressed_movement_keys.iter().next().copied();
                        }
                    }
                }
            }
        } else {
            // Zoom keys: track in pressed set and update last pressed
            if let winit::keyboard::PhysicalKey::Code(code) = physical_key {
                match state {
                    winit::event::ElementState::Pressed => {
                        self.pressed_zoom_keys.insert(code);
                        self.last_pressed_zoom_key = Some(code);
                    }
                    winit::event::ElementState::Released => {
                        self.pressed_zoom_keys.remove(&code);
                        // If the released key was the last pressed, find a new last pressed
                        if self.last_pressed_zoom_key == Some(code) {
                            self.last_pressed_zoom_key =
                                self.pressed_zoom_keys.iter().next().copied();
                        }
                    }
                }
            }
        }
    }
}

fn main() -> io::Result<()> {
    // Install signal handlers for graceful shutdown BEFORE any resource acquisition.
    // Each handler's only job is to set SHUTDOWN (async-signal-safe). The main loop
    // observes SHUTDOWN and breaks, running RAII destructors (GraphicsContext) to
    // restore terminal state.
    flag::register(SIGINT, Arc::clone(&SHUTDOWN))?;
    flag::register(SIGTERM, Arc::clone(&SHUTDOWN))?;
    // NOTE (Windows): SIGTERM delivery is unreliable on Windows; no console Ctrl
    // handler is installed here. This is a documented residual accepted risk.
    // Window-close and the `q` key are alternate shutdown paths. Future mitigation:
    // SetConsoleCtrlHandler. See issue #2 / #3.

    // Resolve launch action via the launcher (CLI parse + options + save/load
    // decision). The launcher stays free of render/input/windowing deps.
    let action = launcher::run().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;

    // --save: create engine, save immediately, exit. No renderer needed.
    if let LauncherAction::Save(slot) = action {
        let mut engine = GameEngine::new_with_test_room();
        let path = autosave_path(slot);
        save_game(&mut engine, &path)?;
        println!("Saved game to {}", path.display());
        return Ok(());
    }

    // Benchmark: launcher::run() already printed the placeholder; exit.
    if matches!(action, LauncherAction::Benchmark) {
        return Ok(());
    }

    // Build engine: load from --load path, or start a new game.
    let (mut engine, options, renderer) = match action {
        LauncherAction::Load(path, options, renderer) => {
            let engine = load_game(Path::new(&path))?;
            (engine, options, renderer)
        }
        LauncherAction::NewGame(options, renderer) => {
            let defs = new_game_defs()?;
            (
                GameEngine::new_demo_scene_with_defs(defs),
                options,
                renderer,
            )
        }
        _ => unreachable!("Save/Benchmark handled above"),
    };
    engine.set_debug(options.debug);

    // Resolve renderer (explicit CLI > options > Auto) before raw mode.
    let resolved = resolve_renderer(Some(renderer), renderer, &options)?;

    // Default action: run game loop with the (new or loaded) engine.
    match resolved {
        ResolvedRenderer::Terminal { backend } => {
            run_terminal_loop(options, options.debug, backend, engine)
        }
        #[cfg(feature = "graphics")]
        ResolvedRenderer::Graphics {
            backend,
            event_loop,
            mut handler,
        } => run_graphics_loop(
            options,
            options.debug,
            backend,
            *event_loop,
            &mut handler,
            engine,
        ),
    }
}

/// Terminal-mode game loop. Enters raw terminal mode via GraphicsContext RAII
/// guard (owned for the lifetime of the loop).
fn run_terminal_loop(
    options: Options,
    debug: bool,
    mut backend: RenderBackend,
    mut engine: GameEngine,
) -> io::Result<()> {
    // Enter raw terminal mode via GraphicsContext RAII guard.
    // Renderer is constructed above (before raw mode) and owned by this loop.
    let _graphics = GraphicsContext::new(Arc::clone(&SHUTDOWN))?;

    engine.set_debug(debug);

    // Create viewport from options.resolution (u16→u32 is lossless; viewport
    // then clamps to 1..=u16::MAX).
    let mut viewport = Viewport::new(options.resolution.0 as u32, options.resolution.1 as u32);

    // Fixed timestep parameters
    let tick_rate = options.tick_rate.max(1); // Prevent division by zero
    let tick_duration = Duration::from_secs_f64(1.0 / tick_rate as f64);
    let mut last_tick = Instant::now();

    // Main loop
    loop {
        // Check for shutdown signal
        if SHUTDOWN.load(Ordering::SeqCst) {
            break;
        }

        // Poll input (non-blocking, 0 timeout)
        if let Some(input) = poll_input(0)? {
            match input {
                StarstrataInput::Up => engine.enqueue_move(MoveIntent::up()),
                StarstrataInput::Down => engine.enqueue_move(MoveIntent::down()),
                StarstrataInput::Left => engine.enqueue_move(MoveIntent::left()),
                StarstrataInput::Right => engine.enqueue_move(MoveIntent::right()),
                StarstrataInput::FaceUp
                | StarstrataInput::FaceDown
                | StarstrataInput::FaceLeft
                | StarstrataInput::FaceRight => {
                    if let Some((dx, dy)) = starstrata::render::input::face_direction(input) {
                        engine.enqueue(starstrata::game::world::PlayerCommand::Face { dx, dy });
                    }
                }
                StarstrataInput::Quit => break,
                StarstrataInput::Skip => {} // No-op, just consume a tick
                StarstrataInput::ZoomIn | StarstrataInput::ZoomOut => {} // No camera in terminal mode
                StarstrataInput::PanUp
                | StarstrataInput::PanDown
                | StarstrataInput::PanLeft
                | StarstrataInput::PanRight => {} // No camera pan in terminal mode
                StarstrataInput::ToggleDebugOverlay => {} // No debug overlay in terminal mode
                StarstrataInput::Confirm => {}            // No menu in terminal mode yet
                StarstrataInput::Build => {}              // No build menu in terminal mode
                StarstrataInput::ToggleInventory => {} // Not mapped in terminal mode (keeps text list)
                StarstrataInput::TogglePathDebug => {} // No path debug in terminal mode
                StarstrataInput::CycleAtmosOverlay => {} // No atmosphere overlay in terminal mode
                StarstrataInput::ToggleLighting => {}  // No lighting toggle in terminal mode
                StarstrataInput::DebugBoardNextGrid => {} // Graphics mode only
                StarstrataInput::MouseLeft { .. } | StarstrataInput::MouseRight { .. } => {} // No mouse in terminal mode
                StarstrataInput::Interact => {
                    engine.enqueue(starstrata::game::world::PlayerCommand::Interact)
                }
                StarstrataInput::PickUp => {
                    // Terminal mode: pick up the whole stack of the highest-id
                    // item on the player's tile (keeps today's behavior).
                    let snapshot = build_snapshot(&mut engine);
                    let item = snapshot
                        .ground_items
                        .iter()
                        .map(|row| row.id)
                        .max()
                        .unwrap_or(0);
                    engine.enqueue(starstrata::game::world::PlayerCommand::PickUp {
                        item,
                        count: u16::MAX,
                    })
                }
                StarstrataInput::Drop(slot) => {
                    // Terminal mode: instant whole-stack drop.
                    engine.enqueue(starstrata::game::world::PlayerCommand::Drop {
                        slot,
                        count: u16::MAX,
                    })
                }
                StarstrataInput::SlotKey(slot) => {
                    // Terminal mode: instant whole-stack drop.
                    engine.enqueue(starstrata::game::world::PlayerCommand::Drop {
                        slot,
                        count: u16::MAX,
                    })
                }
            }
        }

        // Fixed timestep: only tick when enough time has elapsed
        let elapsed = last_tick.elapsed();
        if elapsed >= tick_duration {
            // Advance simulation
            engine.tick();

            last_tick = Instant::now();
        } else {
            // Sleep for the remainder of the tick duration in bounded increments,
            // checking SHUTDOWN between chunks so signal-to-exit latency is
            // bounded to ~50 ms instead of a full tick.
            let mut remaining = tick_duration - elapsed;
            while remaining > Duration::ZERO && !SHUTDOWN.load(Ordering::SeqCst) {
                let step = remaining.min(Duration::from_millis(50));
                thread::sleep(step);
                remaining = remaining.saturating_sub(step);
            }
        }

        // Check for terminal resize
        if let Ok((w, h)) = crossterm::terminal::size() {
            // crossterm::terminal::size() returns (u16, u16); convert to u32
            // at the boundary before comparing against the viewport's u32 size.
            let (w, h) = (w as u32, h as u32);
            if w != viewport.width() || h != viewport.height() {
                viewport.set_size(w, h);
                if let Err(e) = backend.resize(w, h) {
                    eprintln!("Warning: failed to resize backend: {}", e);
                }
            }
        }

        // Build render snapshot from engine (never stale),
        // then draw via the owned backend.
        let snapshot = build_snapshot(&mut engine);
        backend.draw(&snapshot)?;
    }

    // `GraphicsContext` restores raw mode / alternate screen on drop.
    Ok(())
}

/// Load graphics assets (font + sprites) into the renderer.
///
/// Loads the font and sprites from the repository's `assets/` folder. All
/// failures are non-fatal: a warning is printed and rendering continues
/// without the missing asset.
#[cfg(feature = "graphics")]
fn load_graphics_assets(renderer: &mut dyn GraphicsRenderer) {
    let assets_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    for warning in renderer.assets_mut().load_from(&assets_root) {
        eprintln!("Warning: {warning}");
    }
}

/// The graphics renderer behind `backend` (GPU or CPU), or `None` for the
/// terminal renderer.
#[cfg(feature = "graphics")]
fn graphics_renderer(backend: &mut RenderBackend) -> Option<&mut dyn GraphicsRenderer> {
    let any = backend.as_any_mut();
    if any.is::<WgpuRenderer>() {
        return any
            .downcast_mut::<WgpuRenderer>()
            .map(|r| r as &mut dyn GraphicsRenderer);
    }
    any.downcast_mut::<SoftbufferRenderer>()
        .map(|r| r as &mut dyn GraphicsRenderer)
}

/// Window pixel `(x, y)` as a framebuffer pixel.
#[cfg(feature = "graphics")]
fn window_to_fb(
    handler: &WinitInputHandler,
    backend: &RenderBackend,
    x: i32,
    y: i32,
) -> (f32, f32) {
    starstrata::render::mouse::window_to_framebuffer(
        f64::from(x),
        f64::from(y),
        handler.window_size,
        (backend.width(), backend.height()),
    )
}

/// The view-grid tile under framebuffer pixel `(fx, fy)`, if any.
#[cfg(feature = "graphics")]
fn tile_under(backend: &mut RenderBackend, fx: f32, fy: f32) -> Option<(u16, u16)> {
    let renderer = graphics_renderer(backend)?;
    let (wx, wy) = renderer.camera_mut().screen_to_world(fx, fy);
    let (tx, ty) = (wx.floor(), wy.floor());
    let in_range = |v: f32| (0.0..=f32::from(u16::MAX)).contains(&v);
    (in_range(tx) && in_range(ty)).then_some((tx as u16, ty as u16))
}

/// The player's tile and facing on the view grid, for click reach.
#[cfg(feature = "graphics")]
fn player_at(engine: &GameEngine) -> Option<starstrata::render::mouse::PlayerAt> {
    let pos = engine.player_position()?;
    Some(starstrata::render::mouse::PlayerAt {
        x: pos.x,
        y: pos.y,
        facing: engine.player_facing()?,
    })
}

/// A menu element moved, if needed, so all of it is on screen.
#[cfg(feature = "graphics")]
fn fit_on_screen(
    backend: &mut RenderBackend,
    element: starstrata::render::ui::UiElement,
) -> starstrata::render::ui::UiElement {
    use starstrata::render::graphics::ui_draw::element_menu_layout;
    let (fb_w, fb_h) = (backend.width() as i32, backend.height() as i32);
    let Some(renderer) = graphics_renderer(backend) else {
        return element;
    };
    let Some(font) = renderer.assets_mut().font.as_ref() else {
        return element;
    };
    let Some(layout) = element_menu_layout(font, &element) else {
        return element;
    };
    let dx = (fb_w - (layout.panel_x + layout.panel_w as i32)).min(0);
    let dy = (fb_h - (layout.panel_y + layout.panel_h as i32)).min(0);
    match element {
        starstrata::render::ui::UiElement::Menu {
            anchor,
            x,
            y,
            title,
            rows,
            dimmed,
            selected,
            size,
        } => starstrata::render::ui::UiElement::Menu {
            anchor,
            x: (x + dx).max(0),
            y: (y as i32 + dy).max(0) as u32,
            title,
            rows,
            dimmed,
            selected,
            size,
        },
        other => other,
    }
}

/// Where framebuffer pixel `(fx, fy)` lands on a menu element: `None`
/// outside it, `Some(None)` on its title, `Some(Some(row))` on a row.
#[cfg(feature = "graphics")]
fn menu_hit(
    backend: &mut RenderBackend,
    element: &starstrata::render::ui::UiElement,
    fx: f32,
    fy: f32,
) -> Option<Option<usize>> {
    let renderer = graphics_renderer(backend)?;
    let font = renderer.assets_mut().font.as_ref()?;
    starstrata::render::graphics::ui_draw::menu_hit(font, element, fx as i32, fy as i32)
}

/// Screens a click can open, and the transient message.
#[cfg(feature = "graphics")]
struct ClickTargets<'a> {
    build: &'a mut Option<starstrata::render::ui::BuildScreen>,
    look: &'a mut Option<starstrata::render::mouse::LookScreen>,
    message: &'a mut Option<(String, Instant)>,
}

/// Apply what a click on tile `(x, y)` decided.
#[cfg(feature = "graphics")]
fn apply_click(
    effect: starstrata::render::mouse::ClickEffect,
    engine: &mut GameEngine,
    (x, y): (u16, u16),
    targets: ClickTargets<'_>,
) {
    use starstrata::render::mouse::ClickEffect;
    match effect {
        ClickEffect::None => {}
        ClickEffect::Enqueue { commands, message } => {
            for command in commands {
                engine.enqueue(command);
            }
            if let Some(text) = message {
                *targets.message = Some((text.to_string(), Instant::now()));
            }
        }
        ClickEffect::Look(screen) => *targets.look = Some(screen),
        ClickEffect::Build { face } => {
            let rows: Vec<_> = starstrata::render::snapshot::site_menu_at(engine, x, y)
                .into_iter()
                .filter(|row| {
                    matches!(
                        row.command,
                        starstrata::game::world::PlayerCommand::PlaceSite {
                            action: starstrata::game::SiteAction::Build(_)
                        }
                    )
                })
                .collect();
            if rows.is_empty() {
                *targets.message = Some(("Nothing to build here".to_string(), Instant::now()));
                return;
            }
            if let Some((dx, dy)) = face {
                engine.enqueue(starstrata::game::world::PlayerCommand::Face { dx, dy });
            }
            *targets.build = Some(starstrata::render::ui::BuildScreen::open(&rows));
        }
    }
}

/// The definitions a new game starts with: the files in `assets/defs/`
/// (stored in the save from then on). A missing folder falls back to the
/// built-in copy; a file with a mistake stops the launch with the reason, so
/// an edit never silently does nothing.
fn new_game_defs() -> io::Result<starstrata::game::Defs> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/defs");
    if !dir.is_dir() {
        eprintln!(
            "Note: {} not found; using the built-in definitions",
            dir.display()
        );
        return Ok(starstrata::game::Defs::builtin().clone());
    }
    starstrata::game::Defs::load_dir(&dir)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("definitions: {e}")))
}

/// Graphics-mode game loop. Does NOT enter raw terminal mode (per P1-4:
/// "Do NOT enter raw terminal mode before graphics init when graphics mode is
/// selected"). Pumps winit events non-blocking each tick, handles window
/// resize, and presents each frame after drawing.
#[cfg(feature = "graphics")]
fn run_graphics_loop(
    options: Options,
    debug: bool,
    mut backend: RenderBackend,
    mut event_loop: winit::event_loop::EventLoop<()>,
    handler: &mut WinitInputHandler,
    mut engine: GameEngine,
) -> io::Result<()> {
    // Camera pan/zoom constants (world units per tick / per press).
    const PAN_STEP: f32 = 1.0;
    // Multiplicative zoom factor per step (zoom *= 1.1 for in, /= 1.1 for out).
    const ZOOM_FACTOR: f32 = 1.1;
    // Longest wait between frames while a grid moves (about 60 frames/s).
    const FRAME_INTERVAL: Duration = Duration::from_millis(16);

    // Load graphics assets (font + sprites) into the renderer.
    if let Some(renderer) = graphics_renderer(&mut backend) {
        load_graphics_assets(renderer);
    }

    engine.set_debug(debug);

    // Create viewport from options.resolution (u16→u32 is lossless; viewport
    // then clamps to 1..=u16::MAX).
    let mut viewport = Viewport::new(options.resolution.0 as u32, options.resolution.1 as u32);

    // Fixed timestep parameters
    let tick_rate = options.tick_rate.max(1); // Prevent division by zero
    let tick_duration = Duration::from_secs_f64(1.0 / tick_rate as f64);
    let mut last_tick = Instant::now();

    // Debug overlay visibility (presentation state only, not part of simulation).
    // Only used in graphics mode (feature = "graphics").
    #[cfg(feature = "graphics")]
    let mut overlay_visible = false;

    // Path debug visibility (F4 path dots, presentation state only).
    #[cfg(feature = "graphics")]
    let mut path_debug_visible = false;

    // Atmosphere overlay mode (F5, presentation state only).
    #[cfg(feature = "graphics")]
    let mut atmos_overlay = starstrata::render::atmos_colors::AtmosOverlayMode::Off;

    // Lighting master toggle (F6, presentation state only).
    #[cfg(feature = "graphics")]
    let mut lighting_enabled = true;

    // Inventory screen (presentation only, not part of simulation).
    #[cfg(feature = "graphics")]
    let mut inventory: Option<starstrata::render::ui::InventoryScreen> = None;

    // Pick-up screen (presentation only, not part of simulation).
    #[cfg(feature = "graphics")]
    let mut pickup: Option<starstrata::render::ui::PickUpScreen> = None;

    // Build screen (presentation only, not part of simulation).
    #[cfg(feature = "graphics")]
    let mut build: Option<starstrata::render::ui::BuildScreen> = None;

    // Helm menu (presentation only, not part of simulation).
    #[cfg(feature = "graphics")]
    let mut helm: Option<starstrata::render::ui::HelmScreen> = None;

    // The helm controls last sent to the engine, while piloting.
    #[cfg(feature = "graphics")]
    let mut helm_sent: Option<(i8, i8, i8)> = None;

    // The right-click menu and the detailed look window (presentation only).
    let mut context: Option<starstrata::render::mouse::ContextMenu> = None;
    let mut look_screen: Option<starstrata::render::mouse::LookScreen> = None;

    // The hovered tile's look, kept until the cursor moves to another tile
    // or the game ticks: `(tile, tick, look)`.
    let mut hover: Option<((u16, u16), u64, starstrata::game::TileLook)> = None;

    // Transient message shown for 2 seconds (presentation only).
    #[cfg(feature = "graphics")]
    let mut message: Option<(String, Instant)> = None;

    // Main loop
    loop {
        // Check for shutdown signal
        if SHUTDOWN.load(Ordering::SeqCst) {
            break;
        }

        // Update handler's menu_open state before pumping events
        handler.menu_open = inventory.is_some()
            || pickup.is_some()
            || build.is_some()
            || helm.is_some()
            || context.is_some()
            || look_screen.is_some();

        // Calculate time until next tick and pump winit events with that
        // timeout. This blocks until either an event arrives or the tick
        // is due, avoiding a busy spin.
        // While a grid is moving, wake at least every 16 ms so frames
        // between ticks can draw it gliding.
        let elapsed = last_tick.elapsed();
        let mut remaining = tick_duration.saturating_sub(elapsed);
        if engine.grids.iter().any(|g| g.moving()) {
            remaining = remaining.min(FRAME_INTERVAL);
        }
        let status = event_loop.pump_app_events(Some(remaining), handler);
        if matches!(status, winit::platform::pump_events::PumpStatus::Exit(_)) {
            break;
        }

        // Process queued winit inputs into engine intents / camera controls.
        // Arrow/WASD keys move the player in the simulation (same as terminal
        // mode). The camera follows the player automatically after each tick.
        // +/- keys zoom the camera.
        let mut quit = false;
        let inputs = std::mem::take(&mut handler.inputs);
        for input in inputs {
            // Route input: if menu is open, send to menu; otherwise to game.
            let route = starstrata::render::ui::route_input(
                inventory.is_some()
                    || pickup.is_some()
                    || build.is_some()
                    || helm.is_some()
                    || context.is_some()
                    || look_screen.is_some(),
                input,
            );
            // At a helm, WASD and the arrows fly the ship (read from the held
            // keys below): they neither walk nor turn the player.
            let piloting = engine.piloting().is_some();
            match route {
                starstrata::render::ui::Route::Menu => {
                    let mut input = input;
                    let click = match input {
                        StarstrataInput::MouseLeft { x, y }
                        | StarstrataInput::MouseRight { x, y } => {
                            Some(window_to_fb(handler, &backend, x, y))
                        }
                        _ => None,
                    };
                    // The right-click menu and the look window sit on top.
                    if let Some(menu) = &mut context {
                        use starstrata::render::mouse::MenuEffect;
                        let effect = match click {
                            Some((fx, fy)) => {
                                let element = fit_on_screen(&mut backend, menu.element());
                                match menu_hit(&mut backend, &element, fx, fy) {
                                    None => MenuEffect::Close,
                                    Some(row) => match row {
                                        Some(_) => menu.click(row),
                                        None => MenuEffect::None,
                                    },
                                }
                            }
                            None => menu.handle(input),
                        };
                        match effect {
                            MenuEffect::None => {}
                            MenuEffect::Close => context = None,
                            MenuEffect::Choose(choice) => {
                                let look = menu.look.clone();
                                context = None;
                                if let Some(player) = player_at(&engine) {
                                    let effect = starstrata::render::mouse::apply_choice(
                                        &choice, &look, player,
                                    );
                                    apply_click(
                                        effect,
                                        &mut engine,
                                        (look.x, look.y),
                                        ClickTargets {
                                            build: &mut build,
                                            look: &mut look_screen,
                                            message: &mut message,
                                        },
                                    );
                                }
                            }
                        }
                        continue;
                    }
                    if let Some(screen) = &mut look_screen {
                        if click.is_some()
                            || screen.handle(input) == starstrata::render::mouse::MenuEffect::Close
                        {
                            look_screen = None;
                        }
                        continue;
                    }
                    // On a keyboard menu, a click on a row picks it (as
                    // Enter would), a click outside closes it (as Esc).
                    if let Some((fx, fy)) = click {
                        let (win_w, win_h) = (backend.width(), backend.height());
                        let snapshot = build_snapshot(&mut engine);
                        let elements = if let Some(screen) = &pickup {
                            screen.elements(&snapshot.ground_items, win_w, win_h)
                        } else if let Some(screen) = &inventory {
                            screen.elements(&snapshot.inventory, win_w, win_h)
                        } else if let Some(screen) = &build {
                            screen.elements(win_w, win_h)
                        } else if let Some(screen) = &helm {
                            screen.elements(win_w, win_h)
                        } else {
                            Vec::new()
                        };
                        // The topmost menu element (a prompt draws last).
                        let hit = elements
                            .iter()
                            .rev()
                            .find(|e| matches!(e, starstrata::render::ui::UiElement::Menu { .. }))
                            .map(|e| menu_hit(&mut backend, e, fx, fy));
                        let menu = if let Some(screen) = &mut pickup {
                            screen.prompt.is_none().then_some(&mut screen.menu)
                        } else if let Some(screen) = &mut inventory {
                            screen.prompt.is_none().then_some(&mut screen.menu)
                        } else if let Some(screen) = &mut build {
                            Some(&mut screen.menu)
                        } else {
                            helm.as_mut().map(|screen| &mut screen.menu)
                        };
                        input = match hit {
                            Some(None) | None => StarstrataInput::Quit,
                            Some(Some(None)) => continue,
                            Some(Some(Some(row))) => {
                                if let Some(menu) = menu {
                                    menu.selected = row;
                                }
                                StarstrataInput::Confirm
                            }
                        };
                    }
                    if let Some(screen) = &mut pickup {
                        let snapshot = build_snapshot(&mut engine);
                        let rows = &snapshot.ground_items;
                        match screen.handle(input, rows) {
                            starstrata::render::ui::PickUpEffect::None => {}
                            starstrata::render::ui::PickUpEffect::Close => {
                                handler.pressed_movement_keys.clear();
                                handler.last_pressed_movement_key = None;
                                pickup = None;
                            }
                            starstrata::render::ui::PickUpEffect::Enqueue(cmd) => {
                                engine.enqueue(cmd);
                            }
                            starstrata::render::ui::PickUpEffect::Message(text) => {
                                message = Some((text, Instant::now()));
                            }
                        }
                    } else if let Some(screen) = &mut inventory {
                        let snapshot = build_snapshot(&mut engine);
                        let rows = &snapshot.inventory;
                        match screen.handle(input, rows) {
                            starstrata::render::ui::ScreenEffect::None => {}
                            starstrata::render::ui::ScreenEffect::Close => {
                                // Clear pressed keys at the moment the screen closes,
                                // so a key held while the screen was open doesn't start
                                // walking the player.
                                handler.pressed_movement_keys.clear();
                                handler.last_pressed_movement_key = None;
                                inventory = None;
                            }
                            starstrata::render::ui::ScreenEffect::Enqueue(cmd) => {
                                engine.enqueue(cmd);
                                // The screen stays open after a drop; refresh the
                                // selection clamp against the (possibly shrunk)
                                // inventory on the next input.
                            }
                        }
                    } else if let Some(screen) = &mut build {
                        match screen.handle(input) {
                            starstrata::render::ui::BuildEffect::None => {}
                            starstrata::render::ui::BuildEffect::Close => {
                                handler.pressed_movement_keys.clear();
                                handler.last_pressed_movement_key = None;
                                build = None;
                            }
                            starstrata::render::ui::BuildEffect::Enqueue(cmd) => {
                                engine.enqueue(cmd);
                                // Show hint for build/deconstruct placement.
                                if let Some(hint) = starstrata::render::ui::build_hint(&cmd) {
                                    message = Some((hint, Instant::now()));
                                }
                                handler.pressed_movement_keys.clear();
                                handler.last_pressed_movement_key = None;
                                build = None;
                            }
                            starstrata::render::ui::BuildEffect::Message(text) => {
                                message = Some((text, Instant::now()));
                            }
                        }
                    } else if let Some(screen) = &mut helm {
                        match screen.handle(input) {
                            starstrata::render::ui::BuildEffect::None => {}
                            starstrata::render::ui::BuildEffect::Close => {
                                helm = None;
                            }
                            starstrata::render::ui::BuildEffect::Enqueue(cmd) => {
                                engine.enqueue(cmd);
                                helm = None;
                            }
                            starstrata::render::ui::BuildEffect::Message(text) => {
                                message = Some((text, Instant::now()));
                            }
                        }
                    }
                }
                starstrata::render::ui::Route::Game => {
                    match input {
                        StarstrataInput::Quit => {
                            quit = true;
                        }
                        StarstrataInput::Interact if piloting => {
                            // At a helm, E opens the helm menu.
                            helm = Some(starstrata::render::ui::HelmScreen::open(
                                engine.piloted_grid_docked(),
                                engine.dock_check(),
                            ));
                        }
                        StarstrataInput::Interact => {
                            engine.enqueue(starstrata::game::world::PlayerCommand::Interact);
                        }
                        StarstrataInput::MouseLeft { x, y } => {
                            let (fx, fy) = window_to_fb(handler, &backend, x, y);
                            let tile = tile_under(&mut backend, fx, fy);
                            let look = tile.and_then(|(tx, ty)| engine.look_at(tx, ty));
                            if let (Some(look), Some(player)) = (look, player_at(&engine)) {
                                // At a helm the hands are busy: a click only looks.
                                let effect = if piloting {
                                    starstrata::render::mouse::ClickEffect::Look(
                                        starstrata::render::mouse::LookScreen::detailed(&look),
                                    )
                                } else {
                                    starstrata::render::mouse::left_click(&look, player)
                                };
                                apply_click(
                                    effect,
                                    &mut engine,
                                    (look.x, look.y),
                                    ClickTargets {
                                        build: &mut build,
                                        look: &mut look_screen,
                                        message: &mut message,
                                    },
                                );
                            }
                        }
                        StarstrataInput::MouseRight { x, y } => {
                            let (fx, fy) = window_to_fb(handler, &backend, x, y);
                            if let Some((tx, ty)) = tile_under(&mut backend, fx, fy) {
                                if let Some(look) = engine.look_at(tx, ty) {
                                    let rows = if piloting {
                                        Vec::new()
                                    } else {
                                        starstrata::render::snapshot::site_menu_at(
                                            &mut engine,
                                            tx,
                                            ty,
                                        )
                                    };
                                    context = Some(starstrata::render::mouse::ContextMenu::open(
                                        &look,
                                        (fx as i32, fy as i32),
                                        &rows,
                                    ));
                                }
                            }
                        }
                        StarstrataInput::FaceUp
                        | StarstrataInput::FaceDown
                        | StarstrataInput::FaceLeft
                        | StarstrataInput::FaceRight
                        | StarstrataInput::Up
                        | StarstrataInput::Down
                        | StarstrataInput::Left
                        | StarstrataInput::Right
                            if piloting => {}
                        StarstrataInput::ZoomIn => {
                            if let Some(sr) = graphics_renderer(&mut backend) {
                                let cam = sr.camera_mut();
                                cam.set_zoom(cam.zoom() * ZOOM_FACTOR);
                            }
                        }
                        StarstrataInput::ZoomOut => {
                            if let Some(sr) = graphics_renderer(&mut backend) {
                                let cam = sr.camera_mut();
                                cam.set_zoom(cam.zoom() / ZOOM_FACTOR);
                            }
                        }
                        StarstrataInput::Skip => {} // No-op, just consume a tick
                        StarstrataInput::Confirm => {} // No menu to act on when closed
                        StarstrataInput::Build => {
                            let snapshot = build_snapshot(&mut engine);
                            if snapshot.site_menu.is_empty() {
                                message =
                                    Some(("Nothing to build here".to_string(), Instant::now()));
                            } else {
                                build = Some(starstrata::render::ui::BuildScreen::open(
                                    &snapshot.site_menu,
                                ));
                            }
                        }
                        StarstrataInput::PickUp => {
                            // No screen is open (Route::Game): decide what G does
                            // using the pick-up list logic.
                            let snapshot = build_snapshot(&mut engine);
                            let rows = &snapshot.ground_items;
                            match starstrata::render::ui::pick_up_pressed(rows) {
                                starstrata::render::ui::PickUpStart::Nothing => {}
                                starstrata::render::ui::PickUpStart::Enqueue(cmd) => {
                                    engine.enqueue(cmd);
                                }
                                starstrata::render::ui::PickUpStart::Message(text) => {
                                    message = Some((text, Instant::now()));
                                }
                                starstrata::render::ui::PickUpStart::Open(screen) => {
                                    pickup = Some(screen);
                                }
                            }
                        }
                        StarstrataInput::FaceUp
                        | StarstrataInput::FaceDown
                        | StarstrataInput::FaceLeft
                        | StarstrataInput::FaceRight => {
                            // Arrow keys: turn in place.
                            if let Some((dx, dy)) = starstrata::render::input::face_direction(input)
                            {
                                engine.enqueue(starstrata::game::world::PlayerCommand::Face {
                                    dx,
                                    dy,
                                });
                            }
                        }
                        StarstrataInput::Drop(slot) => {
                            // Instant whole-stack drop outside the menu (matches
                            // terminal mode behavior).
                            engine.enqueue(starstrata::game::world::PlayerCommand::Drop {
                                slot,
                                count: u16::MAX,
                            });
                        }
                        StarstrataInput::SlotKey(slot) => {
                            // Outside the menu, open the inventory on that item's row
                            // and drop nothing.
                            let snapshot = build_snapshot(&mut engine);
                            let rows = &snapshot.inventory;
                            inventory = Some(starstrata::render::ui::InventoryScreen::open(
                                rows,
                                Some(slot),
                            ));
                        }
                        StarstrataInput::Up
                        | StarstrataInput::Down
                        | StarstrataInput::Left
                        | StarstrataInput::Right => {
                            // Move the player in the simulation (same as terminal mode).
                            let intent = match input {
                                StarstrataInput::Up => MoveIntent::up(),
                                StarstrataInput::Down => MoveIntent::down(),
                                StarstrataInput::Left => MoveIntent::left(),
                                StarstrataInput::Right => MoveIntent::right(),
                                _ => unreachable!(),
                            };
                            engine.enqueue_move(intent);
                        }
                        // Pan the camera independently of the player (Shift + arrow keys).
                        StarstrataInput::PanUp => {
                            if let Some(sr) = graphics_renderer(&mut backend) {
                                let cam = sr.camera_mut();
                                let (x, y) = cam.position();
                                cam.set_position(x, y - PAN_STEP);
                            }
                        }
                        StarstrataInput::PanDown => {
                            if let Some(sr) = graphics_renderer(&mut backend) {
                                let cam = sr.camera_mut();
                                let (x, y) = cam.position();
                                cam.set_position(x, y + PAN_STEP);
                            }
                        }
                        StarstrataInput::PanLeft => {
                            if let Some(sr) = graphics_renderer(&mut backend) {
                                let cam = sr.camera_mut();
                                let (x, y) = cam.position();
                                cam.set_position(x - PAN_STEP, y);
                            }
                        }
                        StarstrataInput::PanRight => {
                            if let Some(sr) = graphics_renderer(&mut backend) {
                                let cam = sr.camera_mut();
                                let (x, y) = cam.position();
                                cam.set_position(x + PAN_STEP, y);
                            }
                        }
                        StarstrataInput::ToggleDebugOverlay => {
                            overlay_visible = !overlay_visible;
                        }
                        StarstrataInput::TogglePathDebug => {
                            path_debug_visible = !path_debug_visible;
                        }
                        StarstrataInput::CycleAtmosOverlay => {
                            atmos_overlay.cycle();
                        }
                        StarstrataInput::ToggleLighting => {
                            lighting_enabled = !lighting_enabled;
                        }
                        StarstrataInput::DebugBoardNextGrid => {
                            engine.enqueue(
                                starstrata::game::world::PlayerCommand::DebugBoardNextGrid,
                            );
                        }
                        StarstrataInput::ToggleInventory => {
                            // Open the inventory menu with current inventory rows.
                            // When the menu is already open, `I` is routed to
                            // `Route::Menu` and closes it there.
                            let snapshot = build_snapshot(&mut engine);
                            let rows = &snapshot.inventory;
                            inventory =
                                Some(starstrata::render::ui::InventoryScreen::open(rows, None));
                        }
                    }
                }
            }
        }

        // At a helm, the held keys are the helm controls. Send them when
        // they change; a menu open on top lets go of every control.
        if engine.piloting().is_some() {
            let menu_open = inventory.is_some()
                || pickup.is_some()
                || build.is_some()
                || helm.is_some()
                || context.is_some()
                || look_screen.is_some();
            let want = if menu_open {
                (0, 0, 0)
            } else {
                starstrata::render::ui::helm_controls(
                    &handler.helm_keys(),
                    handler.modifiers.shift_key(),
                )
            };
            let current =
                helm_sent.or_else(|| engine.piloting().map(|p| (p.forward, p.strafe, p.turn)));
            if current != Some(want) {
                let (forward, strafe, turn) = want;
                engine.enqueue(starstrata::game::world::PlayerCommand::Helm {
                    forward,
                    strafe,
                    turn,
                });
                helm_sent = Some(want);
            }
        } else {
            helm_sent = None;
            helm = None;
        }

        // Process held movement keys for continuous movement.
        // Held keys are swallowed while a screen is open.
        if inventory.is_none()
            && pickup.is_none()
            && helm.is_none()
            && context.is_none()
            && look_screen.is_none()
        {
            let piloting = engine.piloting().is_some();
            // Use the helper to only enqueue when queue is empty (prevents backlog).
            let held_inputs = handler.take_held_movement();
            for input in held_inputs {
                match input {
                    StarstrataInput::Up
                    | StarstrataInput::Down
                    | StarstrataInput::Left
                    | StarstrataInput::Right
                        if piloting => {}
                    StarstrataInput::Up
                    | StarstrataInput::Down
                    | StarstrataInput::Left
                    | StarstrataInput::Right => {
                        // Movement keys: only enqueue if queue is empty (one per tick max)
                        if let Some(intent) =
                            held_move_to_enqueue(engine.queued_intents(), Some(input))
                        {
                            engine.enqueue_move(intent);
                        }
                    }
                    StarstrataInput::PanUp
                    | StarstrataInput::PanDown
                    | StarstrataInput::PanLeft
                    | StarstrataInput::PanRight => {
                        // Pan inputs: not rate-limited by queue, apply directly to camera
                        if let Some(sr) = graphics_renderer(&mut backend) {
                            let cam = sr.camera_mut();
                            let (x, y) = cam.position();
                            match input {
                                StarstrataInput::PanUp => cam.set_position(x, y - PAN_STEP),
                                StarstrataInput::PanDown => cam.set_position(x, y + PAN_STEP),
                                StarstrataInput::PanLeft => cam.set_position(x - PAN_STEP, y),
                                StarstrataInput::PanRight => cam.set_position(x + PAN_STEP, y),
                                _ => unreachable!(),
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        // Process held zoom keys for continuous zoom.
        // Held keys are swallowed while a screen is open.
        if inventory.is_none() && pickup.is_none() {
            // Use multiplicative steps scaled by dt so zoom speed is frame-rate independent.
            let held_zoom_inputs = handler.take_held_zoom();
            for input in held_zoom_inputs {
                match input {
                    StarstrataInput::ZoomIn => {
                        if let Some(sr) = graphics_renderer(&mut backend) {
                            let cam = sr.camera_mut();
                            let dt = tick_duration.as_secs_f32();
                            let new_zoom = starstrata::render::graphics::camera::Camera::zoom_step(
                                cam.zoom(),
                                1,
                                dt,
                            );
                            cam.set_zoom(new_zoom);
                        }
                    }
                    StarstrataInput::ZoomOut => {
                        if let Some(sr) = graphics_renderer(&mut backend) {
                            let cam = sr.camera_mut();
                            let dt = tick_duration.as_secs_f32();
                            let new_zoom = starstrata::render::graphics::camera::Camera::zoom_step(
                                cam.zoom(),
                                -1,
                                dt,
                            );
                            cam.set_zoom(new_zoom);
                        }
                    }
                    _ => {}
                }
            }
        }

        if quit || handler.close {
            break;
        }

        // Handle window resize.
        if let Some((w, h)) = handler.resize.take() {
            if w != viewport.width() || h != viewport.height() {
                viewport.set_size(w, h);
                // Use fit_framebuffer to clamp to max framebuffer size and letterbox
                let (fb_w, fb_h, _offset_x, _offset_y) =
                    starstrata::render::graphics::camera::Camera::fit_framebuffer(w, h);
                if let Err(e) = backend.resize(fb_w, fb_h) {
                    eprintln!("Warning: failed to resize backend: {}", e);
                }
                // Note: offset_x/offset_y would be used for letterboxing if we implemented
                // windowed framebuffer drawing. For now we just clamp the framebuffer.
            }
        }

        // Fixed timestep: only tick when enough time has elapsed
        let elapsed = last_tick.elapsed();
        if elapsed >= tick_duration {
            // Advance simulation
            engine.tick();
            if let Some(notice) = engine.take_notice() {
                message = Some((notice.to_string(), Instant::now()));
            }

            // Camera follows the player automatically: center the camera on
            // the player's world position (tile center) after each tick.
            if let Some(sr) = graphics_renderer(&mut backend) {
                let cam = sr.camera_mut();
                if let Some(pos) = engine.player_position() {
                    // Player position is tile coordinate; add 0.5 to center on tile center
                    // matching TilemapRenderer and SpriteRenderer conventions.
                    cam.set_position(pos.x as f32 + 0.5, pos.y as f32 + 0.5);
                }
            }

            last_tick = Instant::now();
        }

        // Close the pick-up screen as soon as there are no ground items left
        // under the player, so the menu does not linger after the last stack
        // is taken. A failed pick-up (e.g. a full inventory) leaves the items
        // on the ground, so the screen stays open.
        if pickup.is_some() {
            let snapshot = build_snapshot(&mut engine);
            if !starstrata::render::ui::pick_up_screen_still_needed(&snapshot.ground_items) {
                handler.pressed_movement_keys.clear();
                handler.last_pressed_movement_key = None;
                pickup = None;
            }
        }

        // Draw one frame from the current engine state, with moving grids
        // posed part of the way through the tick in progress.
        let blend = starstrata::render::snapshot::tick_blend(
            last_tick.elapsed().as_nanos(),
            tick_duration.as_nanos(),
        );
        let mut snapshot = starstrata::render::build_snapshot_blended(&mut engine, blend);
        snapshot.atmos_overlay = atmos_overlay;
        snapshot.lighting_enabled = lighting_enabled;

        // Add the F5 atmosphere overlay legend while the overlay is on.
        if snapshot.atmos_overlay != AtmosOverlayMode::Off {
            let label = match snapshot.atmos_overlay {
                AtmosOverlayMode::Pressure => "Overlay: pressure (F5)",
                AtmosOverlayMode::Temperature => "Overlay: temperature (F5)",
                AtmosOverlayMode::Off => unreachable!(),
            };
            snapshot.ui.push(starstrata::render::ui::UiElement::Text {
                x: 10,
                y: 10,
                size: 1600,
                color: (255, 255, 255, 255),
                text: label.to_string(),
            });
        }

        // Add crew path debug dots (F4 path view) - pushed first so they draw
        // behind the F3 overlay and inventory menu.
        if path_debug_visible {
            for crew in &snapshot.crew {
                if crew.path.is_empty() {
                    continue;
                }
                let color = match crew.role {
                    "engineer" => (80, 200, 255, 160),
                    "quartermaster" => (255, 180, 60, 160),
                    _ => (200, 200, 200, 160),
                };
                snapshot
                    .ui
                    .push(starstrata::render::ui::UiElement::WorldDots {
                        tiles: crew.path.clone(),
                        color,
                    });
            }
        }

        if overlay_visible {
            if let Some(sr) = graphics_renderer(&mut backend) {
                let lines = debug_overlay_text(&snapshot, sr.camera_mut())
                    .lines()
                    .map(|s| s.to_string())
                    .collect();
                snapshot
                    .ui
                    .push(starstrata::render::ui::UiElement::TextBlock {
                        anchor: starstrata::render::ui::Anchor::TopLeft,
                        x: 10,
                        y: 10,
                        lines,
                        size: 1600, // 16.0 * 100
                    });
            }
        }
        // Add inventory screen to UI if open
        if let Some(screen) = &inventory {
            let win_w = backend.width();
            let win_h = backend.height();
            for element in screen.elements(&snapshot.inventory, win_w, win_h) {
                snapshot.ui.push(element);
            }
        }

        // Add pick-up screen to UI if open
        if let Some(screen) = &pickup {
            let win_w = backend.width();
            let win_h = backend.height();
            for element in screen.elements(&snapshot.ground_items, win_w, win_h) {
                snapshot.ui.push(element);
            }
        }

        // Add build screen to UI if open
        if let Some(screen) = &build {
            let win_w = backend.width();
            let win_h = backend.height();
            for element in screen.elements(win_w, win_h) {
                snapshot.ui.push(element);
            }
        }

        // Add the helm menu to UI if open
        if let Some(screen) = &helm {
            snapshot
                .ui
                .extend(screen.elements(backend.width(), backend.height()));
        }

        // The right-click menu and the look window.
        if let Some(menu) = &context {
            snapshot.ui.insert(
                0,
                starstrata::render::mouse::outline_element(menu.look.x, menu.look.y),
            );
            let element = fit_on_screen(&mut backend, menu.element());
            snapshot.ui.push(element);
        }
        if let Some(screen) = &look_screen {
            snapshot
                .ui
                .push(screen.element(backend.width(), backend.height()));
        }

        // Hover: outline the tile under the cursor and, with no screen open,
        // describe it in the bottom-right corner.
        let no_screen = inventory.is_none()
            && pickup.is_none()
            && build.is_none()
            && helm.is_none()
            && context.is_none()
            && look_screen.is_none();
        let hovered = handler.cursor.filter(|_| no_screen).and_then(|(x, y)| {
            let (fx, fy) = window_to_fb(handler, &backend, x as i32, y as i32);
            tile_under(&mut backend, fx, fy)
        });
        match hovered {
            Some(tile) => {
                let tick = engine.tick_count();
                let fresh = matches!(&hover, Some((t, k, _)) if *t == tile && *k == tick);
                if !fresh {
                    hover = engine
                        .look_at(tile.0, tile.1)
                        .map(|look| (tile, tick, look));
                }
            }
            None => hover = None,
        }
        if let Some((_, _, look)) = &hover {
            snapshot.ui.insert(
                0,
                starstrata::render::mouse::outline_element(look.x, look.y),
            );
            let lines = starstrata::render::mouse::tooltip_lines(
                look,
                overlay_visible,
                !snapshot.lighting_enabled,
            );
            snapshot.ui.push(starstrata::render::mouse::tooltip_element(
                lines,
                backend.width(),
                backend.height(),
            ));
        }

        // HUD progress bar for the player's timed action (e.g. building).
        if let Some(action) = &snapshot.player_action {
            let elements = starstrata::render::ui::action_bar_elements(
                action,
                backend.width(),
                backend.height(),
            );
            snapshot.ui.extend(elements);
        }

        // Show a transient message (e.g. "Inventory full") for 2 seconds.
        let message_expired = message
            .as_ref()
            .map(|(_, when)| when.elapsed() >= Duration::from_secs(2))
            .unwrap_or(false);
        if message_expired {
            message = None;
        }
        if let Some((text, _)) = &message {
            // Anchor::Center puts the block's middle at (x, y), so keep y well
            // above the bottom edge or half the text is drawn off-screen.
            // While the action bar shows, sit above its label instead.
            let message_y = if snapshot.player_action.is_some() {
                starstrata::render::ui::action_bar_top(backend.height()).saturating_sub(64)
            } else {
                backend.height().saturating_sub(48)
            };
            snapshot
                .ui
                .push(starstrata::render::ui::UiElement::TextBlock {
                    anchor: starstrata::render::ui::Anchor::Center,
                    x: (backend.width() / 2) as i32,
                    y: message_y,
                    lines: vec![text.clone()],
                    size: 1600,
                });
        }

        backend.draw(&snapshot)?;
    }

    Ok(())
}

#[cfg(all(feature = "graphics", test))]
mod tests {
    use super::*;
    use winit::keyboard::{KeyCode, ModifiersState};

    #[test]
    fn map_key_digit1_is_slotkey_0() {
        let input = map_key(
            winit::keyboard::PhysicalKey::Code(KeyCode::Digit1),
            ModifiersState::empty(),
        );
        assert_eq!(input, Some(StarstrataInput::SlotKey(0)));
    }

    #[test]
    fn map_key_digit0_is_slotkey_9() {
        let input = map_key(
            winit::keyboard::PhysicalKey::Code(KeyCode::Digit0),
            ModifiersState::empty(),
        );
        assert_eq!(input, Some(StarstrataInput::SlotKey(9)));
    }

    #[test]
    fn on_key_menu_open_arrow_down_pushes_down() {
        let mut handler = WinitInputHandler {
            menu_open: true,
            ..Default::default()
        };

        handler.on_key_inner(
            winit::keyboard::PhysicalKey::Code(KeyCode::ArrowDown),
            winit::event::ElementState::Pressed,
            false,
            ModifiersState::empty(),
        );

        assert_eq!(handler.inputs, vec![StarstrataInput::Down]);
        assert!(handler.pressed_movement_keys.is_empty());
    }

    #[test]
    fn on_key_menu_open_arrow_down_repeat_pushes_down() {
        let mut handler = WinitInputHandler {
            menu_open: true,
            ..Default::default()
        };

        // First press
        handler.on_key_inner(
            winit::keyboard::PhysicalKey::Code(KeyCode::ArrowDown),
            winit::event::ElementState::Pressed,
            false,
            ModifiersState::empty(),
        );

        // Repeat event
        handler.on_key_inner(
            winit::keyboard::PhysicalKey::Code(KeyCode::ArrowDown),
            winit::event::ElementState::Pressed,
            true,
            ModifiersState::empty(),
        );

        assert_eq!(
            handler.inputs,
            vec![StarstrataInput::Down, StarstrataInput::Down]
        );
        assert!(handler.pressed_movement_keys.is_empty());
    }

    #[test]
    fn on_key_menu_open_key_w_pushes_up() {
        let mut handler = WinitInputHandler {
            menu_open: true,
            ..Default::default()
        };

        handler.on_key_inner(
            winit::keyboard::PhysicalKey::Code(KeyCode::KeyW),
            winit::event::ElementState::Pressed,
            false,
            ModifiersState::empty(),
        );

        assert_eq!(handler.inputs, vec![StarstrataInput::Up]);
        assert!(handler.pressed_movement_keys.is_empty());
    }

    #[test]
    fn on_key_menu_open_arrow_left_pushes_left() {
        let mut handler = WinitInputHandler {
            menu_open: true,
            ..Default::default()
        };

        handler.on_key_inner(
            winit::keyboard::PhysicalKey::Code(KeyCode::ArrowLeft),
            winit::event::ElementState::Pressed,
            false,
            ModifiersState::empty(),
        );

        assert_eq!(handler.inputs, vec![StarstrataInput::Left]);
        assert!(handler.pressed_movement_keys.is_empty());
    }

    #[test]
    fn on_key_menu_open_arrow_right_pushes_right() {
        let mut handler = WinitInputHandler {
            menu_open: true,
            ..Default::default()
        };

        handler.on_key_inner(
            winit::keyboard::PhysicalKey::Code(KeyCode::ArrowRight),
            winit::event::ElementState::Pressed,
            false,
            ModifiersState::empty(),
        );

        assert_eq!(handler.inputs, vec![StarstrataInput::Right]);
        assert!(handler.pressed_movement_keys.is_empty());
    }

    #[test]
    fn on_key_menu_open_key_d_pushes_right() {
        let mut handler = WinitInputHandler {
            menu_open: true,
            ..Default::default()
        };

        handler.on_key_inner(
            winit::keyboard::PhysicalKey::Code(KeyCode::KeyD),
            winit::event::ElementState::Pressed,
            false,
            ModifiersState::empty(),
        );

        assert_eq!(handler.inputs, vec![StarstrataInput::Right]);
        assert!(handler.pressed_movement_keys.is_empty());
    }

    fn press(handler: &mut WinitInputHandler, code: KeyCode, repeat: bool, mods: ModifiersState) {
        handler.on_key_inner(
            winit::keyboard::PhysicalKey::Code(code),
            winit::event::ElementState::Pressed,
            repeat,
            mods,
        );
    }

    #[test]
    fn on_key_menu_closed_arrow_turns_once_per_press() {
        let mut handler = WinitInputHandler {
            menu_open: false,
            ..Default::default()
        };
        press(
            &mut handler,
            KeyCode::ArrowDown,
            false,
            ModifiersState::empty(),
        );
        press(
            &mut handler,
            KeyCode::ArrowDown,
            true,
            ModifiersState::empty(),
        );
        assert_eq!(
            handler.inputs,
            vec![StarstrataInput::FaceDown],
            "repeats ignored"
        );
        assert!(
            !handler.pressed_movement_keys.contains(&KeyCode::ArrowDown),
            "an arrow is not a held movement key"
        );
        assert!(
            handler.take_held_movement().is_empty(),
            "a turn never moves"
        );
    }

    #[test]
    fn on_key_menu_closed_wasd_tracks_as_held_movement() {
        let mut handler = WinitInputHandler {
            menu_open: false,
            ..Default::default()
        };
        press(&mut handler, KeyCode::KeyS, false, ModifiersState::empty());
        assert!(handler.inputs.is_empty());
        assert!(handler.pressed_movement_keys.contains(&KeyCode::KeyS));
        assert_eq!(handler.take_held_movement(), vec![StarstrataInput::Down]);
    }

    #[test]
    fn on_key_menu_closed_shift_arrow_pans() {
        let mut handler = WinitInputHandler {
            menu_open: false,
            ..Default::default()
        };
        handler.modifiers = ModifiersState::SHIFT;
        press(
            &mut handler,
            KeyCode::ArrowLeft,
            false,
            ModifiersState::SHIFT,
        );
        assert!(handler.inputs.is_empty());
        assert_eq!(handler.take_held_movement(), vec![StarstrataInput::PanLeft]);
        // Letting go of Shift while still holding the arrow doesn't move.
        handler.modifiers = ModifiersState::empty();
        assert!(handler.take_held_movement().is_empty());
    }

    #[test]
    fn map_key_arrows_face_and_wasd_move() {
        let none = ModifiersState::empty();
        let code = |c| winit::keyboard::PhysicalKey::Code(c);
        assert_eq!(
            map_key(code(KeyCode::ArrowUp), none),
            Some(StarstrataInput::FaceUp)
        );
        assert_eq!(
            map_key(code(KeyCode::ArrowRight), none),
            Some(StarstrataInput::FaceRight)
        );
        assert_eq!(
            map_key(code(KeyCode::KeyW), none),
            Some(StarstrataInput::Up)
        );
        assert_eq!(
            map_key(code(KeyCode::ArrowUp), ModifiersState::SHIFT),
            Some(StarstrataInput::PanUp)
        );
    }

    #[test]
    fn release_while_menu_open_unsticks_key() {
        // 1. With menu closed, press W
        let mut handler = WinitInputHandler {
            menu_open: false,
            ..Default::default()
        };
        handler.on_key_inner(
            winit::keyboard::PhysicalKey::Code(KeyCode::KeyW),
            winit::event::ElementState::Pressed,
            false,
            ModifiersState::empty(),
        );
        assert!(handler.pressed_movement_keys.contains(&KeyCode::KeyW));

        // 2. Open menu, then release W
        handler.menu_open = true;
        handler.on_key_inner(
            winit::keyboard::PhysicalKey::Code(KeyCode::KeyW),
            winit::event::ElementState::Released,
            false,
            ModifiersState::empty(),
        );

        // 3. pressed_movement_keys should be empty
        assert!(handler.pressed_movement_keys.is_empty());
    }

    #[test]
    fn shift_arrow_down_with_menu_open_pushes_down_not_pandown() {
        let mut handler = WinitInputHandler {
            menu_open: true,
            ..Default::default()
        };

        // Create ModifiersState with SHIFT set
        let mods = ModifiersState::SHIFT;

        handler.on_key_inner(
            winit::keyboard::PhysicalKey::Code(KeyCode::ArrowDown),
            winit::event::ElementState::Pressed,
            false,
            mods,
        );

        // Should push Down, not PanDown, while menu is open
        assert_eq!(handler.inputs, vec![StarstrataInput::Down]);
        assert!(handler.pressed_movement_keys.is_empty());
    }
}
