//! The terminal game loop: raw-mode input, fixed-rate ticks, text drawing.

use std::io;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use starstrata::game::world::PlayerCommand;
use starstrata::game::{GameEngine, MoveIntent};
use starstrata::launcher::options::Options;
use starstrata::render::{
    build_snapshot, poll_input, GraphicsContext, RenderBackend, StarstrataInput, Viewport,
};

use super::terminal_inventory::TerminalInventory;
use super::SHUTDOWN;

/// Terminal-mode game loop. Enters raw terminal mode via GraphicsContext RAII
/// guard (owned for the lifetime of the loop).
pub(crate) fn run_terminal_loop(
    options: Options,
    mut backend: RenderBackend,
    mut engine: GameEngine,
) -> io::Result<()> {
    // Enter raw terminal mode via GraphicsContext RAII guard.
    // Renderer is constructed above (before raw mode) and owned by this loop.
    let _graphics = GraphicsContext::new(Arc::clone(&SHUTDOWN))?;

    engine.set_debug(options.debug);
    // The terminal has no free camera: someone is always possessed (a game
    // saved in the window may have nobody).
    if engine.player().is_none() {
        if let Some(who) = engine.first_person() {
            engine.set_player(who);
        }
    }

    // Create viewport from options.resolution (u16→u32 is lossless; viewport
    // then clamps to 1..=u16::MAX).
    let mut viewport = Viewport::new(options.resolution.0 as u32, options.resolution.1 as u32);

    // Fixed timestep parameters
    let tick_rate = options.tick_rate.max(1); // Prevent division by zero
    let tick_duration = Duration::from_secs_f64(1.0 / tick_rate as f64);
    let mut last_tick = Instant::now();
    let mut inventory = TerminalInventory::default();

    // Main loop
    loop {
        // Check for shutdown signal
        if SHUTDOWN.load(Ordering::SeqCst) {
            break;
        }

        // Poll input (non-blocking, 0 timeout)
        let input = poll_input(0)?;
        if let Some(input) = input.filter(|_| inventory.is_open()) {
            inventory.handle(input, &mut engine);
        } else if let Some(input) = input {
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
                StarstrataInput::Back => break,
                StarstrataInput::Skip => {} // No-op, just consume a tick
                // The window game's; no key gives them here
                StarstrataInput::TogglePause | StarstrataInput::TogglePossession => {}
                StarstrataInput::ToggleFullScreen => {} // No window
                StarstrataInput::ZoomIn | StarstrataInput::ZoomOut => {} // No camera in terminal mode
                StarstrataInput::PanUp
                | StarstrataInput::PanDown
                | StarstrataInput::PanLeft
                | StarstrataInput::PanRight => {} // No camera pan in terminal mode
                StarstrataInput::ToggleActivityLog
                | StarstrataInput::ToggleDebugMenu
                | StarstrataInput::ToggleDebugOverlay => {} // No debug overlay in terminal mode
                // Dead: Enter starts a new game (the death screen's line).
                StarstrataInput::Confirm if player_dead(&engine) => match super::new_game() {
                    Ok(next) => {
                        let debug = engine.debug();
                        engine = next;
                        engine.set_debug(debug);
                    }
                    Err(e) => eprintln!("Could not start a new game: {e}"),
                },
                StarstrataInput::Confirm => {} // No menu in terminal mode yet
                StarstrataInput::TextChar(_) | StarstrataInput::TextBackspace => {} // No text fields
                StarstrataInput::Build => {} // No build menu in terminal mode
                StarstrataInput::ToggleInventory => inventory.open(),
                StarstrataInput::Free(_) => {} // No free camera's tools
                StarstrataInput::ToggleSkills => {} // The window's panel only
                StarstrataInput::ToggleProduction => {} // The window's too
                StarstrataInput::SwapHands => engine.enqueue(PlayerCommand::SwapHands),
                StarstrataInput::Wield => engine.enqueue(PlayerCommand::Wield),
                StarstrataInput::Reload => engine.enqueue(PlayerCommand::Reload),
                StarstrataInput::ItemMenu => {} // Only in the inventory
                StarstrataInput::TogglePathDebug => {} // No path debug in terminal mode
                StarstrataInput::CycleAtmosOverlay => {} // No atmosphere overlay in terminal mode
                StarstrataInput::ToggleLighting => {} // No lighting toggle in terminal mode
                StarstrataInput::ToggleSubfloorView => {} // Graphics mode only
                StarstrataInput::DebugBoardNextGrid => {} // Graphics mode only
                StarstrataInput::DebugSpawnRaiders => {
                    engine.debug_spawn_raiders();
                }
                StarstrataInput::DebugRaidShip => {
                    engine.debug_raid_ship();
                }
                StarstrataInput::DebugStartFire => {
                    engine.debug_start_fire();
                }
                StarstrataInput::LookAtGrid { forward } => {
                    engine.look_at_next_grid(forward);
                }
                StarstrataInput::ToggleVisor => engine.enqueue(engine.visor_toggle()),
                StarstrataInput::ToggleSuitRcs => engine.enqueue(engine.suit_rcs_toggle()),
                StarstrataInput::ToggleInternals
                | StarstrataInput::DebugHurt
                | StarstrataInput::DebugHeal => {
                    if let Some(command) = starstrata::render::input::medical_command(input) {
                        engine.enqueue(command);
                    }
                }
                StarstrataInput::ClimbUp => engine.enqueue(PlayerCommand::Climb { up: true }),
                StarstrataInput::ClimbDown => engine.enqueue(PlayerCommand::Climb { up: false }),
                StarstrataInput::Rest => {
                    let command = engine.rest_toggle();
                    engine.enqueue(command);
                }
                StarstrataInput::MouseLeft { .. } | StarstrataInput::MouseRight { .. } => {} // No mouse in terminal mode
                StarstrataInput::Interact => {
                    engine.enqueue(starstrata::game::world::PlayerCommand::Interact)
                }
                StarstrataInput::PickUp => {
                    // Terminal mode: pick up the whole stack of the highest-id
                    // item on the player's tile (keeps today's behavior).
                    let item = engine
                        .ground_items()
                        .iter()
                        .map(|row| row.id)
                        .max()
                        .unwrap_or(0);
                    engine.enqueue(starstrata::game::world::PlayerCommand::PickUp {
                        item,
                        count: u16::MAX,
                    })
                }
                StarstrataInput::Drop(row) | StarstrataInput::SlotKey(row) => {
                    // Terminal mode: instant whole-stack drop of that row.
                    if let Some(command) = starstrata::render::snapshot::drop_row(&engine, row) {
                        engine.enqueue(command);
                    }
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
        let mut snapshot = build_snapshot(&engine);
        if let Some(view) = engine.player().and_then(|p| engine.health_of(p)) {
            let mut text = starstrata::render::health_hud::health_line(&view);
            if player_dead(&engine) {
                text.push_str(" | You died. Enter: new game, Esc: quit");
            }
            snapshot.ui.push(starstrata::render::ui::UiElement::Text {
                x: 0,
                y: 0,
                size: 1600,
                color: (255, 255, 255, 255),
                text,
            });
        }
        inventory.draw_into(&engine, &mut snapshot);
        backend.draw(&snapshot)?;
    }

    // `GraphicsContext` restores raw mode / alternate screen on drop.
    Ok(())
}

/// Whether the player is dead (the game is over: only a new game or
/// quitting is left).
fn player_dead(engine: &GameEngine) -> bool {
    engine
        .player()
        .and_then(|p| engine.health_of(p))
        .is_some_and(|h| h.stage == starstrata::game::medical::Stage::Dead)
}
