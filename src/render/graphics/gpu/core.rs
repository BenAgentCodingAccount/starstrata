// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! The wgpu part of the GPU renderer: device, pipeline, atlas texture and
//! frame encoding. Shared by the window renderer and the offscreen one.

use super::atlas::AtlasLayout;
use super::atlas_texture::{AtlasBindings, AtlasTexture};
use super::batch::{build_frame_with, BatchCache, Effects, ImageKey};
use super::instances::{pack_instances, INSTANCE_BYTES, INSTANCE_WORDS};
use super::light_texture::LightTexture;
use super::post::PostPass;
use crate::render::graphics::camera::Camera;
use crate::render::graphics::frame::{RenderAssets, CLEAR_COLOR};
use crate::render::graphics::tilemap_renderer::TileVisual;
use crate::render::graphics_errors::GraphicsError;
use crate::render::snapshot::RenderSnapshot;
use crate::render::ui::shape::{Kind, Shape};
use crate::render::ui::UiElement;

/// The frame on the GPU: what it shows and how it is drawn.
#[derive(Debug)]
struct Uploaded {
    snapshot: RenderSnapshot,
    camera: Camera,
    /// How many quads are the world's, and how many there are.
    world: u32,
    count: u32,
    /// Whether every quad of the world is an instance: none lacked its
    /// image.
    whole: bool,
    effects: Effects,
    /// Whether it moves with time ([`GpuCore::animating`]).
    animating: bool,
    /// When the console on show came on, if there is one ([`Kind::Boot`]).
    console_since: Option<f32>,
}

