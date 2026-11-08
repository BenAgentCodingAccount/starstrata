# Starstrata Coding Guidelines for AI Agents

This file contains project-specific instructions for AI agents (and developers) working on the Starstrata codebase.

---

## Context

Starstrata is a high-fidelity space simulation RPG written in Rust, inspired by the deep simulation mechanics of *Dwarf Fortress*. The core simulation is built as a pure data layer (`starstrata_core`) that is completely decoupled from any rendering or viewport layer.

The project is built incrementally, component-by-component, with strict separation between simulation logic and presentation.

---

## When to Consult This File

Use this file whenever:
- You are about to implement new simulation logic or systems.
- You are modifying core simulation data structures (`starstrata_core`).
- You are working on a new viewport/renderer layer (terminal, 2D tilemap, 3D).
- You need to decide how to add new components or systems.

---

## Core Architectural Principles

### 1. Pure Simulation Decoupling

- **Never** import graphics, windowing, UI, or TUI libraries into `starstrata_core`.
- **Never** pass rendering `dt` (delta-time) into simulation systems.
- Simulation operates exclusively on discrete `Tick` steps and data components.
- Viewports consume read-only snapshots of the world state during or between ticks.

### 2. Discrete Fixed-Interval Ticks

- All environmental, physical, and entity state updates occur on discrete `Tick` steps.
- Player inputs and AI actions are queued as intent commands and resolved during tick updates.
- Tick determinism is critical: the same initial state and input sequence must produce identical results.

### 3. Entity Component System (ECS)

- Entities are pure IDs with attached data components.
- Systems perform single, well-defined state transformations per tick.
- Components should be minimal and composable.

---

## File Organization

```
starstrata/
├── AGENTS.md          # General AI agent guidelines (this file)
├── CLAUDE.md          # Project-specific coding instructions for AI agents
├── README.md          # Project overview
├── Cargo.toml         # Rust workspace and dependencies
├── src/
│   └── starstrata_core/  # Pure simulation domain (no rendering deps)
│       ├── mod.rs
│       ├── tick/
│       │   ├── mod.rs
│       │   └── scheduler.rs
│       ├── spatial/
│       │   ├── mod.rs
│       │   ├── tile_map.rs
│       │   └── tile.rs
│       ├── ecs/
│       │   ├── mod.rs
│       │   └── components.rs
│       └── viewport/
│           └── mod.rs   # Renderer adapters (terminal, tilemap, 3d)
└── docs/
    └── superpowers/
        └── specs/
            └── 2026-11-05-starstrata-architecture-design.md
```

---

## Coding Standards

1. **Add new simulation components in `starstrata_core/ecs/components.rs`**.
2. **Add new tick systems in `starstrata_core/tick/` modules**.
3. **Never add graphics code directly into `starstrata_core`**.
4. **Document component interactions** in inline comments and docstrings.
5. **Write unit tests for all core simulation logic**.

---

## Common Pitfalls to Avoid

- Leaking rendering dependencies into `starstrata_core`.
- Passing frame-based `dt` into tick systems.
- Assuming a single global state that spans viewports.
- Implementing monolithic rewrites without design approval.

---

## Keeping `main` green

Agents push directly to `main` (no branch protection), so these rules are what keep it working:

1. **Check CI before starting work.** Look at the latest CI run on `main` (`gh run list --branch main --limit 1`). If it is red, fixing it is your first task, before anything else.
2. **Run the full gate before every push**, in both feature configs:
   ```bash
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo clippy --all-targets --features graphics -- -D warnings
   cargo test
   cargo test --features graphics
   ```
   The checked-in pre-push hook runs exactly this. Enable it once per clone with `git config core.hooksPath .githooks`.
3. **Never push with a failing gate, and never bypass it** (`--no-verify`, `#[allow]` to silence a real problem, deleting or `#[ignore]`-ing a failing test). If a test is stale because behavior changed on purpose, update the test and say so in the commit message.
4. **Graphics code must stay behind `#[cfg(feature = "graphics")]`.** The default build is headless and must compile without winit/softbuffer/fontdue.

---

## Agent skills

### Issue tracker

Issues are tracked on GitHub (`BenAgentCodingAccount/starstrata`). See `docs/agents/issue-tracker.md`.

### Triage labels

Five canonical triage roles mapped to GitHub labels. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout: root `GLOSSARY.md` + `docs/adr/`. See `docs/agents/domain.md`. Neither file exists yet; they are created lazily by `/domain-modeling` when terms or decisions get resolved.
