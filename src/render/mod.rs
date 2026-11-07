//! Render module: engine-agnostic terminal rendering and input handling.
//!
//! All render sizes are unified on `u32`. Viewport dimensions are clamped to
//! `1..=u16::MAX` (the viewport size ceiling), which guarantees that any
//! `crossterm::cursor::MoveTo(u16, u16)` call driven by viewport dimensions
//! never truncates — cursor positions always fit in `u16`.
//!
//! This module provides:
//! - `snapshot`: `RenderSnapshot`, `build_snapshot`, `snapshot_to_grid`, `RenderEntity`, `Color`, `SpriteId`
//! - `graphics`: `GraphicsRenderer` trait (unrelated to `Renderer`; unified via `RenderBackend`)
//! - `Viewport`: Renderable area dimensions (`u32`, ceiling `u16::MAX`) with clamped setters
//! - `Renderer` trait + `TerminalRenderer`: Draw 2D char grids to terminal
//! - `RenderBackend`: sole unification mechanism between `Renderer` and `GraphicsRenderer`
//! - `GraphicsContext`: coordinated RAII guard for terminal/graphics resources
//! - `StarstrataInput` + `poll_input`: Raw key input mapping
//!
//! The renderer knows nothing about game logic, ECS, tiles, or bevy_ecs.
//! It simply draws a grid of characters and reports raw key input.

#[cfg(feature = "graphics")]
pub mod graphics;
pub mod graphics_context;
pub mod graphics_errors;
pub mod input;
pub mod snapshot;
pub mod terminal;
pub mod viewport;

// Re-exports for convenient importing
#[cfg(feature = "graphics")]
pub use graphics::framebuffer::{Color, FrameBuffer};
#[cfg(feature = "graphics")]
pub use graphics::GraphicsRenderer;
pub use graphics_context::GraphicsContext;
pub use graphics_errors::GraphicsError;
pub use input::{disable_raw, enable_raw, map_key, poll_input, RawGuard, StarstrataInput};
pub use snapshot::{build_snapshot, RenderEntity, RenderSnapshot, SpriteId};
pub use terminal::{Renderer, TerminalRenderer};
pub use viewport::Viewport;

use std::fmt;
use std::io;

/// Sole unification mechanism between [`Renderer`] (terminal) and
/// [`GraphicsRenderer`] (graphics).
///
/// `Renderer` and `GraphicsRenderer` are **unrelated traits**; they are not
/// generalized into one. `RenderBackend` is the only type that knows about
/// both, dispatching `draw`/`resize`/`width`/`height` to the active backend.
pub enum RenderBackend {
    Terminal(TerminalRenderer),
    #[cfg(feature = "graphics")]
    Graphics(Box<dyn GraphicsRenderer>),
}

impl RenderBackend {
    /// Draw one frame from `snapshot`.
    ///
    /// For the terminal backend: converts the snapshot to a char grid via
    /// [`crate::render::snapshot::snapshot_to_grid`], builds a [`Viewport`]
    /// from the snapshot's dimensions (snapshot is authoritative — Issue 7),
    /// and calls `TerminalRenderer::draw`, propagating any `io::Error`
    /// (Issue 1 — no `let _ =`).
    ///
    /// For the graphics backend: calls `GraphicsRenderer::draw`, mapping any
    /// error into an `io::Error`.
    pub fn draw(&mut self, snapshot: &RenderSnapshot) -> io::Result<()> {
        match self {
            RenderBackend::Terminal(r) => {
                let grid = snapshot::snapshot_to_grid(snapshot);
                let viewport = Viewport::new(snapshot.width, snapshot.height);
                r.draw(&grid, &viewport)
            }
            #[cfg(feature = "graphics")]
            RenderBackend::Graphics(r) => {
                r.draw(snapshot);
                Ok(())
            }
        }
    }

    /// Resize the backend to `width` x `height`.
    ///
    /// Terminal: `r.resize(width, height)` (u32, clamped internally).
    /// Graphics: `r.resize(width as u32, height as u32)`.
    pub fn resize(&mut self, width: u16, height: u16) {
        match self {
            RenderBackend::Terminal(r) => r.resize(u32::from(width), u32::from(height)),
            #[cfg(feature = "graphics")]
            RenderBackend::Graphics(r) => r.resize(u32::from(width), u32::from(height)),
        }
    }

    /// Returns the current tracked width.
    ///
    /// Terminal: `r.width()` as u16.
    /// Graphics: `r.width() as u16` (truncation documented).
    pub fn width(&self) -> u16 {
        match self {
            RenderBackend::Terminal(r) => r.width() as u16,
            #[cfg(feature = "graphics")]
            RenderBackend::Graphics(r) => r.width() as u16,
        }
    }

    /// Returns the current tracked height.
    ///
    /// Terminal: `r.height()` as u16.
    /// Graphics: `r.height() as u16` (truncation documented).
    pub fn height(&self) -> u16 {
        match self {
            RenderBackend::Terminal(r) => r.height() as u16,
            #[cfg(feature = "graphics")]
            RenderBackend::Graphics(r) => r.height() as u16,
        }
    }
}

impl fmt::Debug for RenderBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenderBackend::Terminal(_) => write!(f, "RenderBackend::Terminal"),
            #[cfg(feature = "graphics")]
            RenderBackend::Graphics(_) => write!(f, "RenderBackend::Graphics"),
        }
    }
}
