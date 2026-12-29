# Starstrata

**Starstrata** is a high-fidelity space RPG and systemic world engine written in Rust, inspired by the deep, emergent simulation mechanics of *Dwarf Fortress*.

## Core Vision

Starstrata models space environments, stations, ships, atmospheric conditions, and autonomous entities down to their physical properties. Built with a pure Entity Component System (ECS) architecture, Starstrata decouples core simulation rules from rendering viewports—enabling a initial 2D tile-based interface that can seamlessly scale to isometric or 3D viewports in the future.

## Key Principles

- **Systemic Depth**: Complex emergent interactions over hardcoded scripts.
- **Fixed-Interval Tick Engine**: Time operates on discrete ticks, allowing precise calculation of environmental, physical, and entity states.
- **Decoupled Viewport**: Game state logic is strictly isolated from visual presentation.
- **Modular Component Design**: Systems are built incrementally component-by-component (tick loop, tile map, atmosphere, power grid, crew AI).

## Documentation

- Architecture & Design Specs: [`docs/superpowers/specs/2026-11-05-starstrata-architecture-design.md`](docs/superpowers/specs/2026-11-05-starstrata-architecture-design.md)
- Demo Guide: [`docs/demo.md`](docs/demo.md) — run, controls, station layout, and CI checks

## Tech Stack

- **Language**: Rust
- **Architecture**: Entity Component System (ECS) + Decoupled Renderer
- **Simulation**: Discrete fixed-interval tick loop

## Attribution & Third-Party Notices

Starstrata bundles third-party libraries and font assets under their respective licenses. See [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) for the complete, versioned dependency table with license and copyright details.

Bundled font: `assets/fonts/default.ttf` (Chakra Petch) — SIL Open Font License 1.1. Full license text at [`assets/fonts/OFL.txt`](assets/fonts/OFL.txt). `StarstrataPlate-Bold.ttf` is our own, drawn by `art/font.py`.

## Status

A playable 2D demo exists: run `cargo run --features graphics -- --renderer graphics` to explore a space station with crew, items, and distinct tile kinds.
