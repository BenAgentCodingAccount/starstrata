//! Full integration binary: CLI parsing, options, fixed-timestep game loop,
//! terminal rendering, and raw input handling.

use std::io;
use std::thread;
use std::time::{Duration, Instant};

use clap::Parser;
use starstrata::game::{GameEngine, MoveIntent};
use starstrata::launcher::{cli::Cli, options::Options};
use starstrata::render::{
    enable_raw, poll_input, RawGuard, Renderer, StarstrataInput, TerminalRenderer, Viewport,
};

fn main() -> io::Result<()> {
    // Parse CLI
    let cli =
        Cli::try_parse().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))?;

    // Load options
    let options =
        Options::load_default_file().map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    // Handle benchmark mode
    if cli.benchmark {
        println!("--benchmark is a placeholder; performance-test mode arrives in Phase 2.");
        println!(
            "Resolved options: tick_rate={} resolution={:?} debug={}",
            options.tick_rate, options.resolution, options.debug
        );
        return Ok(());
    }

    // Default action: new game
    run_game_loop(options, cli.debug)
}

fn run_game_loop(options: Options, debug: bool) -> io::Result<()> {
    // Enter raw terminal mode via RAII guard
    let _raw_guard: RawGuard = enable_raw()?;

    // Construct game engine with test room
    let mut engine = GameEngine::new_with_test_room();

    // Construct terminal renderer
    let mut renderer = TerminalRenderer::new();

    // Create viewport from options.resolution
    let mut viewport = Viewport::new(options.resolution.0, options.resolution.1);

    // Fixed timestep parameters
    let tick_rate = options.tick_rate.max(1); // Prevent division by zero
    let tick_duration = Duration::from_secs_f64(1.0 / tick_rate as f64);
    let mut last_tick = Instant::now();

    // Main loop
    loop {
        // Poll input (non-blocking, 0 timeout)
        if let Some(input) = poll_input(0)? {
            match input {
                StarstrataInput::Up => engine.enqueue_move(MoveIntent::up()),
                StarstrataInput::Down => engine.enqueue_move(MoveIntent::down()),
                StarstrataInput::Left => engine.enqueue_move(MoveIntent::left()),
                StarstrataInput::Right => engine.enqueue_move(MoveIntent::right()),
                StarstrataInput::Quit => break,
                StarstrataInput::Skip => {} // No-op, just consume a tick
            }
        }

        // Fixed timestep: only tick when enough time has elapsed
        let elapsed = last_tick.elapsed();
        if elapsed >= tick_duration {
            // Optional debug logging
            if debug {
                if let Some(pos) = engine.player_position() {
                    println!(
                        "[debug] tick={} player=({}, {})",
                        engine.tick_count(),
                        pos.0,
                        pos.1
                    );
                }
            }

            // Advance simulation
            engine.tick(|tick| {
                if debug {
                    println!("[debug] tick callback: {}", tick);
                }
            });

            last_tick = Instant::now();
        } else {
            // Sleep for the remainder of the tick duration to avoid busy-wait
            let sleep_duration = tick_duration - elapsed;
            thread::sleep(sleep_duration);
        }

        // Check for terminal resize
        if let Ok((w, h)) = crossterm::terminal::size() {
            if w != viewport.width() || h != viewport.height() {
                viewport.set_size(w, h);
                renderer.resize(w, h);
            }
        }

        // Build render grid: 10x10 char grid from engine.tile_map()
        let tile_map = engine.tile_map();
        let grid_width = tile_map.width() as usize;
        let grid_height = tile_map.height() as usize;

        let mut grid = vec![vec![' '; grid_width]; grid_height];

        // Fill grid from tile map: Wall='#', Floor='.'
        for (y, row) in grid.iter_mut().enumerate().take(grid_height) {
            for (x, cell) in row.iter_mut().enumerate().take(grid_width) {
                if let Some(tile) = tile_map.tile(x as u16, y as u16) {
                    *cell = match tile {
                        starstrata::game::world::TileKind::Wall => '#',
                        starstrata::game::world::TileKind::Floor => '.',
                    };
                }
            }
        }

        // Place '@' at player Position
        if let Some(pos) = engine.player_position() {
            let px = pos.0 as usize;
            let py = pos.1 as usize;
            if px < grid_width && py < grid_height {
                grid[py][px] = '@';
            }
        }

        // Render
        renderer.draw(&grid, &viewport)?;
    }

    // RAII guard (_raw_guard) will disable raw mode on drop
    Ok(())
}
