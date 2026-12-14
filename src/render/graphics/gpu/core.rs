// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! The wgpu part of the GPU renderer: device, pipeline, atlas texture and
//! frame encoding. Shared by the window renderer and the offscreen one.

use super::atlas::{AtlasLayout, Upload, ATLAS_SIZE};
use super::batch::{build_frame, ImageKey, Quad, Space};
use crate::render::graphics::camera::Camera;
use crate::render::graphics::frame::{RenderAssets, CLEAR_COLOR};
use crate::render::graphics::tilemap_renderer::TileVisual;
use crate::render::graphics_errors::GraphicsError;
use crate::render::snapshot::RenderSnapshot;

/// Words per quad instance: rect 4, uv 4, mul 1, tint 1, flags 1, pose 4.
/// Attributes are packed tightly, in this order (see `quad.wgsl`).
const INSTANCE_WORDS: usize = 15;
/// Bytes per quad instance.
const INSTANCE_BYTES: usize = INSTANCE_WORDS * 4;

/// Uniform block: view matrix, camera, target (see `quad.wgsl`).
const GLOBALS_BYTES: u64 = 48;

fn gpu_err(stage: &'static str, e: impl std::fmt::Display) -> GraphicsError {
    GraphicsError::Gpu {
        stage,
        message: e.to_string(),
    }
}

/// Open a wgpu instance; with a window, the instance knows its display.
pub(crate) fn new_instance(
    display: Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>>,
) -> wgpu::Instance {
    let desc = match display {
        Some(display) => wgpu::InstanceDescriptor::new_with_display_handle_from_env(display),
        None => wgpu::InstanceDescriptor::new_without_display_handle_from_env(),
    };
    wgpu::Instance::new(desc)
}

/// Pick an adapter (compatible with `surface` when there is one).
pub(crate) fn request_adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, GraphicsError> {
    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::default(),
        force_fallback_adapter: false,
        compatible_surface: surface,
        apply_limit_buckets: false,
    }))
    .map_err(|e| gpu_err("adapter", e))
}

/// Device, pipeline and atlas: everything but the render target.
pub struct GpuCore {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    atlas_texture: wgpu::Texture,
    globals: wgpu::Buffer,
    instances: wgpu::Buffer,
    instance_capacity: usize,
    /// The instance bytes of the last frame, kept so each frame packs into
    /// the same allocation.
    instance_bytes: Vec<u8>,
    layout: AtlasLayout,
    /// Whether the target encodes sRGB on write (colours are decoded first).
    srgb_target: bool,
    /// Set when assets change; the atlas is rebuilt before the next frame.
    atlas_dirty: bool,
}

impl std::fmt::Debug for GpuCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GpuCore")
            .field("instance_capacity", &self.instance_capacity)
            .field("srgb_target", &self.srgb_target)
            .finish_non_exhaustive()
    }
}

impl GpuCore {
    /// Create the device and pipeline for drawing into `format` targets.
    pub fn new(
        adapter: &wgpu::Adapter,
        format: wgpu::TextureFormat,
    ) -> Result<Self, GraphicsError> {
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("starstrata"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| gpu_err("device", e))?;

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("quad.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("quad.wgsl").into()),
        });

