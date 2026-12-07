# AI Agent Guidelines & Coding Instructions

This file defines the core rules, architectural principles, and workflow standards for any AI agent or developer working on the **Starstrata** codebase.

---

## 1. Core Architectural Rules

### Rule #1: Pure Simulation Decoupling (`src/game/`)
- **Zero Graphics / Viewport Leakage**: the simulation in `src/game/` must never import rendering, windowing, UI, or TUI dependencies. Renderers live in `src/render/`, and graphics code stays behind the `graphics` feature.
- **Pure Data & Functions**: Simulation logic operates exclusively on state data and produces deterministic outputs.
- **Render Interfacing**: Viewports (terminal, 2D tilemap, 3D engines) consume read-only snapshots of the world state during or between tick updates.

### Rule #2: Discrete Fixed-Interval Ticks
- **No Frame Delta-Time in Core**: Do not pass rendering `dt` (delta-time) into simulation systems.
- **Tick Determinism**: All environmental, physical, and entity state updates occur on discrete `Tick` steps (`tick_count`).
- **Tick Buffering**: Player inputs are queued as `PlayerCommand`s (`Move`, `Interact`, `PlaceSite`, ...) and resolved during tick updates, at most one per tick.
- **Fixed System Order**: `default_schedule()` in `src/game/schedule.rs` registers every system in a fixed order. The order is part of determinism; never reorder it.

### Rule #3: Entity Component System (ECS) Design
- **Data-Driven**: Entities are pure IDs with attached data components (`Position`, `Facing`, `Path`, `Item`), defined in `src/game/world.rs`.
- **System Isolation**: Systems implement `TickSystem` and perform single, well-defined state transformations during ticks (`MovementSystem`, `AtmosphereSystem`). Each lives in its own file under `src/game/systems/`, with its unit tests.

---

## 2. Development & Implementation Principles

1. **Incremental Expansion**: Implement feature-by-feature and system-by-system at explicit direction. Never generate monolithic multi-system rewrites without prior design approval.
2. **Test-Driven Verification**: Every core simulation system must include unit tests verifying tick determinism and edge cases (e.g., movement into blocking tiles, out-of-bounds queries).
3. **No Hidden Assumptions**: Explicitly document assumptions regarding grid dimensions, component dependencies, and tick order execution.

---

## 3. Command Reference

```bash
# Build core simulation library and binaries
cargo build

# Run unit tests and simulation integration tests
cargo test

# Format code
cargo fmt

# The full gate (the pre-push hook and CI run exactly this)
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --features graphics -- -D warnings
cargo test
cargo test --features graphics
```

See `CLAUDE.md` for the source layout and the branch and pull request rules.
