## Description
Research and plan a custom 2D graphics engine for Starstrata, including how to fit it into the existing architecture early so we can build around it. Long-term goal: eventually support 3D graphics as well.

**Motivation**: User wants granular control over rendering, so we implement our own engine rather than adopting an existing one. An early step is a super-basic graphics engine that renders basic shapes/text, which will evolve into the full 2D renderer and later a 3D renderer.

**Key decisions from decision log**:
- None yet — this is a research ticket to determine the stack and integration plan.

**Scope**:
1. Research existing Rust 2D graphics approaches (custom wgpu/pixels/sdl2 etc.) — evaluate tradeoffs for granular control
2. Propose how the 2D engine integrates with AGENTS.md Rule #1 (pure simulation decoupled from rendering): renderer consumes read-only snapshots of world state
3. Design a `Renderer` trait extension or new `GraphicsRenderer` that sits alongside the existing terminal `Renderer` trait
4. Plan for dual 2D → 3D evolution path (abstraction layer that can support both)
5. Define MVP: basic shapes (rect, circle, line) and text rendering to a window/offscreen buffer
6. Identify crates needed (wgpu, pixels, softbuffer, etc.) and any new dependencies
7. Determine where in the crate structure the graphics engine lives (new `src/graphics/` module/crate vs `render/`)

**Files to create/modify**:
- `src/graphics/` (new module/crate for 2D engine) — TBD by research
- `render/` — may need extension to support switching between terminal and graphics backends
- `Cargo.toml` — add graphics dependencies
- `docs/` — architecture decision record for graphics engine choice

**Acceptance criteria**:
- Research document published with recommended 2D engine stack
- Integration plan showing how graphics renderer plugs into existing `SystemSchedule` tick flow
- Clear path from 2D MVP to eventual 3D support
- No changes to `game/` simulation code (Rule #1: zero rendering deps in core)

**Priority**: P1 (architecture planning before implementation; does not block #5 save/load)
**Labels**: `graphics`, `2d`, `architecture`, `research`, `phase2d`
