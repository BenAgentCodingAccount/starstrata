//! All integration tests, in one test binary per feature config.
//!
//! One binary instead of one per file: each test binary is a separate link
//! with its own debug info, so merging them cuts build time and disk
//! writes. Add a new integration test as a module here, not as a new file
//! directly under `tests/` (cargo would make that its own binary).
//! Graphics-only modules gate themselves with `#![cfg(feature = "graphics")]`.

mod assets;
mod crafting;
mod demo_scene;
mod determinism_hash;
mod drifting;
mod gpu_parity;
mod gpu_shader;
mod layering;
mod levels;
mod render;
mod renderer_headless;
mod save_format;
mod sectors;
mod turned_docks;
