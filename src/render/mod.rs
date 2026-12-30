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

pub mod atmos_colors;
#[cfg(feature = "graphics")]
pub mod build_preview;
pub mod clock;
#[cfg(feature = "graphics")]
pub mod drilling;
#[cfg(feature = "graphics")]
pub mod exhaust;
#[cfg(feature = "graphics")]
pub mod flames;
#[cfg(feature = "graphics")]
pub mod graphics;
pub mod graphics_context;
pub mod graphics_errors;
pub mod health_hud;
pub mod hud;
pub mod input;
#[cfg(test)]
mod item_flow_tests;
#[cfg(feature = "graphics")]
pub mod job_bars;
#[cfg(feature = "graphics")]
pub mod landing;
#[cfg(feature = "graphics")]
pub mod lighting;
#[cfg(feature = "graphics")]
pub mod lot_notes;
pub mod medical_text;
#[cfg(feature = "graphics")]
pub mod mood_marks;
pub mod mouse;
#[cfg(feature = "graphics")]
pub mod order_lines;
#[cfg(feature = "graphics")]
pub mod pointer;
#[cfg(feature = "graphics")]
pub mod reorient;
#[cfg(feature = "graphics")]
pub mod rock_marks;
pub mod rts_bar;
#[cfg(feature = "graphics")]
pub mod selection;
#[cfg(feature = "graphics")]
pub mod shots;
pub mod sight;
pub mod snapshot;
pub mod speed_buttons;
#[cfg(feature = "graphics")]
pub mod sprays;
pub mod sprite_registry;
#[cfg(feature = "graphics")]
mod square;
pub mod terminal;
#[cfg(feature = "graphics")]
/// The turning heads of laser turrets.
pub mod turret_heads;
pub mod ui;
pub mod viewport;
pub mod vision;

// Re-exports for convenient importing
#[cfg(feature = "graphics")]
pub use graphics::framebuffer::{Color, FrameBuffer};
#[cfg(feature = "graphics")]
pub use graphics::GraphicsRenderer;
pub use graphics_context::GraphicsContext;
pub use graphics_errors::GraphicsError;
pub use input::{
    disable_raw, enable_raw, held_move_to_enqueue, map_key, poll_input, RawGuard, StarstrataInput,
};
pub use snapshot::{
    build_snapshot, build_snapshot_blended, LadderLook, RenderEntity, RenderSnapshot, SpriteId,
};
pub use terminal::{Renderer, TerminalRenderer};
pub use viewport::Viewport;

use std::fmt;
use std::io;

/// Common interface shared by terminal and graphics renderers.
///
/// `Renderer` (terminal) and [`crate::render::graphics::GraphicsRenderer`]
/// are unrelated traits; `RenderTarget` is the single shared abstraction
/// that `RenderBackend` dispatches through, removing the dual-interface
/// seam that leaked renderer-specific knowledge into callers.
pub trait RenderTarget {
    /// Draw one frame from `snapshot`.
    fn draw_snapshot(&mut self, snapshot: &RenderSnapshot) -> io::Result<()>;

    /// Resize the target to `width` x `height`.
    ///
    /// Returns an error if the resize fails (e.g., invalid dimensions).
    /// Implementations should clamp dimensions to valid limits if possible,
    /// and return an error if the request cannot be satisfied.
    fn resize(&mut self, width: u32, height: u32) -> io::Result<()>;

    /// Returns the current tracked width.
    fn width(&self) -> u32;

    /// Returns the current tracked height.
    fn height(&self) -> u32;

    /// Downcast to a concrete renderer type.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;

    /// Whether the last frame drawn moves on its own (an animated effect,
    /// such as the reactor's distortion), so the window should keep
    /// drawing frames while nothing else changes. Default no.
    fn animating(&self) -> bool {
        false
    }
}

/// Sole unification mechanism between [`Renderer`] (terminal) and
/// [`GraphicsRenderer`] (graphics).
///
/// `Renderer` and `GraphicsRenderer` are **unrelated traits**; they are not
/// generalized into one. `RenderBackend` is the only type that knows about
/// both, dispatching `draw`/`resize`/`width`/`height` to the active backend
/// through the `RenderTarget` trait object.
pub struct RenderBackend {
    inner: Box<dyn RenderTarget>,
}

impl RenderBackend {
    /// Wraps any `RenderTarget` implementor in a `RenderBackend`.
    pub fn new(inner: Box<dyn RenderTarget>) -> Self {
        Self { inner }
    }

    /// Draw one frame from `snapshot`.
    pub fn draw(&mut self, snapshot: &RenderSnapshot) -> io::Result<()> {
        self.inner.draw_snapshot(snapshot)
    }

    /// Resize the backend to `width` x `height`.
    ///
    /// Returns an error if the resize fails (e.g., invalid dimensions).
    /// The error is logged but does not halt the game.
    pub fn resize(&mut self, width: u32, height: u32) -> io::Result<()> {
        self.inner.resize(width, height)
    }

    /// Returns the current tracked width.
    pub fn width(&self) -> u32 {
        self.inner.width()
    }

    /// Returns the current tracked height.
    pub fn height(&self) -> u32 {
        self.inner.height()
    }

    /// Downcast to a concrete renderer type.
    pub fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self.inner.as_any_mut()
    }

    /// Whether the last frame drawn moves on its own
    /// ([`RenderTarget::animating`]).
    pub fn animating(&self) -> bool {
        self.inner.animating()
    }
}

impl fmt::Debug for RenderBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RenderBackend")
    }
}