        let atlas_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas"),
            size: wgpu::Extent3d {
                width: ATLAS_SIZE,
                height: ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let atlas_view = atlas_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            // Linear, with texture coordinates snapped in the shader: crisp
            // pixel art that does not shimmer when a grid is turned.
            label: Some("atlas smooth-nearest"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: GLOBALS_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("quad bindings"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("quad bindings"),
            layout: &bind_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("quad"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });

        let attributes = wgpu::vertex_attr_array![
            0 => Float32x4,
            1 => Float32x4,
            2 => Unorm8x4,
            3 => Unorm8x4,
            4 => Uint32,
            5 => Float32x4,
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("quad"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: (INSTANCE_WORDS * 4) as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let instance_capacity = 4096;
        let instances = Self::instance_buffer(&device, instance_capacity);

        Ok(GpuCore {
            device,
            queue,
            pipeline,
            bind_group,
            atlas_texture,
            globals,
            instances,
            instance_capacity,
            instance_bytes: Vec::new(),
            layout: AtlasLayout::new(),
            srgb_target: format.has_srgb_suffix(),
            atlas_dirty: true,
        })
    }

    fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("quad instances"),
            size: (capacity * INSTANCE_WORDS * 4) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// The device, for creating targets.
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// The queue, for presenting and reading back.
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Rebuild the atlas from `assets` before the next frame (call after
    /// loading sprites or a font).
    pub fn mark_assets_changed(&mut self) {
        self.atlas_dirty = true;
    }

    fn write_upload(&self, up: &Upload) {
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.atlas_texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: up.x,
                    y: up.y,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &up.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(up.w * 4),
                rows_per_image: Some(up.h),
            },
            wgpu::Extent3d {
                width: up.w,
                height: up.h,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Lay out and upload every sprite in `assets`; glyphs start empty.
    fn rebuild_atlas(&mut self, assets: &RenderAssets) {
        let mut layout = AtlasLayout::new();
        let mut uploads = Vec::new();
        let white = [255u8; 4 * 4 * 4];
        uploads.extend(layout.add_rgba(ImageKey::White, 4, 4, &white));
        for visual in TileVisual::ALL {
            if let Some(images) = assets.tilemap.tile_images(visual) {
                for (heading, s) in images.images() {
                    let key = ImageKey::Tile(visual.index() as u8, heading);
                    uploads.extend(layout.add_rgba(key, s.width(), s.height(), s.as_bytes()));
                }
            }
        }
        for mask in 0..16u8 {
            if let Some(s) = assets.tilemap.cable_sprite(mask) {
                let key = ImageKey::Cable(mask);
                uploads.extend(layout.add_rgba(key, s.width(), s.height(), s.as_bytes()));
            }
            if let Some(s) = assets.tilemap.ledge_sprite(mask) {
                let key = ImageKey::Ledge(mask);
                uploads.extend(layout.add_rgba(key, s.width(), s.height(), s.as_bytes()));
            }
        }
        let mut ids: Vec<_> = assets.sprites.sprite_ids().collect();
        ids.sort_unstable();
        for id in ids {
            if let Some((images, _)) = assets.sprites.images(id) {
                for (heading, s) in images.images() {
                    let key = ImageKey::Entity(id, heading);
                    uploads.extend(layout.add_rgba(key, s.width(), s.height(), s.as_bytes()));
                }
            }
        }
        if let Some(s) = &assets.site_overlay {
            let key = ImageKey::SiteOverlay;
            uploads.extend(layout.add_rgba(key, s.width(), s.height(), s.as_bytes()));
        }
        for up in &uploads {
            self.write_upload(up);
        }
        self.layout = layout;
        self.atlas_dirty = false;
    }

    /// Draw one frame from `snapshot` into `target` (a `width` x `height`
    /// view of a texture in the pipeline's format).
    pub fn render(
        &mut self,
        assets: &mut RenderAssets,
        snapshot: &RenderSnapshot,
        camera: &Camera,
        target: &wgpu::TextureView,
    ) -> Result<(), GraphicsError> {
        if self.atlas_dirty {
            self.rebuild_atlas(assets);
        }
        let mut batch = {
            let layout = &self.layout;
            build_frame(assets, snapshot, camera, &|k| {
                layout.contains(ImageKey::Glyph(k))
            })?
        };
        // Upload new glyphs. When the atlas is full, start it again from the
        // sprites and rebuild the frame so every glyph it needs is re-added.
        let mut glyph_uploads = Vec::new();
        let mut overflow = false;
        for (key, g) in &batch.new_glyphs {
            match self
                .layout
                .add_coverage(ImageKey::Glyph(*key), g.w, g.h, &g.coverage)
            {
                Some(up) => glyph_uploads.push(up),
                None => {
                    overflow = true;
                    break;
                }
            }
        }
        if overflow {
            glyph_uploads.clear();
            self.rebuild_atlas(assets);
            batch = build_frame(assets, snapshot, camera, &|_| false)?;
            for (key, g) in &batch.new_glyphs {
                // Still full: the glyph is left out of this frame.
                if let Some(up) =
                    self.layout
                        .add_coverage(ImageKey::Glyph(*key), g.w, g.h, &g.coverage)
                {
                    glyph_uploads.push(up);
                }
            }
        }
        for up in &glyph_uploads {
            self.write_upload(up);
        }

        pack_instances(&batch.quads, &self.layout, &mut self.instance_bytes);
        let count = self.instance_bytes.len() / INSTANCE_BYTES;
        if count > self.instance_capacity {
            self.instance_capacity = count.next_power_of_two();
            self.instances = Self::instance_buffer(&self.device, self.instance_capacity);
        }
        if count > 0 {
            self.queue
                .write_buffer(&self.instances, 0, &self.instance_bytes);
        }
        self.queue
            .write_buffer(&self.globals, 0, &globals_bytes(camera, self.srgb_target));

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color(self.srgb_target)),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if count > 0 {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                pass.draw(0..4, 0..count as u32);
            }
        }
        self.queue.submit(Some(encoder.finish()));
        Ok(())
    }
}

/// The background colour as a clear value. An sRGB target expects linear
/// values, so the stored bytes are decoded first.
fn clear_color(srgb_target: bool) -> wgpu::Color {
    let c = |v: u8| {
        let v = v as f64 / 255.0;
        if !srgb_target {
            v
        } else if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    wgpu::Color {
        r: c(CLEAR_COLOR.r),
        g: c(CLEAR_COLOR.g),
        b: c(CLEAR_COLOR.b),
        a: 1.0,
    }
}

/// The uniform block for `camera` (see `Globals` in `quad.wgsl`).
fn globals_bytes(camera: &Camera, srgb_target: bool) -> [u8; 48] {
    let (w, h) = camera.viewport();
    let (cx, cy) = camera.position();
    let z = camera.zoom();
    let (c, s) = camera.turn();
    let values: [f32; 12] = [
        z * c,
        -z * s,
        z * s,
        z * c,
        cx,
        cy,
        w as f32 / 2.0,
        h as f32 / 2.0,
        w as f32,
        h as f32,
        if srgb_target { 1.0 } else { 0.0 },
        0.0,
    ];
    let mut bytes = [0u8; 48];
    for (out, v) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(values) {
        *out = v.to_le_bytes();
    }
    bytes
}

/// Pack quads into `out` as instance bytes (little-endian words, see
/// `quad.wgsl`), replacing what it held and keeping its allocation.
/// Quads whose image is missing from the atlas are skipped.
fn pack_instances(quads: &[Quad], layout: &AtlasLayout, out: &mut Vec<u8>) {
    out.clear();
    out.reserve(quads.len() * INSTANCE_BYTES);
    let mut word = |w: u32| out.extend_from_slice(&w.to_le_bytes());
    for q in quads {
        let Some(mut uv) = layout.uv(q.image) else {
            continue;
        };
        if q.image == ImageKey::White {
            // Sample the middle of the white block only.
            let (u, v) = ((uv[0] + uv[2]) / 2.0, (uv[1] + uv[3]) / 2.0);
            uv = [u, v, u, v];
        }
        if q.flip_x {
            uv.swap(0, 2);
        }
        for v in q.rect.iter().chain(uv.iter()) {
            word(v.to_bits());
        }
        word(u32::from_le_bytes(q.mul));
        word(u32::from_le_bytes(q.tint));
        word(match q.space {
            Space::World => 1,
            Space::Screen => 0,
        });
        for v in [q.pose.cos, q.pose.sin, q.pose.dx, q.pose.dy] {
            word(v.to_bits());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instances_pack_into_one_reused_buffer() {
        let mut layout = AtlasLayout::new();
        let _ = layout.add_rgba(ImageKey::SiteOverlay, 1, 1, &[255; 4]);
        let mut quad = Quad::image(Space::World, [1.0, 2.0, 3.0, 4.0], ImageKey::SiteOverlay);
        quad.mul = [1, 2, 3, 4];
        let missing = Quad::image(Space::World, [0.0; 4], ImageKey::Glyph(7));
        let mut out = Vec::new();
        pack_instances(&[quad, missing, quad], &layout, &mut out);
        assert_eq!(
            out.len(),
            2 * INSTANCE_BYTES,
            "the missing image is skipped"
        );
        let word = |i: usize| u32::from_le_bytes(out[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!(f32::from_bits(word(0)), 1.0);
        assert_eq!(f32::from_bits(word(3)), 4.0);
        assert_eq!(word(8), u32::from_le_bytes([1, 2, 3, 4]), "mul");
        assert_eq!(word(10), 1, "world space");
        assert_eq!(f32::from_bits(word(11)), 1.0, "unturned pose");
        // Packing again reuses the allocation.
        let at = out.as_ptr();
        pack_instances(&[quad], &layout, &mut out);
        assert_eq!((out.len(), out.as_ptr()), (INSTANCE_BYTES, at));
    }

    #[test]
    fn globals_are_twelve_little_endian_floats() {
        let mut camera = Camera::new(320, 240);
        camera.set_zoom(20.0);
        camera.set_position(5.0, 6.0);
        let bytes = globals_bytes(&camera, true);
        let f = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!([f(0), f(3), f(4), f(5)], [20.0, 20.0, 5.0, 6.0]);
        assert_eq!([f(8), f(9), f(10)], [320.0, 240.0, 1.0]);
    }
}
