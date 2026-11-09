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
#[cfg(feature = "graphics")]
use starstrata::game::{CREW_SPRITE, FLOOR_SPRITE, ITEM_SPRITE, PLAYER_SPRITE, WALL_SPRITE};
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
use starstrata::render::graphics::asset_loader::load_font;
#[cfg(feature = "graphics")]
use starstrata::render::graphics::debug_overlay_text;
#[cfg(feature = "graphics")]
use starstrata::render::graphics::softbuffer_renderer::SoftbufferRenderer;
#[cfg(feature = "graphics")]
use starstrata::render::graphics::sprite_loader::SpriteLoader;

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
fn resolve_graphics_choice(_options: &Options) -> io::Result<ResolvedRenderer> {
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

    let mut renderer = starstrata::render::graphics::softbuffer_renderer::SoftbufferRenderer::new(
        window, width, height,
    )
    .map_err(|e| io::Error::other(format!("failed to create softbuffer renderer: {e}")))?;

    // Start zoomed in so the demo station fills the window.
    // Station bounds: x 64..=116 (53 tiles), y 72..=108 (37 tiles).
    // Use fit_zoom to fill 90% of the viewport on the tighter axis.
    let fit_zoom =
        starstrata::render::graphics::camera::Camera::fit_zoom(width, height, 53, 37, 0.9);
    renderer.camera_mut().set_zoom(fit_zoom);

    Ok(ResolvedRenderer::Graphics {
        backend: RenderBackend::new(Box::new(renderer)),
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
}

#[cfg(feature = "graphics")]
impl winit::application::ApplicationHandler<()> for WinitInputHandler {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.window.is_none() {
            let attributes = winit::window::Window::default_attributes()
                .with_title("Starstrata")
                .with_inner_size(winit::dpi::LogicalSize::new(800.0, 600.0));
            self.window = Some(
                event_loop
                    .create_window(attributes)
                    .expect("failed to create winit window"),
            );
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
            }
            winit::event::WindowEvent::CloseRequested => {
                self.close = true;
            }
            winit::event::WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
            }
            winit::event::WindowEvent::KeyboardInput { event, .. } => {
                use winit::keyboard::KeyCode;
                let is_movement_key = matches!(
                    event.physical_key,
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
                    event.physical_key,
                    winit::keyboard::PhysicalKey::Code(KeyCode::Equal)
                        | winit::keyboard::PhysicalKey::Code(KeyCode::Minus)
                );
                if !is_movement_key && !is_zoom_key {
                    // Non-movement, non-zoom keys: only process press (not repeat)
                    if event.state == winit::event::ElementState::Pressed && !event.repeat {
                        if let Some(input) = map_winit_key(&event, self.modifiers) {
                            self.inputs.push(input);
                        }
                    }
                } else if is_movement_key {
                    // Movement keys: track in pressed set and update last pressed
                    if let winit::keyboard::PhysicalKey::Code(code) = event.physical_key {
                        match event.state {
                            winit::event::ElementState::Pressed => {
                                self.pressed_movement_keys.insert(code);
                                self.last_pressed_movement_key = Some(code);
                            }
                            winit::event::ElementState::Released => {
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
                    if let winit::keyboard::PhysicalKey::Code(code) = event.physical_key {
                        match event.state {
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
            winit::event::WindowEvent::Focused(false) => {
                // Window lost focus - clear all pressed keys to prevent stuck movement
                self.pressed_movement_keys.clear();
            }
            _ => {}
        }
    }
}

#[cfg(feature = "graphics")]
fn map_winit_key(
    event: &winit::event::KeyEvent,
    modifiers: winit::keyboard::ModifiersState,
) -> Option<StarstrataInput> {
    use winit::keyboard::KeyCode;
    let shift = modifiers.shift_key();
    // Only process key press, not release or repeat
    if event.state != winit::event::ElementState::Pressed {
        return None;
    }
    if event.repeat {
        return None;
    }
    match event.physical_key {
        winit::keyboard::PhysicalKey::Code(code) => match code {
            KeyCode::KeyW | KeyCode::ArrowUp => {
                if shift {
                    Some(StarstrataInput::PanUp)
                } else {
                    Some(StarstrataInput::Up)
                }
            }
            KeyCode::KeyS | KeyCode::ArrowDown => {
                if shift {
                    Some(StarstrataInput::PanDown)
                } else {
                    Some(StarstrataInput::Down)
                }
            }
            KeyCode::KeyA | KeyCode::ArrowLeft => {
                if shift {
                    Some(StarstrataInput::PanLeft)
                } else {
                    Some(StarstrataInput::Left)
                }
            }
            KeyCode::KeyD | KeyCode::ArrowRight => {
                if shift {
                    Some(StarstrataInput::PanRight)
                } else {
                    Some(StarstrataInput::Right)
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
            KeyCode::KeyI => Some(StarstrataInput::ToggleInventory),
            KeyCode::Digit1 => Some(StarstrataInput::Drop(0)),
            KeyCode::Digit2 => Some(StarstrataInput::Drop(1)),
            KeyCode::Digit3 => Some(StarstrataInput::Drop(2)),
            KeyCode::Digit4 => Some(StarstrataInput::Drop(3)),
            KeyCode::Digit5 => Some(StarstrataInput::Drop(4)),
            KeyCode::Digit6 => Some(StarstrataInput::Drop(5)),
            KeyCode::Digit7 => Some(StarstrataInput::Drop(6)),
            KeyCode::Digit8 => Some(StarstrataInput::Drop(7)),
            KeyCode::Digit9 => Some(StarstrataInput::Drop(8)),
            KeyCode::Digit0 => Some(StarstrataInput::Drop(9)),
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
                inputs.push(if shift { pan } else { movement });
            }
        }
        inputs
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
            (GameEngine::new_demo_scene(), options, renderer)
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
                StarstrataInput::Quit => break,
                StarstrataInput::Skip => {} // No-op, just consume a tick
                StarstrataInput::ZoomIn | StarstrataInput::ZoomOut => {} // No camera in terminal mode
                StarstrataInput::PanUp
                | StarstrataInput::PanDown
                | StarstrataInput::PanLeft
                | StarstrataInput::PanRight => {} // No camera pan in terminal mode
                StarstrataInput::ToggleDebugOverlay => {} // No debug overlay in terminal mode
                StarstrataInput::Confirm => {}            // No menu in terminal mode yet
                StarstrataInput::ToggleInventory => {} // Not mapped in terminal mode (keeps text list)
                StarstrataInput::Interact => {
                    engine.enqueue(starstrata::game::world::PlayerCommand::Interact)
                }
                StarstrataInput::PickUp => {
                    engine.enqueue(starstrata::game::world::PlayerCommand::PickUp)
                }
                StarstrataInput::Drop(slot) => {
                    engine.enqueue(starstrata::game::world::PlayerCommand::Drop(slot))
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
                backend.resize(w, h);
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
/// Attempts to load a font and placeholder sprites from the assets directory.
/// All failures are non-fatal: a warning is printed and rendering continues
/// without the missing asset.
#[cfg(feature = "graphics")]
fn load_graphics_assets(renderer: &mut SoftbufferRenderer) -> io::Result<()> {
    use std::path::Path;

    // --- Load font ---
    let assets_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let font_candidates = [assets_root.join("fonts/default.ttf")];
    let mut font_loaded = false;
    for font_path in font_candidates {
        match load_font(Path::new(&font_path)) {
            Ok(bytes) => {
                let bytes: Vec<u8> = bytes;
                match renderer.load_font(&bytes) {
                    Ok(()) => {
                        font_loaded = true;
                        break;
                    }
                    Err(e) => {
                        eprintln!(
                            "Warning: failed to load font {}: {}",
                            font_path.display(),
                            e
                        );
                    }
                }
            }
            Err(e) => {
                eprintln!(
                    "Warning: failed to read font {}: {}",
                    font_path.display(),
                    e
                );
            }
        }
    }
    if !font_loaded {
        eprintln!("Warning: no font loaded; text rendering will be unavailable. Provide a valid .ttf font at assets/fonts/default.ttf to enable text rendering.");
    }

    // --- Load sprites ---
    let sprite_defs = [
        (WALL_SPRITE, assets_root.join("sprites/tiles/wall.png")),
        (FLOOR_SPRITE, assets_root.join("sprites/tiles/floor.png")),
        (
            PLAYER_SPRITE,
            assets_root.join("sprites/entities/player.png"),
        ),
        (CREW_SPRITE, assets_root.join("sprites/entities/crew.png")),
        (ITEM_SPRITE, assets_root.join("sprites/entities/item.png")),
    ];
    for (id, path) in sprite_defs.iter() {
        match SpriteLoader::load_sprite(Path::new(path)) {
            Ok(sprite) => {
                renderer.sprite_renderer_mut().register_sprite(*id, sprite);
            }
            Err(e) => {
                eprintln!("Warning: failed to load sprite {}: {}", path.display(), e);
            }
        }
    }

    Ok(())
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

    // Load graphics assets (font + sprites) into the renderer.
    if let Some(sr) = backend.as_any_mut().downcast_mut::<SoftbufferRenderer>() {
        if let Err(e) = load_graphics_assets(sr) {
            eprintln!("Warning: failed to load graphics assets: {}", e);
        }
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

    // Menu state (presentation only, not part of simulation).
    #[cfg(feature = "graphics")]
    let mut menu_state: Option<starstrata::render::ui::MenuState> = None;

    // Main loop
    loop {
        // Check for shutdown signal
        if SHUTDOWN.load(Ordering::SeqCst) {
            break;
        }

        // Calculate time until next tick and pump winit events with that
        // timeout. This blocks until either an event arrives or the tick
        // is due, avoiding a busy spin.
        let elapsed = last_tick.elapsed();
        let remaining = tick_duration.saturating_sub(elapsed);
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
            let route = starstrata::render::ui::route_input(menu_state.is_some(), input);
            match route {
                starstrata::render::ui::Route::Menu => {
                    if let Some(menu) = &mut menu_state {
                        match menu.handle(input) {
                            starstrata::render::ui::MenuAction::None => {}
                            starstrata::render::ui::MenuAction::Activate(_) => {
                                // Placeholder: #74 will handle actual menu actions
                            }
                            starstrata::render::ui::MenuAction::Close => {
                                menu_state = None;
                            }
                        }
                    }
                }
                starstrata::render::ui::Route::Game => {
                    match input {
                        StarstrataInput::Quit => {
                            quit = true;
                        }
                        StarstrataInput::Interact => {
                            engine.enqueue(starstrata::game::world::PlayerCommand::Interact);
                        }
                        StarstrataInput::ZoomIn => {
                            if let Some(sr) =
                                backend.as_any_mut().downcast_mut::<SoftbufferRenderer>()
                            {
                                let cam = sr.camera_mut();
                                cam.set_zoom(cam.zoom() * ZOOM_FACTOR);
                            }
                        }
                        StarstrataInput::ZoomOut => {
                            if let Some(sr) =
                                backend.as_any_mut().downcast_mut::<SoftbufferRenderer>()
                            {
                                let cam = sr.camera_mut();
                                cam.set_zoom(cam.zoom() / ZOOM_FACTOR);
                            }
                        }
                        StarstrataInput::Skip => {} // No-op, just consume a tick
                        StarstrataInput::PickUp => {
                            engine.enqueue(starstrata::game::world::PlayerCommand::PickUp);
                        }
                        StarstrataInput::Drop(slot) => {
                            engine.enqueue(starstrata::game::world::PlayerCommand::Drop(slot));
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
                            if let Some(sr) =
                                backend.as_any_mut().downcast_mut::<SoftbufferRenderer>()
                            {
                                let cam = sr.camera_mut();
                                let (x, y) = cam.position();
                                cam.set_position(x, y - PAN_STEP);
                            }
                        }
                        StarstrataInput::PanDown => {
                            if let Some(sr) =
                                backend.as_any_mut().downcast_mut::<SoftbufferRenderer>()
                            {
                                let cam = sr.camera_mut();
                                let (x, y) = cam.position();
                                cam.set_position(x, y + PAN_STEP);
                            }
                        }
                        StarstrataInput::PanLeft => {
                            if let Some(sr) =
                                backend.as_any_mut().downcast_mut::<SoftbufferRenderer>()
                            {
                                let cam = sr.camera_mut();
                                let (x, y) = cam.position();
                                cam.set_position(x - PAN_STEP, y);
                            }
                        }
                        StarstrataInput::PanRight => {
                            if let Some(sr) =
                                backend.as_any_mut().downcast_mut::<SoftbufferRenderer>()
                            {
                                let cam = sr.camera_mut();
                                let (x, y) = cam.position();
                                cam.set_position(x + PAN_STEP, y);
                            }
                        }
                        StarstrataInput::ToggleDebugOverlay => {
                            overlay_visible = !overlay_visible;
                        }
                        StarstrataInput::ToggleInventory => {
                            // Toggle inventory menu
                            if let Some(_menu) = &mut menu_state {
                                // Close if already open
                                menu_state = None;
                            } else {
                                // Open with inventory rows from snapshot
                                let snapshot = build_snapshot(&mut engine);
                                let rows = starstrata::render::ui::inventory_menu_rows(
                                    &snapshot.inventory,
                                );
                                menu_state =
                                    Some(starstrata::render::ui::MenuState::new(rows.len()));
                            }
                        }
                        StarstrataInput::Confirm => {
                            // Handle menu activation (drop selected item)
                            if let Some(menu) = &mut menu_state {
                                let action = menu.handle(StarstrataInput::Confirm);
                                if let starstrata::render::ui::MenuAction::Activate(idx) = action {
                                    // Build current inventory rows to get the slot
                                    let snapshot = build_snapshot(&mut engine);
                                    if let Some(cmd) = starstrata::render::ui::inventory_activate(
                                        &snapshot.inventory,
                                        idx,
                                    ) {
                                        engine.enqueue(cmd);
                                    }
                                    // Refresh menu with updated inventory
                                    let new_snapshot = build_snapshot(&mut engine);
                                    let new_rows = starstrata::render::ui::inventory_menu_rows(
                                        &new_snapshot.inventory,
                                    );
                                    menu.len = new_rows.len();
                                    if menu.selected >= menu.len && menu.len > 0 {
                                        menu.selected = menu.len - 1;
                                    }
                                } else if matches!(
                                    action,
                                    starstrata::render::ui::MenuAction::Close
                                ) {
                                    menu_state = None;
                                }
                            }
                        }
                    }
                }
            }
        }

        // Process held movement keys for continuous movement.
        // Use the helper to only enqueue when queue is empty (prevents backlog).
        let held_inputs = handler.take_held_movement();
        for input in held_inputs {
            // Route held input: if menu is open, send to menu (which consumes it);
            // otherwise to game.
            let route = starstrata::render::ui::route_input(menu_state.is_some(), input);
            match route {
                starstrata::render::ui::Route::Menu => {
                    // Menu consumes all held inputs, but doesn't act on movement
                    if let Some(menu) = &mut menu_state {
                        let _ = menu.handle(input);
                    }
                }
                starstrata::render::ui::Route::Game => {
                    match input {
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
                            if let Some(sr) =
                                backend.as_any_mut().downcast_mut::<SoftbufferRenderer>()
                            {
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
        }

        // Process held zoom keys for continuous zoom.
        // Use multiplicative steps scaled by dt so zoom speed is frame-rate independent.
        let held_zoom_inputs = handler.take_held_zoom();
        for input in held_zoom_inputs {
            // Route held input: if menu is open, send to menu (which consumes it);
            // otherwise to game.
            let route = starstrata::render::ui::route_input(menu_state.is_some(), input);
            match route {
                starstrata::render::ui::Route::Menu => {
                    // Menu consumes all held inputs, but doesn't act on zoom
                    if let Some(menu) = &mut menu_state {
                        let _ = menu.handle(input);
                    }
                }
                starstrata::render::ui::Route::Game => {
                    match input {
                        StarstrataInput::ZoomIn => {
                            if let Some(sr) =
                                backend.as_any_mut().downcast_mut::<SoftbufferRenderer>()
                            {
                                let cam = sr.camera_mut();
                                // Apply zoom step scaled by dt (about 10 steps per second)
                                let dt = tick_duration.as_secs_f32();
                                let zoom_factor = ZOOM_FACTOR.powf(dt * 10.0);
                                cam.set_zoom(cam.zoom() * zoom_factor);
                            }
                        }
                        StarstrataInput::ZoomOut => {
                            if let Some(sr) =
                                backend.as_any_mut().downcast_mut::<SoftbufferRenderer>()
                            {
                                let cam = sr.camera_mut();
                                let dt = tick_duration.as_secs_f32();
                                let zoom_factor = ZOOM_FACTOR.powf(dt * 10.0);
                                cam.set_zoom(cam.zoom() / zoom_factor);
                            }
                        }
                        _ => {}
                    }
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
                backend.resize(w, h);
            }
        }

        // Fixed timestep: only tick when enough time has elapsed
        let elapsed = last_tick.elapsed();
        if elapsed >= tick_duration {
            // Advance simulation
            engine.tick();

            // Camera follows the player automatically: center the camera on
            // the player's world position (tile center) after each tick.
            if let Some(sr) = backend.as_any_mut().downcast_mut::<SoftbufferRenderer>() {
                let cam = sr.camera_mut();
                if let Some(pos) = engine.player_position() {
                    // Player position is tile coordinate; add 0.5 to center on tile center
                    // matching TilemapRenderer and SpriteRenderer conventions.
                    cam.set_position(pos.0 as f32 + 0.5, pos.1 as f32 + 0.5);
                }
            }

            last_tick = Instant::now();
        }

        // Draw one frame from the current engine state.
        let mut snapshot = build_snapshot(&mut engine);
        if overlay_visible {
            if let Some(sr) = backend.as_any_mut().downcast_mut::<SoftbufferRenderer>() {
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
        // Add inventory menu to UI if open
        if let Some(menu) = &menu_state {
            let rows = starstrata::render::ui::inventory_menu_rows(&snapshot.inventory);
            snapshot.ui.push(starstrata::render::ui::UiElement::Menu {
                anchor: starstrata::render::ui::Anchor::Center,
                x: 0,
                y: 0,
                title: "Inventory (Enter: drop, I/Esc: close)".to_string(),
                rows,
                selected: if snapshot.inventory.is_empty() {
                    None
                } else {
                    Some(menu.selected)
                },
                size: 1800, // 18.0 * 100
            });
        }
        backend.draw(&snapshot)?;
    }

    Ok(())
}
