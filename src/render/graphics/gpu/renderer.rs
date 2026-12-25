// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! The GPU renderer for a window.

use std::io;
use std::sync::Arc;

use super::core::{new_instance, request_adapter, GpuCore};
use crate::render::graphics::camera::Camera;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics::GraphicsRenderer;
use crate::render::graphics_errors::GraphicsError;
use crate::render::snapshot::RenderSnapshot;
use crate::render::RenderTarget;

/// Draws frames to a winit window with wgpu.
///
/// Same picture as [`crate::render::graphics::softbuffer_renderer::SoftbufferRenderer`],
/// drawn by the GPU.
pub struct WgpuRenderer {
    window: Arc<winit::window::Window>,
    /// Kept to recreate the surface when it is lost.
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    core: GpuCore,
    camera: Camera,
    assets: RenderAssets,
    adapter_name: String,
    max_dimension: u32,
    /// When it started: the clock animated effects run on.
    started: std::time::Instant,
}

impl std::fmt::Debug for WgpuRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WgpuRenderer")
            .field("adapter", &self.adapter_name)
            .field("width", &self.config.width)
            .field("height", &self.config.height)
            .field("format", &self.config.format)
            .finish_non_exhaustive()
    }
}

impl WgpuRenderer {
    /// Start the GPU renderer on `window` at `width` x `height` pixels.
    ///
    /// Errors when there is no usable GPU; the caller can then fall back to
    /// the CPU renderer on the same window.
    pub fn new(
        window: Arc<winit::window::Window>,
        width: u32,
        height: u32,
    ) -> Result<Self, GraphicsError> {
        if width == 0 {
            return Err(GraphicsError::SizeZero { dimension: "width" });
        }
        if height == 0 {
            return Err(GraphicsError::SizeZero {
                dimension: "height",
            });
        }
        let instance = new_instance(Some(Box::new(Arc::clone(&window))));
        let surface = create_surface(&instance, &window)?;
        let adapter = request_adapter(&instance, Some(&surface))?;
        let caps = surface.get_capabilities(&adapter);
        // Prefer a plain (non-sRGB) format: colours are stored bytes, as in
        // the CPU framebuffer, and blending then matches it.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.has_srgb_suffix())
            .or_else(|| caps.formats.first().copied())
            .ok_or_else(|| GraphicsError::Gpu {
                stage: "surface",
                message: "the surface supports no formats".to_string(),
            })?;
        let alpha_mode = if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
            wgpu::CompositeAlphaMode::Opaque
        } else {
            wgpu::CompositeAlphaMode::Auto
        };
        let max_dimension = adapter.limits().max_texture_dimension_2d;
        let core = GpuCore::new(&adapter, format)?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: width.min(max_dimension),
            height: height.min(max_dimension),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: vec![],
        };
        surface.configure(core.device(), &config);
        Ok(WgpuRenderer {
            window,
            instance,
            surface,
            camera: Camera::new(config.width, config.height),
            config,
            core,
            assets: RenderAssets::new(),
            adapter_name: adapter.get_info().name,
            max_dimension,
            started: std::time::Instant::now(),
        })
    }

    /// The GPU adapter in use, for logs.
    pub fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    /// Draw one frame and present it. A frame the surface cannot take right
    /// now (window minimized, surface changed) is skipped, not an error.
    pub fn draw(&mut self, snapshot: &RenderSnapshot) -> Result<(), GraphicsError> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                // Draw this one; reconfigure for the next.
                let result = self.draw_into(snapshot, frame);
                self.surface.configure(self.core.device(), &self.config);
                return result;
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(self.core.device(), &self.config);
                return Ok(());
            }
            // A lost surface cannot be reconfigured: make a new one on the
            // same window, then skip this frame.
            wgpu::CurrentSurfaceTexture::Lost => {
                self.surface = create_surface(&self.instance, &self.window)?;
                self.surface.configure(self.core.device(), &self.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            // Only returned when an error scope or `on_uncaptured_error`
            // caught a validation error; this renderer sets neither (wgpu
            // panics first), so it means a bug, and is reported.
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(GraphicsError::Gpu {
                    stage: "frame",
                    message: "validation error getting the frame".to_string(),
                })
            }
        };
        self.draw_into(snapshot, frame)
    }

    fn draw_into(
        &mut self,
        snapshot: &RenderSnapshot,
        frame: wgpu::SurfaceTexture,
    ) -> Result<(), GraphicsError> {
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let size = (self.config.width, self.config.height);
        self.core.set_time(self.started.elapsed().as_secs_f32());
        self.core
            .render(&mut self.assets, snapshot, &self.camera, (&view, size))?;
        self.window.pre_present_notify();
        self.core.queue().present(frame);
        Ok(())
    }

    /// Resize the surface to `width` x `height` pixels (clamped to what the
    /// GPU supports).
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), GraphicsError> {
        if width == 0 {
            return Err(GraphicsError::SizeZero { dimension: "width" });
        }
        if height == 0 {
            return Err(GraphicsError::SizeZero {
                dimension: "height",
            });
        }
        self.config.width = width.min(self.max_dimension);
        self.config.height = height.min(self.max_dimension);
        self.surface.configure(self.core.device(), &self.config);
        self.set_ui_scale(self.camera.scale());
        Ok(())
    }
}

/// A surface on `window` from `instance`.
fn create_surface(
    instance: &wgpu::Instance,
    window: &Arc<winit::window::Window>,
) -> Result<wgpu::Surface<'static>, GraphicsError> {
    instance
        .create_surface(Arc::clone(window))
        .map_err(|e| GraphicsError::Gpu {
            stage: "surface",
            message: e.to_string(),
        })
}

impl GraphicsRenderer for WgpuRenderer {
    fn draw(&mut self, snapshot: &RenderSnapshot) -> Result<(), GraphicsError> {
        WgpuRenderer::draw(self, snapshot)
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<(), GraphicsError> {
        WgpuRenderer::resize(self, width, height)
    }

    fn set_ui_scale(&mut self, scale: f32) {
        let screen = (self.config.width, self.config.height);
        self.camera.set_screen(screen, scale);
    }

    fn width(&self) -> u32 {
        self.camera.viewport().0
    }

    fn height(&self) -> u32 {
        self.camera.viewport().1
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn camera_mut(&mut self) -> &mut Camera {
        &mut self.camera
    }

    fn assets_mut(&mut self) -> &mut RenderAssets {
        // The caller may change sprites or the font: rebuild the atlas.
        self.core.mark_assets_changed();
        &mut self.assets
    }

    fn assets(&self) -> &RenderAssets {
        &self.assets
    }
}

impl RenderTarget for WgpuRenderer {
    fn draw_snapshot(&mut self, snapshot: &RenderSnapshot) -> io::Result<()> {
        WgpuRenderer::draw(self, snapshot).map_err(|e| io::Error::other(e.to_string()))
    }

    fn resize(&mut self, width: u32, height: u32) -> io::Result<()> {
        WgpuRenderer::resize(self, width, height).map_err(|e| io::Error::other(e.to_string()))
    }

    fn width(&self) -> u32 {
        self.camera.viewport().0
    }

    fn height(&self) -> u32 {
        self.camera.viewport().1
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn animating(&self) -> bool {
        self.core.animating()
    }
}
