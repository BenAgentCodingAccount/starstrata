// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! GPU renderer (wgpu).
//!
//! Draws the same frame as the CPU renderer, as instanced textured quads:
//! - [`batch`] turns a snapshot into quads (no GPU needed; unit-tested);
//! - [`atlas`] lays every sprite and glyph out in one texture;
//! - [`light_field`] lays each drawn layer's light out in another, which
//!   the shader blends per pixel (smooth lighting);
//! - `post` draws the world through screen effects (the reactor's
//!   distortion) when a frame has any;
//! - `core` owns the wgpu device, pipeline and atlas texture;
//! - [`WgpuRenderer`] draws to a window, [`OffscreenGpu`] to memory (tests,
//!   screenshots, comparisons with the CPU picture).
//!
//! World quads are positioned by a camera matrix in the shader, so rotated
//! grids and a rotating camera need no change to the CPU-side layout.

pub mod atlas;
mod atlas_texture;
pub mod batch;
mod core;
mod instances;
pub mod light_field;
mod light_texture;
mod offscreen;
mod post;
mod renderer;

pub use offscreen::OffscreenGpu;
pub use renderer::WgpuRenderer;