/// Uniform block: view matrix, camera, target (see `quad.wgsl`).
const GLOBALS_BYTES: u64 = 64;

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
    bind_layout: wgpu::BindGroupLayout,
    light_layout: wgpu::BindGroupLayout,
    light: LightTexture,
    post: PostPass,
    /// The quad pipeline drawing into the glow texture (`fs_glow`).
    glow_pipeline: wgpu::RenderPipeline,
    /// Seconds for animated effects ([`Self::set_time`]); 0 until set.
    time: f32,
    sampler: wgpu::Sampler,
    atlas: AtlasTexture,
    globals: wgpu::Buffer,
    instances: wgpu::Buffer,
    instance_capacity: usize,
    /// The instance bytes of the last frame, kept so each frame packs into
    /// the same allocation.
    instance_bytes: Vec<u8>,
    /// What the last frame laid out, for the atlas as it is.
    kept: BatchCache,
    /// The last frame, drawn again as it is while nothing in it changes.
    uploaded: Option<Uploaded>,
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
            source: wgpu::ShaderSource::Wgsl(
                concat!(include_str!("quad.wgsl"), include_str!("shape.wgsl")).into(),
            ),
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            // Linear, with texture coordinates snapped in the shader: crisp
            // pixel art that does not shimmer when a grid is turned.
            label: Some("atlas smooth-nearest"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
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
                        view_dimension: wgpu::TextureViewDimension::D2Array,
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
        let atlas = AtlasTexture::new(
            &device,
            &AtlasBindings {
                layout: &bind_layout,
                globals: &globals,
                sampler: &sampler,
            },
            1,
        );
        let light_layout = LightTexture::layout(&device);
        let light = LightTexture::new(&device, &light_layout, (1, 1));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("quad"),
            bind_group_layouts: &[Some(&bind_layout), Some(&light_layout)],
            immediate_size: 0,
        });

        let attributes = wgpu::vertex_attr_array![
            0 => Float32x4,
            1 => Float32x4,
            2 => Unorm8x4,
            3 => Unorm8x4,
            4 => Uint32,
            5 => Float32x4,
            6 => Uint32,
        ];
        // The quads drawn normally (`fs_main`), or into the glow texture
        // (`fs_glow`: glow masks in colour, everything else black).
        let quad_pipeline = |entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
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
                    entry_point: Some(entry),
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
            })
        };
        let pipeline = quad_pipeline("fs_main");
        let glow_pipeline = quad_pipeline("fs_glow");

        let post = PostPass::new(&device, format);
        let instance_capacity = 4096;
        let instances = Self::instance_buffer(&device, instance_capacity);

        Ok(GpuCore {
            device,
            queue,
            pipeline,
            bind_layout,
            light_layout,
            light,
            post,
            glow_pipeline,
            time: 0.0,
            sampler,
            atlas,
            globals,
            instances,
            instance_capacity,
            instance_bytes: Vec::new(),
            kept: BatchCache::default(),
            uploaded: None,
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

    /// Make room in the texture for every page `self.layout` has open.
    fn grow_atlas(&mut self) {
        let bindings = AtlasBindings {
            layout: &self.bind_layout,
            globals: &self.globals,
            sampler: &self.sampler,
        };
        self.atlas.ensure_layers(
            &self.device,
            &self.queue,
            &bindings,
            self.layout.page_count(),
        );
    }

    /// Lay out and upload every sprite in `assets`; glyphs start empty.
    fn rebuild_atlas(&mut self, assets: &RenderAssets) {
        let mut layout = AtlasLayout::new();
        let mut uploads = Vec::new();
        let white = [255u8; 4 * 4 * 4];
        uploads.extend(layout.add_rgba(ImageKey::White, 4, 4, &white));
        uploads.extend(layout.add_rgba(ImageKey::Glow, 4, 4, &white));
        for visual in TileVisual::ALL {
            if let Some(images) = assets.tilemap.tile_images(visual) {
                for (heading, s) in images.images() {
                    let key = ImageKey::Tile(visual.index() as u8, heading);
                    uploads.extend(layout.add_rgba(key, s.width(), s.height(), s.as_bytes()));
                }
                for (heading, s) in images.glows() {
                    let key = ImageKey::TileGlow(visual.index() as u8, heading);
                    uploads.extend(layout.add_rgba(key, s.width(), s.height(), s.as_bytes()));
                }
            }
            if let Some(images) = assets.tilemap.cut_images(visual) {
                for (heading, s) in images.images() {
                    let key = ImageKey::TileCut(visual.index() as u8, heading);
                    uploads.extend(layout.add_rgba(key, s.width(), s.height(), s.as_bytes()));
                }
            }
        }
        for visual in TileVisual::ALL {
            let images = assets.tilemap.joined_images(visual);
            let i = visual.index() as u8;
            for mask in 0..16u8 {
                let image = images.get(mask).map(|s| (ImageKey::Joined(i, mask), s));
                let glow = images
                    .glow(mask)
                    .map(|s| (ImageKey::JoinedGlow(i, mask), s));
                for (key, s) in image.into_iter().chain(glow) {
                    uploads.extend(layout.add_rgba(key, s.width(), s.height(), s.as_bytes()));
                }
            }
        }
        for mask in 0..16u8 {
            for kind in crate::game::world::SubfloorKind::ALL {
                if let Some(s) = assets.tilemap.laid_sprite(kind, mask) {
                    let key = ImageKey::Laid(kind as u8, mask);
                    uploads.extend(layout.add_rgba(key, s.width(), s.height(), s.as_bytes()));
                }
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
                for (heading, s) in images.glows() {
                    let key = ImageKey::EntityGlow(id, heading);
                    uploads.extend(layout.add_rgba(key, s.width(), s.height(), s.as_bytes()));
                }
            }
        }
        if let Some(s) = &assets.site_overlay {
            let key = ImageKey::SiteOverlay;
            uploads.extend(layout.add_rgba(key, s.width(), s.height(), s.as_bytes()));
        }
        self.layout = layout;
        self.grow_atlas();
        for up in &uploads {
            self.atlas.write(&self.queue, up);
        }
        self.atlas_dirty = false;
        // The assets may have changed how things are drawn.
        self.kept = BatchCache::default();
        self.uploaded = None;
    }

    /// Set the clock animated effects run on, in seconds (presentation
    /// only: the window passes real time, tests leave it still).
    pub fn set_time(&mut self, seconds: f32) {
        self.time = seconds;
    }

    /// Whether the last frame drawn had effects that move with time.
    pub fn animating(&self) -> bool {
        self.uploaded.as_ref().is_some_and(|u| u.animating)
    }

    /// Draw one frame from `snapshot` into `target` (a `width` x `height`
    /// view of a texture in the pipeline's format), which `camera` sees
    /// ([`Camera::scale`]).
    ///
    /// Without effects, every quad goes to `target` in one pass. With them
    /// ([`super::batch::Effects`]), the world goes to the post pass's scene
    /// texture, the post pass draws that to `target`, and the UI goes over
    /// it.
    pub fn render(
        &mut self,
        assets: &mut RenderAssets,
        snapshot: &RenderSnapshot,
        camera: &Camera,
        (target, size): (&wgpu::TextureView, (u32, u32)),
    ) -> Result<(), GraphicsError> {
        if self.atlas_dirty {
            self.rebuild_atlas(assets);
        }
        let shown = |u: &Uploaded| u.camera == *camera && u.snapshot == *snapshot;
        if !self.uploaded.as_ref().is_some_and(shown) {
            self.upload(assets, snapshot, camera)?;
        }
        self.queue.write_buffer(
            &self.globals,
            0,
            &globals_bytes(
                camera,
                size,
                self.srgb_target,
                self.time,
                !assets.no_effects,
                self.uploaded.as_ref().and_then(|u| u.console_since),
            ),
        );
        self.draw(size, target);
        Ok(())
    }

    /// Lay out the frame of `snapshot` and hand it to the GPU
    /// ([`Self::uploaded`]).
    fn upload(
        &mut self,
        assets: &mut RenderAssets,
        snapshot: &RenderSnapshot,
        camera: &Camera,
    ) -> Result<(), GraphicsError> {
        let mut batch = {
            let layout = &self.layout;
            build_frame_with(assets, &mut self.kept, snapshot, camera, &|k| {
                layout.contains(ImageKey::Glyph(k))
            })?
        };
        // Upload new glyphs, opening pages as needed. When every page is
        // full, start the atlas again from the sprites and rebuild the frame
        // so every glyph it needs is re-added.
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
            batch = build_frame_with(assets, &mut self.kept, snapshot, camera, &|_| false)?;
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
        self.grow_atlas();
        for up in &glyph_uploads {
            self.atlas.write(&self.queue, up);
        }

        self.light
            .update(&self.device, &self.queue, &self.light_layout, &batch.light);
        // The quads at the front that are as they were are there already.
        let whole = self.uploaded.as_ref().is_some_and(|u| u.whole);
        let mut same = if whole { batch.same_quads } else { 0 };
        let world = pack_instances(
            &batch.quads,
            same,
            batch.world_quads,
            &self.layout,
            &mut self.instance_bytes,
        );
        let count = self.instance_bytes.len() / INSTANCE_BYTES;
        if count > self.instance_capacity {
            self.instance_capacity = count.next_power_of_two();
            self.instances = Self::instance_buffer(&self.device, self.instance_capacity);
            same = 0;
        }
        if count > same {
            let from = same * INSTANCE_BYTES;
            let changed = &self.instance_bytes[from..];
            self.queue
                .write_buffer(&self.instances, from as u64, changed);
        }
        let world_quads = &batch.quads[..batch.world_quads.min(batch.quads.len())];
        let shapes = || {
            snapshot.ui.iter().filter_map(|e| match e {
                UiElement::Shape(shape) => Some(shape),
                _ => None,
            })
        };
        let since = self.uploaded.as_ref().and_then(|u| u.console_since);
        let on = shapes().any(|s| s.kind == Kind::Boot);
        self.uploaded = Some(Uploaded {
            snapshot: snapshot.clone(),
            camera: camera.clone(),
            world: world as u32,
            count: count as u32,
            whole: world == world_quads.len(),
            animating: !batch.effects.distortions.is_empty()
                || batch.effects.vision.moves()
                || batch.light.air_moving
                || batch.light.flickering
                // Working screens come to life (quad.wgsl's screen_life).
                || world_quads.iter().rev().any(|q| q.image.is_screen())
                || shapes().any(Shape::moves),
            console_since: on.then(|| since.unwrap_or(self.time)),
            effects: std::mem::take(&mut batch.effects),
        });
        self.kept.reuse(batch.quads);
        Ok(())
    }

    /// Draw the uploaded frame into `target`, as it is at this time.
    fn draw(&mut self, size: (u32, u32), target: &wgpu::TextureView) {
        let Some(frame) = &self.uploaded else { return };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        let clear = wgpu::LoadOp::Clear(clear_color(self.srgb_target));
        let (world, count) = (frame.world, frame.count);
        let quads = &self.pipeline;
        if frame.effects.is_empty() {
            self.quad_pass(&mut encoder, quads, target, clear, 0..count);
        } else {
            self.post
                .prepare(&self.device, &self.queue, size, &frame.effects, self.time);
            let scene = self.post.scene_view().expect("prepared");
            self.quad_pass(&mut encoder, quads, scene, clear, 0..world);
            if frame.effects.glow {
                let glow = self.post.glow_view().expect("prepared");
                let black = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
                self.quad_pass(&mut encoder, &self.glow_pipeline, glow, black, 0..world);
                self.post.blur(&mut encoder);
            }
            let black = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
            let mut pass = begin_pass(&mut encoder, "post and ui", target, black);
            self.post.draw(&mut pass);
            self.draw_quads(&mut pass, quads, world..count);
        }
        self.queue.submit(Some(encoder.finish()));
    }
}

impl GpuCore {
    /// One render pass into `view` (cleared or kept, by `load`) drawing the
    /// packed instances `range` with `pipeline` (the quad or glow one).
    fn quad_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        view: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
        range: std::ops::Range<u32>,
    ) {
        let mut pass = begin_pass(encoder, "quads", view, load);
        self.draw_quads(&mut pass, pipeline, range);
    }

    /// Draw the packed instances `range` in `pass`.
    fn draw_quads(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        range: std::ops::Range<u32>,
    ) {
        if !range.is_empty() {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, self.atlas.bind_group(), &[]);
            pass.set_bind_group(1, self.light.bind_group(), &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..4, range);
        }
    }
}

