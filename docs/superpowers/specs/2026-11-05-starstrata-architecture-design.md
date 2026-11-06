# Starstrata Architecture & System Design

**Date**: 2026-11-05  
**Status**: Draft / Pending Approval  
**Topic**: High-Fidelity Space Simulation RPG Core Engine

---

## 1. Intent & Context

Starstrata is a space-themed RPG designed for high-fidelity world and environmental simulation inspired by *Dwarf Fortress*. The goal is to build a rich, emergent space simulation engine piece-by-piece, starting from a pure simulation seed and expanding outward into complex ship/station ecosystems, atmospheres, crew behaviors, and space exploration.

The development methodology is strictly component-driven: building and validating isolated engine components step-by-step.

---

## 2. Goals, Non-Goals, and Anti-Goals

### Goals
- **High Simulation Fidelity**: Model physical properties of environments, tiles, ships, and entities deterministically.
- **Fixed-Interval Tick Engine**: Time operates on discrete ticks (`TickSystem`) abstracting real-time actions, entity updates, and systemic propagation.
- **Decoupled Viewport**: The simulation state (`starstrata_core`) has zero dependency on graphics libraries. It can be rendered by TUI, 2D Canvas/Tilemaps, or 3D viewports.
- **Modular ECS Architecture**: Built using Entity Component System patterns in Rust for scalable performance and clean system separation.

### Non-Goals
- **Immediate 3D Graphics**: Visual complexity must not gate simulation progress; 3D rendering is a future viewport upgrade path, not a initial blocker.
- **Twitch Action Combat**: Movement and action operate on tick steps rather than real-time physics frame rates.

### Anti-Goals
- **Monolithic Engine Design**: Tightly coupling simulation logic directly into render loops or engine scene trees.
- **Shallow Hardcoded Gameplay**: Creating scripted narrative triggers instead of systemic emergent behavior.

---

## 3. Constraints
- **Language**: Rust (2021 edition).
- **Platform**: Cross-platform desktop (Windows, Linux, macOS).
- **Concurrency & Safety**: Clean borrow mechanics; multi-threaded tick processing where applicable.

---

## 4. Architectural Approaches Considered

| Approach | Description | Trade-offs | Decision |
|---|---|---|---|
| **Rust + ECS (Bevy / Flecs)** | Native Rust core, data-oriented ECS layout, decoupled renderer. | High performance for DF-scale entities; strict borrow checker during prototyping. | **SELECTED** – Best fit for systemic depth & 3D upgradeability. |
| **TypeScript / Canvas** | Browser-native execution, rapid iteration. | JS single-thread & GC ceiling limits deep simulation at scale. | REJECTED |
| **C# / Godot Engine** | Integrated editor & UI engine viewport. | Scene-tree coupling risks leaking into pure simulation domain logic. | REJECTED |

---

## 5. System Architecture

```
+-------------------------------------------------------+
|                   Starstrata Engine                   |
+-------------------------------------------------------+
|  Viewport Layer (Render Target)                       |
|  - Terminal / TUI (Phase 1)                           |
|  - 2D Tilemap Viewport / 3D Renderer (Phase N)        |
+-------------------------------------------------------+
                           | consumes state
                           v
+-------------------------------------------------------+
|  starstrata_core (Pure Simulation Domain)             |
|  - TickSystem (Fixed-interval simulation loop)        |
|  - Spatial Map (2D Grid / Z-levels / Tiles)           |
|  - ECS World & Entities (Player, Crew, Objects)       |
|  - Systemic Pipelines (Atmosphere, Power, AI)         |
+-------------------------------------------------------+
```

---

## 6. Phase 1 Scope (Initial Component Build)

1. **Tick Engine Core**: A `TickScheduler` struct that tracks tick count and executes registered tick systems deterministically.
2. **Spatial Map Data Structure**: A grid map (`TileMap`, `Tile`, `Coordinate`) representing space tiles (Hull, Floor, Vacuum, Wall) with movement blocking attributes.
3. **Player & Spatial Entities**: Basic ECS entities with spatial coordinates (`Position`) and movement capabilities (`MoveCommand`).
4. **Console/Terminal Viewport**: A basic renderer layer displaying the map grid and entity positions to verify tick movement.

---

## 7. Left to Builder (Implementation Details)

- Selection of specific ECS crate (`bevy_ecs`, `hecs`, or `flecs`) for the Phase 1 prototype.
- Internal map storage layout (flat 1D vector with grid index math vs chunked 2D/3D matrix).
- Keybinding input parser mapping keyboard directional inputs to tick-buffered player actions.
