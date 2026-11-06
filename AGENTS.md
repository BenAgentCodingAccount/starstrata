# AI Agent Guidelines & Coding Instructions

This file defines the core rules, architectural principles, and workflow standards for any AI agent or developer working on the **Starstrata** codebase.

---

## 1. Core Architectural Rules

### Rule #1: Pure Simulation Decoupling (`starstrata_core`)
- **Zero Graphics / Viewport Leakage**: `starstrata_core` must never import rendering, windowing, UI, or TUI dependencies.
- **Pure Data & Functions**: Simulation logic operates exclusively on state data and produces deterministic outputs.
- **Render Interfacing**: Viewports (terminal, 2D tilemap, 3D engines) consume read-only snapshots of the world state during or between tick updates.

### Rule #2: Discrete Fixed-Interval Ticks
- **No Frame Delta-Time in Core**: Do not pass rendering `dt` (delta-time) into simulation systems.
- **Tick Determinism**: All environmental, physical, and entity state updates occur on discrete `Tick` steps (`tick_count`).
- **Tick Buffering**: Player inputs and AI actions are queued as intent commands (`MoveIntent`, `InteractIntent`) and resolved during tick updates.

### Rule #3: Entity Component System (ECS) Design
- **Data-Driven**: Entities are pure IDs with attached data components (`Position`, `TileCollider`, `AtmosphereContainer`).
- **System Isolation**: Systems perform single, well-defined state transformations during ticks (`movement_system`, `atmosphere_propagation_system`).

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

# Linting and idiom checks (must pass with zero warnings)
cargo clippy -- -D warnings

# Format code
cargo fmt
```
