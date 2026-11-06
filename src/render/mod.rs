//! Render module: engine-agnostic terminal rendering and input handling.
//!
//! This module provides:
//! - `Viewport`: Renderable area dimensions with clamped setters
//! - `Renderer` trait + `TerminalRenderer`: Draw 2D char grids to terminal
//! - `StarstrataInput` + `poll_input`: Raw key input mapping
//!
//! The renderer knows nothing about game logic, ECS, tiles, or bevy_ecs.
//! It simply draws a grid of characters and reports raw key input.

pub mod input;
pub mod terminal;
pub mod viewport;

// Re-exports for convenient importing
pub use input::{disable_raw, enable_raw, map_key, poll_input, RawGuard, StarstrataInput};
pub use terminal::{Renderer, TerminalRenderer};
pub use viewport::Viewport;
