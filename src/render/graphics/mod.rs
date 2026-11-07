// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Graphics module: resource caps, asset loading, atlases, glyph cache,
//! and the softbuffer renderer placeholder.
//!
//! All items in this module are gated behind the `graphics` feature. The
//! `limits` sub-module has no external dependencies and compiles with or
//! without the feature; every other sub-module imports graphics crates and
//! is `#[cfg(feature = "graphics")]`.
//!
//! # Accounting model
//!
//! Resources are tracked in two separate pools:
//!
//! 1. **Resource pool** ([`crate::render::graphics::limits::MAX_RESOURCE_MEMORY_BYTES`]):
//!    atlases, decoded images, fonts, glyph cache entries.
//! 2. **Framebuffer pool** ([`crate::render::graphics::limits::MAX_FRAMEBUFFER_BYTES`]):
//!    framebuffer/back-buffer memory only.
//!
//! These pools are enforced independently.

#![allow(dead_code)] // placeholder modules until Phase 2

pub mod limits;

#[cfg(feature = "graphics")]
pub mod asset_loader;

#[cfg(feature = "graphics")]
mod atlas;

#[cfg(feature = "graphics")]
mod glyph_cache;

#[cfg(feature = "graphics")]
pub mod softbuffer_renderer;

#[cfg(feature = "graphics")]
pub mod framebuffer;

#[cfg(feature = "graphics")]
pub mod font_renderer;

#[cfg(feature = "graphics")]
pub mod sprite_loader;

#[cfg(feature = "graphics")]
pub mod sprite_renderer;

#[cfg(feature = "graphics")]
pub mod camera;

#[cfg(feature = "graphics")]
pub mod tilemap_renderer;

use crate::render::graphics::camera::Camera;
use crate::render::graphics_errors::GraphicsError;
use crate::render::snapshot::RenderSnapshot;

/// Trait for rendering a frame to a graphics surface.
///
/// Implementations are responsible for presenting a full frame from a
/// [`RenderSnapshot`] to a graphics surface (e.g. `winit` + `softbuffer`).
///
/// Errors from drawing (tile culling, sprite blitting, text rasterization,
/// buffer presentation) are propagated — they must never be silently
/// swallowed.
///
/// # Object safety
///
/// This trait is object-safe: it has no `async` methods, no generic
/// parameters, and no `Self: Sized` bounds. It can be used as `Box<dyn
/// GraphicsRenderer>`.
pub trait GraphicsRenderer {
    /// Draw one frame from `snapshot` to the graphics surface.
    ///
    /// Returns an error if any part of the draw pipeline fails. Callers must
    /// handle the error; it must not be discarded.
    fn draw(&mut self, snapshot: &RenderSnapshot) -> Result<(), GraphicsError>;

    /// Resize the graphics surface to `width` x `height` pixels.
    fn resize(&mut self, width: u32, height: u32);

    /// Returns the current tracked width in pixels.
    fn width(&self) -> u32;

    /// Returns the current tracked height in pixels.
    fn height(&self) -> u32;

    /// Returns `self` as `&mut dyn Any` for downcasting to a concrete
    /// renderer type (e.g. `SoftbufferRenderer`).
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;

    /// Returns mutable access to the camera for pan/zoom control.
    ///
    /// Implementations that have a camera should return it; implementations
    /// without a camera can return a dummy or panic. Callers should prefer
    /// this over downcasting to a concrete renderer type.
    fn camera_mut(&mut self) -> &mut Camera;
}
