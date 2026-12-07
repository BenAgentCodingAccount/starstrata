# Starstrata Coding Guidelines for AI Agents

This file contains project-specific instructions for AI agents (and developers) working on the Starstrata codebase.

---

## Rule 0: maintainable, agent-editable, fast

This rule outranks convenience in every change, feature or fix.

1. **Keep code easy for agents to edit.** Small files with one concern each; small functions that each do one thing. Avoid large monolithic files whenever a split is possible.
2. **Keep it as fast as it can be.** Performance is a design goal, not a later pass.
3. **Refactor now if it will be needed later.** Before and during every change, check whether any part of the program's structure (files, modules, types, data flow, systems) should be restructured for long-term maintainability or speed. If the refactor will be needed eventually, do it now, even when it is expensive now. Weigh heavily in favour of refactoring.
4. **Ask when unsure** whether a refactor is worth it.

Oversized now, split it when you work in or next to it (counts as of 2026-12-07; drop a file from the list once it is split):

- Too much code in one file: `src/game/world.rs` (886 lines of code), `src/game/dock.rs` (686), `src/render/graphics/gpu/batch/mod.rs` (669), `src/render/mouse.rs` (600).
- Inline tests past 700 lines in total; move them to a sibling `tests.rs` (rule 6): `src/game/persistence/mod.rs` (994), `src/render/graphics/ui_draw.rs` (885), `src/game/engine.rs` (779), `src/render/graphics/mod.rs` (749), `src/game/power.rs` (743).

---

## Context

Starstrata is a high-fidelity space simulation RPG written in Rust, inspired by the deep simulation mechanics of *Dwarf Fortress*. The core simulation is a pure data layer (`src/game/`) that is completely decoupled from any rendering or viewport layer (`src/render/`).

The project is built incrementally, component-by-component, with strict separation between simulation logic and presentation.

---

## When to Consult This File

Use this file whenever:
- You are about to implement new simulation logic or systems.
- You are modifying core simulation data structures (`src/game/`).
- You are working on a new viewport/renderer layer (terminal, 2D tilemap, 3D).
- You need to decide how to add new components or systems.

---

## Core Architectural Principles

### 1. Pure Simulation Decoupling

