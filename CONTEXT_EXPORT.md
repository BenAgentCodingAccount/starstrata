# Starstrata — Context Export

## Project Goal
Space simulation RPG in Rust. Phase 1 complete: deterministic tick engine, ASCII terminal renderer, WASD/arrow movement. Phase 2 upcoming: save/load, atmosphere, power, AI, 2D/3D graphics.

## Current Changes in Progress
- **Issue #3 done**: SIGINT handler (`signal-hook`) restores terminal on Ctrl-C.
- **Issue #4 done**: `SystemSchedule` v2 with dynamic registration, per-system `RunCondition` (EveryTick/FixedInterval/EventDriven), parallel phase grouping reserved. `MovementSystem` extracted from `GameEngine::tick()`.
- **Issue #17 created**: Research ticket for custom 2D graphics engine (P1, does not block #5).
- **Next**: Issue #5 — save/load (RON + zstd, `PersistId`, autosave 5 min/3 slots).

All 47 tests pass, `cargo clippy -- -D warnings` clean, `cargo fmt` clean.

## Architecture (3 Rules from AGENTS.md)
1. **Pure Simulation Decoupling**: `game/` module has zero rendering deps. Renderers consume read-only snapshots (`player_position()`, `tile_map()`).
2. **Discrete Fixed-Interval Ticks**: No delta time. `GameEngine::tick()` advances `tick_count`, runs `SystemSchedule` in fixed order (Movement → Physics → Entity → World).
3. **ECS Design**: `bevy_ecs::World` + components (`Position`, `MoveIntent`, `Player`, `TileKind`). Each `TickSystem` does one transformation.

## Key Files
| File | Purpose |
|------|---------|
| `src/main.rs` | Entry point, signal handling, CLI dispatch |
| `src/app/` | Renderer choice, terminal and window game loops, window input |
| `src/game/engine.rs` | `GameEngine`, `SystemSchedule`, `TickSystem` trait, `MovementSystem` |
| `src/game/world.rs` | `TileMap`, `TileKind`, `Position`, `MoveIntent` |
| `src/game/test_room.rs` | `Player` component, test room setup |
| `src/render/terminal.rs` | `Renderer` trait, `TerminalRenderer`, grid drawing |
| `src/render/input.rs` | `StarstrataInput`, `poll_input()`, `RawGuard` (RAII terminal mode) |
| `src/launcher/cli.rs` | `--new-game`, `--debug`, `--benchmark` parsing |
| `src/launcher/options.rs` | `Options` (tick_rate, resolution, debug) + TOML persistence |

## Design Documents
- `docs/PHASE1_ASSESSMENT.md` — Architecture compliance, debt, Phase 2 plan with 11 tickets
- `docs/superpowers/specs/2026-11-05-phase1-implementation-plan.md` — Phase 1 spec, decision log (section 9)
- GitHub issues: #3, #4 done; #5 (save/load) next; #17 (2D graphics research) created

## Quirks & Common Problems
- **Ctrl-C leaves terminal broken** → Fixed by `signal-hook` handler setting `AtomicBool` checked each loop iteration.
- **Clippy `unused_must_use` in test code** → `TileMap::set_tile()` returns `Result`; suppress with `let _ = ...` in tests.
- **Windows line endings** → Git warns LF→CRLF on commit; harmless.
- **File lock contention** → `cargo` sometimes blocks on package cache; re-run.
- **PowerShell operators** → `&&`, `||`, `|` not supported; chain commands separately or use `python -c`.

## Analysis Guidance
Start with `docs/PHASE1_ASSESSMENT.md` and `src/game/engine.rs` to understand the tick architecture. The `game/` module is the simulation core — it has no `crossterm`, `bevy` UI, or rendering imports. Renderers live in `render/` and implement `Renderer` trait. New systems register via `GameEngine::register_system()`.

## Other Details
- **Dependencies**: `bevy_ecs 0.13`, `clap 4`, `crossterm 0.27`, `ron 0.8`, `serde`, `toml 0.8`, `signal-hook 0.3`
- **Target**: 10 Hz tick rate adjustable via `Options`
- **Save format decision**: RON + zstd single versioned envelope (decision log)
- **No full bevy dependency** — only `bevy_ecs` crate used