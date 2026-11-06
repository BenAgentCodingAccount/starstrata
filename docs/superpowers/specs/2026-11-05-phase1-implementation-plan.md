# Phase 1 Implementation Plan: Starstrata Launcher & Core Engine

**Date**: 2026-11-05
**Status**: Ready for Implementation
**Topic**: Modular launcher with save/load/options and minimal testable game engine

---

## 1. Overview

This plan outlines the implementation of Phase 1 of Starstrata, focusing on creating a modular launcher with save/load/options functionality and a minimal testable game engine with a custom terminal renderer.

### Key Decisions
- **Tick Rate**: 10-20 ticks/second (adjustable via options)
- **System Execution Order**: Fixed order (input -> movement -> physics -> entity -> world)
- **Options Persistence**: TOML file in game directory (`starstrata.toml`)
- **Terminal Renderer**: `crossterm` for cross-platform terminal rendering
- **ECS Crate**: `bevy_ecs` (full-featured, data-oriented ECS)
- **Save Format**: Compressed archive (best for large worlds)
- **Input**: WASD/arrow keys only for the test executable
- **World Representation**: simple 2D tile grid of characters rendered as ASCII
- **CLI Arguments**: `--new-game`, `--load <save_file>`, `--save <save_file>`, `--options`, `--debug` (verbose logging), `--benchmark` (performance-test mode)

---

## 2. Project Structure

```
starstrata/
|-- src/
|   |-- launcher/           # CLI launcher + options + save/load
|   |   |-- mod.rs
|   |   |-- cli.rs          # CLI argument parsing
|   |   |-- options.rs      # Settings (resolution, tick rate, etc.)
|   |   |-- save_system.rs  # Save/load serialization
|   |   `-- main.rs         # Entry point
|   |-- game/               # Main game loop + engine core
|   |   |-- mod.rs
|   |   |-- engine.rs       # Tick scheduler, system registry
|   |   |-- world.rs        # World state container
|   |   |-- input.rs        # Input handling
|   |   `-- loop.rs         # Main game loop (update + render)
|   `-- render/             # Custom renderer (no engine deps)
|       |-- mod.rs
|       |-- terminal.rs     # Terminal/TUI renderer
|       `-- viewport.rs     # Renderer interface
|-- Cargo.toml
`-- ...
```

---

## 3. Implementation Steps

### Step 1: Launcher Setup
1. **Create CLI argument parsing**
   - Implement `clap` for CLI argument handling
   - Support arguments: `--new-game`, `--load <save_file>`, `--save <save_file>`, `--options`, `--debug`, `--benchmark`
   - Display help message when no arguments provided

2. **Create options system**
   - Define `Options` struct with:
     - `tick_rate: u32` (default: 10)
     - `resolution: (usize, usize)` (default: (80, 24))
     - `debug: bool` (default: false)
   - Load options from `starstrata.toml` if it exists
   - Save options to `starstrata.toml` when modified

3. **Create save system stubs**
   - Implement basic save/load structure
   - Serialization: compressed archive for world state
   - Save files in `saves/` directory

4. **Create launcher main function**
   - Parse CLI arguments
   - Load options
   - Launch game loop with appropriate parameters

### Step 2: Engine Core
1. **Create world state container**
   - Define `World` struct built on `bevy_ecs`:
     - `ecs_world: bevy_ecs::world::World`
     - `spatial_map: SpatialMap`
   - Implement basic entity and component registration

2. **Create tick scheduler**
   - Define `TickScheduler` struct:
     - `tick_count: u64`
     - `tick_rate: u32`
     - Systems scheduled in fixed order
   - Implement system registration
   - Implement tick execution in fixed order

3. **System scheduling**
   - Systems implemented as `bevy_ecs` schedules/stages, ordered:
     input -> movement -> physics -> entity -> world

### Step 3: Minimal Renderer
1. **Create renderer interface**
   - Define `Renderer` trait:
     ```
     trait Renderer {
         fn render(&mut self, world: &World, viewport: &Viewport) -> Result<()>;
         fn resize(&mut self, width: usize, height: usize);
     }
     ```

2. **Implement terminal renderer**
   - Use `crossterm` for terminal control
   - Implement ASCII grid rendering:
     - `#` = wall
     - `.` = floor
     - `@` = player
   - Handle terminal resizing