- **Never** import graphics, windowing, UI, or TUI libraries into `src/game/`, and never name `crate::render` there, tests included (`tests/integration/layering.rs` checks). The simulation builds and runs headless; nothing in it may need the `graphics` feature. Viewports read it through `src/game/view.rs` and pick sprites themselves (`src/render/snapshot/entities.rs`).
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
├── AGENTS.md            # Architecture rules for AI agents and developers
├── CLAUDE.md            # Project-specific coding instructions (this file)
├── README.md            # Project overview
├── Cargo.toml           # Crate manifest; the `graphics` feature gates the renderer
├── src/
│   ├── main.rs          # Binary entry: launch, build engine and renderer, hand off to a loop
│   ├── app/             # Binary-only code: renderer choice, terminal loop, window loop
│   │                    #   (`graphics/`, one file per step), window input (`winit_input/`)
│   ├── lib.rs
│   ├── game/            # Pure simulation (no rendering deps, no dt)
│   │   ├── mod.rs       # Re-exports and `spawn_with_id`
│   │   ├── engine.rs    # `GameEngine`: constructors, `tick()`, read-only accessors
│   │   ├── schedule.rs  # `TickSystem`, `SystemSchedule`, `default_schedule()` (fixed order)
│   │   ├── systems/     # Tick systems, one module per area; big ones are `name/mod.rs` + `name/tests.rs`
│   │   │   ├── movement.rs      # FaceSystem, MovementSystem
│   │   │   ├── crew.rs          # CrewPlanSystem, CrewMoveSystem
│   │   │   ├── interact.rs      # InteractSystem
│   │   │   ├── items.rs         # ItemSystem
│   │   │   ├── construction.rs  # PlaceSiteSystem, CancelSiteSystem, WorkSystem
│   │   │   ├── power.rs         # PowerSystem
│   │   │   ├── atmosphere.rs    # AtmosphereSystem
│   │   │   ├── dock.rs          # BoardSystem, DockSystem
│   │   │   ├── flight.rs        # FlightSystem (helm controls, grid motion)
│   │   │   └── fall.rs          # FallSystem (things on a hole drop a level; runs last)
│   │   ├── persistence/    # `sim_state()`, `from_sim_state()`, `canonical_hash()`; grid and level records (`grids.rs`)
│   │   ├── test_support.rs # Shared helpers for the unit tests
│   │   ├── world.rs     # Tiles, `TileMap` and the ECS components (`Position` with its level `z`, `Path`, ...)
│   │   ├── state.rs     # `SimState` save records
│   │   ├── grid.rs      # `Grids`: stations and ships, transforms
│   │   ├── level.rs     # `Levels`, `Level`: a grid's stack of tile layers by `z` (see docs/design/z-levels.md)
│   │   ├── vertical.rs  # Between levels: `passes`, `vertical_moves` (stairs, ladders), `fall_target`, `openings`, `SEE_BELOW_LEVELS`
│   │   ├── heading.rs   # `Heading` (N/E/S/W, south default), local-direction rotation, `HeadingDef`
│   │   ├── dock.rs      # Dock links between grids
│   │   ├── defs.rs      # `Defs`: stats of every kind of thing, from assets/defs/*.ron; `StatOverrides`
│   │   ├── lighting/    # `LightMap`; `compute.rs` (light across all levels), `system.rs` (`LightSystem`, cached)
│   │   ├── atmosphere/  # Air and heat per tile: types (`mod.rs`), one step's maths (`step.rs`)
│   │   ├── power.rs, construction.rs, items.rs
│   │   ├── look.rs      # `look_at`: what the player sees of a tile (mouse hover, clicks)
│   │   ├── view.rs      # Read-only views for viewports: `things_on`, `ground_items`, `crew_debug` (no sprites)
│   │   ├── pathfinding.rs, routine.rs, rng.rs, trig.rs, action.rs
│   │   └── demo_scene/, demo_levels.rs, test_room.rs   # Starting scenes (demo_levels: the station's levels −1 and +1)
│   ├── render/          # Viewports: terminal, snapshots, UI (`ui/`, one file per screen), HUD readouts (`hud.rs`), mouse (`mouse.rs`); `graphics/` behind the feature
│   ├── launcher/        # CLI, options, save system (`SAVE_VERSION`)
│   └── assets/          # Embedded and on-disk assets
├── assets/defs/         # Human-editable definitions (items, structures, tiles, decorations)
├── tests/integration/   # All integration tests, one binary (`main.rs` lists the modules)
├── examples/            # Benchmarks and render tools
└── docs/                # Design docs; `docs/archive/` holds old reports
```

The schedule and system types can still be imported from
`crate::game::engine::...` through re-exports. New code should import them
from `crate::game::schedule` and `crate::game::systems`.

---

## Coding Standards

1. **Put stats of kinds of things in `assets/defs/*.ron`**, not in code: names, costs, stack sizes, power numbers and default uses are read from the game's `Defs` resource (`engine.defs()`, or `world.resource::<Defs>()` in a system). One instance that differs from its kind gets a `StatOverrides`. See `docs/design/defs-and-mouse.md`.
2. **Add new simulation components in `src/game/world.rs`**, or in the module that owns the feature (for example `src/game/construction.rs`).
3. **Add new tick systems in `src/game/systems/`**, one file per area, and register them in `default_schedule()` in `src/game/schedule.rs`. Registration order is part of determinism: never reorder existing systems.
4. **Never add graphics code directly into `src/game/`**. Renderers live in `src/render/`, and graphics code stays behind `#[cfg(feature = "graphics")]`.
5. **Document component interactions** in inline comments and docstrings.
6. **Write unit tests for all core simulation logic**, in a `#[cfg(test)] mod tests` beside the code: inline while it is short, and in a sibling `tests.rs` (the module becomes `name/mod.rs` + `name/tests.rs`, as `atmosphere/` is) once the tests would outweigh the code or push the file past a few hundred lines. Shared test helpers are in `src/game/test_support.rs`.

---

## Common Pitfalls to Avoid

- Leaking rendering dependencies into `src/game/`.
- Passing frame-based `dt` into tick systems.
- Assuming a single global state that spans viewports.
- Implementing monolithic rewrites without design approval.
- Letting iteration order leak into the simulation. `HashMap`/`HashSet` are for lookups only (iterating one in `src/game/` is a clippy error, `iter_over_hash_type`). `Query::iter` order changes across save and load: sort by `PersistId` (or position) before order can change the result, as the crew systems do.

---

## Keeping `main` green

Agents never push to `main`. Every ticket lands through its own pull request, and `main` only changes when a reviewer merges one. These rules are what keep it working:

1. **Check CI before starting work.** Look at the latest CI run on `main` (`gh run list --branch main --limit 1`). If it is red, report it on the issue tracker and stop; don't start a ticket on a red `main`.
2. **One change, one branch, one pull request.**
   - **No issue for work done right away.** When the maintainer asks for a change and it is implemented at once, don't open a GitHub issue to track it. Issues are for work that is deferred: ideas, bugs or features to do later.
   - Branch from the latest `main`. Name the branch `agent/<short-slug>`, or `agent/<N>-<short-slug>` when there is an issue, for example `agent/79-text-baseline`.
   - Open one PR into `main` for that change. The PR body says what changed. When there is an issue, put `Refs #<N>` in the PR body, and never `Closes`, `Fixes` or `Resolves`, so the issue stays open until review.
   - Never merge your own PR, and never push to `main`. The pre-push hook refuses pushes to `main`.
   - If review sends the ticket back, fix it on the **same branch and PR**.
   - The reviewer merges the PR (squash) and closes the issue.
3. **A blocked ticket waits until every blocker is closed.** Closed means its PR is merged. A blocker labeled `needs-review` is not done, because its code isn't on `main` yet.
4. **Run the full gate before every push**, in both feature configs:
   ```bash
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo clippy --all-targets --features graphics -- -D warnings
   cargo test
   cargo test --features graphics
   ```
   The checked-in pre-push hook runs exactly this, and CI runs it again on the PR. Enable the hook once per clone with `git config core.hooksPath .githooks`.
   **Pushing is how you run the full gate:** don't run it by hand and then push, which builds and tests everything twice. While working, build and test only what the change touches (`cargo test --lib <module>`, one feature config).
   Builds are heavy on disk, so keep their count down: no extra `target` directories (worktrees, `--target-dir`), and add integration tests as modules of `tests/integration/` (one binary), never as new files directly under `tests/`.
   A save-format fingerprint test lives in `tests/integration/save_format.rs`: if you change `SimState` or any save encoding, bump `SAVE_VERSION` in `launcher/save_system.rs` and append a new entry to `SAVE_FORMAT_HISTORY` in that test file.
5. **Never push with a failing gate, and never bypass it** (`--no-verify`, `#[allow]` to silence a real problem, deleting or `#[ignore]`-ing a failing test). If a test is stale because behavior changed on purpose, update the test and say so in the commit message.
6. **Graphics code must stay behind `#[cfg(feature = "graphics")]`.** The default build is headless and must compile without winit/softbuffer/fontdue.

Maintainers only: a direct push to `main` is possible for one push with `STARSTRATA_ALLOW_MAIN_PUSH=1` set. Agents must never set it.

---

## Agent skills

### Issue tracker

Issues are tracked on GitHub (`BenAgentCodingAccount/starstrata`). See `docs/agents/issue-tracker.md`.

### Triage labels

Five canonical triage roles mapped to GitHub labels. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout: root `GLOSSARY.md` + `docs/adr/`. See `docs/agents/domain.md`. Neither file exists yet; they are created lazily by `/domain-modeling` when terms or decisions get resolved.