/// Begin a render pass into `view`, cleared or kept by `load`.
fn begin_pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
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

/// The uniform block for `camera` on a target of `size` pixels (see `Globals` in `quad.wgsl`); `effects`
/// is whether the world's shader effects are drawn, `console_since` when the
/// console on show came on.
fn globals_bytes(
    camera: &Camera,
    size: (u32, u32),
    srgb_target: bool,
    time: f32,
    effects: bool,
    console_since: Option<f32>,
) -> [u8; 64] {
    let (w, h) = camera.viewport();
    let (cx, cy) = camera.position();
    let z = camera.zoom();
    let (c, s) = camera.turn();
    let values: [f32; 16] = [
        z * c,
        -z * s,
        z * s,
        z * c,
        cx,
        cy,
        w as f32 / 2.0,
        h as f32 / 2.0,
        size.0 as f32 / camera.scale(),
        size.1 as f32 / camera.scale(),
        if srgb_target { 1.0 } else { 0.0 },
        time,
        if effects { 1.0 } else { 0.0 },
        console_since.unwrap_or(0.0),
        camera.scale(),
        camera.travel(),
    ];
    let mut bytes = [0u8; 64];
    for (out, v) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(values) {
        *out = v.to_le_bytes();
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globals_are_sixteen_little_endian_floats() {
        let mut camera = Camera::new(320, 240);
        camera.set_zoom(20.0);
        camera.set_position(5.0, 6.0);
        camera.set_travel(40.0);
        let bytes = globals_bytes(&camera, (320, 240), true, 2.5, true, Some(1.5));
        let f = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!([f(0), f(3), f(4), f(5)], [20.0, 20.0, 5.0, 6.0]);
        assert_eq!([f(8), f(9), f(10), f(11)], [320.0, 240.0, 1.0, 2.5]);
        assert_eq!(
            [f(12), f(13), f(14), f(15)],
            [1.0, 1.5, 1.0, 40.0],
            "effects, console, scale, travel"
        );
    }
}
