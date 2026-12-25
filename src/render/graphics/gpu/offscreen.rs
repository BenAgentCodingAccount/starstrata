// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Offscreen GPU rendering: draw a frame into memory.
//!
//! Used for screenshots (`render_demo_png --gpu`) and to check the GPU
//! picture against the CPU one. Needs a GPU adapter; on a machine without
//! one (such as CI), [`OffscreenGpu::new`] returns an error and callers skip.

use super::core::{new_instance, request_adapter, GpuCore};
use crate::render::graphics::camera::Camera;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics_errors::GraphicsError;
use crate::render::snapshot::RenderSnapshot;

/// Render target format: RGBA bytes, the same layout as a `FrameBuffer`.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The size in pixels of the screen `camera` sees.
fn screen(camera: &Camera) -> (u32, u32) {
    let (w, h) = camera.viewport();
    let pixels = |v: u32| (v as f32 * camera.scale()).round() as u32;
    (pixels(w), pixels(h))
}

/// A headless GPU renderer that returns RGBA pixels.
#[derive(Debug)]
pub struct OffscreenGpu {
    core: GpuCore,
    adapter_name: String,
}

impl OffscreenGpu {
    /// Open the default GPU adapter. Errors when there is none.
    pub fn new() -> Result<Self, GraphicsError> {
        let instance = new_instance(None);
        let adapter = request_adapter(&instance, None)?;
        let adapter_name = adapter.get_info().name;
        let core = GpuCore::new(&adapter, FORMAT)?;
        Ok(OffscreenGpu { core, adapter_name })
    }

    /// The adapter's name, for logs.
    pub fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    /// Rebuild the atlas from the assets before the next frame.
    pub fn mark_assets_changed(&mut self) {
        self.core.mark_assets_changed();
    }

    /// Set the clock animated effects run on, in seconds (it stays at 0
    /// unless set, so pictures repeat exactly).
    pub fn set_time(&mut self, seconds: f32) {
        self.core.set_time(seconds);
    }

    /// Draw one frame as a window's renderer does, keeping no picture: what
    /// it costs the CPU, for the benchmark. Does not wait for the GPU
    /// ([`Self::finish`]).
    pub fn draw(
        &mut self,
        assets: &mut RenderAssets,
        snapshot: &RenderSnapshot,
        camera: &Camera,
    ) -> Result<(), GraphicsError> {
        let size = screen(camera);
        let texture = self.target(size);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.core.render(assets, snapshot, camera, (&view, size))
    }

    /// Wait until the GPU has done everything asked of it.
    pub fn finish(&self) -> Result<(), GraphicsError> {
        let wait = wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        };
        let polled = self.core.device().poll(wait);
        polled.map(|_| ()).map_err(|e| GraphicsError::Gpu {
            stage: "readback",
            message: e.to_string(),
        })
    }

    /// A texture of `width` x `height` to draw into and copy from.
    fn target(&self, (width, height): (u32, u32)) -> wgpu::Texture {
        self.core.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Draw one frame at the size of the screen `camera` sees and return its pixels:
    /// `width * height * 4` RGBA bytes, row-major.
    pub fn render(
        &mut self,
        assets: &mut RenderAssets,
        snapshot: &RenderSnapshot,
        camera: &Camera,
    ) -> Result<Vec<u8>, GraphicsError> {
        let size = screen(camera);
        let (width, height) = size;
        if width == 0 {
            return Err(GraphicsError::SizeZero { dimension: "width" });
        }
        if height == 0 {
            return Err(GraphicsError::SizeZero {
                dimension: "height",
            });
        }
        let texture = self.target(size);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.core.render(assets, snapshot, camera, (&view, size))?;

        // Rows in a texture-to-buffer copy are padded to 256 bytes.
        let row_bytes = width * 4;
        let padded = row_bytes.div_ceil(256) * 256;
        let device = self.core.device();
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("offscreen readback"),
            size: (padded * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("readback"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.core.queue().submit(Some(encoder.finish()));

        let slice = readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.finish()?;
        rx.recv()
            .map_err(|e| GraphicsError::Gpu {
                stage: "readback",
                message: e.to_string(),
            })?
            .map_err(|e| GraphicsError::Gpu {
                stage: "readback",
                message: e.to_string(),
            })?;
        let data = slice.get_mapped_range().map_err(|e| GraphicsError::Gpu {
            stage: "readback",
            message: format!("{e:?}"),
        })?;
        let mut pixels = Vec::with_capacity((row_bytes * height) as usize);
        for row in 0..height {
            let start = (row * padded) as usize;
            pixels.extend_from_slice(&data[start..start + row_bytes as usize]);
        }
        drop(data);
        readback.unmap();
        Ok(pixels)
    }
}