3. **Create viewport struct**
   - Define `Viewport` struct with:
     - `width: usize`
     - `height: usize`
     - `camera_x: f32`
     - `camera_y: f32`

### Step 4: Main Game Loop
1. **Create input handling**
   - Implement keyboard input using `crossterm`
   - WASD/arrow keys only for the test executable
   - Queue inputs for processing during tick

2. **Create main loop**
   - Implement game loop with fixed timestep:
     ```
     fn run(engine: &mut Engine, renderer: &mut dyn Renderer) {
         let mut last_tick = Instant::now();
         let tick_duration = Duration::from_secs_f64(1.0 / engine.tick_rate() as f64);

         loop {
             // Process input
             // Update systems
             // Render

             let elapsed = last_tick.elapsed();
             if elapsed >= tick_duration {
                 engine.tick();
                 last_tick = Instant::now();
             }
         }
     }
     ```

### Step 5: Test Executable
1. **Create test scenario**
   - Initialize a small room (10x10 tiles)
   - Spawn player entity at center
   - Add basic movement system

2. **Create test executable**
   - Add `[[bin]]` to `Cargo.toml` for test executable
   - Implement `main` function for test scenario

---

## 4. Dependencies

### Required Dependencies
```toml
[dependencies]
bevy_ecs = "0.13"
clap = { version = "4.0", features = ["derive"] }
crossterm = "0.27"
serde = { version = "1.0", features = ["derive"] }
toml = "0.8"
tar = "0.4"
zstd = "0.13"
```

### Dev Dependencies
```toml
[dev-dependencies]
tempfile = "3.0"
```

---

## 5. Testing Strategy

1. **Unit Tests**
   - Test options loading/saving
   - Test system registration and execution
   - Test tick scheduler timing

2. **Integration Tests**
   - Test full game loop with minimal scenario
   - Test save/load functionality

3. **Manual Testing**
   - Test terminal rendering
   - Test WASD/arrow input
   - Test tick rate adjustment

---

## 6. Deliverables

1. **Working Launcher**
   - CLI argument parsing
   - Options loading/saving
   - Save/load with compressed archive format

2. **Working Game Engine**
   - `bevy_ecs`-based tick scheduler
   - System registry in fixed order
   - World state container

3. **Terminal Renderer**
   - ASCII grid rendering
   - Terminal resizing support

4. **Test Executable**
   - Basic room with player
   - WASD/arrow-key movement
   - 10-20 ticks/second execution

---

## 7. Resolved Questions

The questions from the earlier draft are now resolved:

1. **Options persistence**: TOML (`starstrata.toml`) selected for readability and Rust-native fit.
2. **CLI arguments**: include `--debug` and `--benchmark` in addition to `--new-game`, `--load`, `--save`, `--options`.
3. **World representation**: simple 2D tile grid of characters rendered as ASCII; abstract coordinate system can be layered later if needed.
4. **ECS architecture**: `bevy_ecs` crate selected.
5. **Input handling**: WASD/arrow keys only for the test executable.
6. **Save format**: compressed archive (best for large worlds). Feasibility research is tracked in GitHub issue #1.

---

## 8. Next Steps

1. Review and approve implementation plan
2. Begin implementation with launcher setup
3. Progress through each step systematically
4. Test and validate each component
5. Refactor and optimize as needed

---

## 9. Decision Log (2026-11-05, post-research)

Decisions after issue #1 save-format research and grilling session:

1. **Save/load moves out of Phase 1 into Phase 2.** Phase 1 scope shrinks to: launcher skeleton (CLI parse, immediately run new-game), bevy_ecs tick loop, WASD renderer, test room.
2. **Format**: RON + zstd for game state (single versioned `SaveData` envelope, codec swappable). TOML stays for options. postcard/borsh deferred until a migrations story exists.
3. **Identity duplication**: dedicated API only (e.g. `duplicate_si()`); no silent fresh-ID duplication path.
4. **Autosave defaults (tweakable)**: every 5 min gameplay, 3 rotating slots, 1 manual, 1 quicksave. No WAL in early phases.
5. **Multithreading**: enabled long-term; tick system batches stay ordered (input -> movement -> physics -> entity -> world); intra-batch parallelism only for commuting work. A determinism hash test (2x 1000-tick runs -> identical canonical-state hash) becomes a standing CI check once systems exist.
6. **Test executable**: disposable. Validation gets promoted to integration tests; the bin is deleted when Phase 2 starts.
