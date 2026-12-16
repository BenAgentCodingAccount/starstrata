// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! The post pass: when a frame has effects ([`Effects`]), the world is
//! drawn into a scene texture instead of the target, and this pass draws
//! it to the target through `post.wgsl` (the reactor's distortion), before
//! the UI goes on top. A frame without effects skips all of it.

use super::batch::{Effects, MAX_DISTORTIONS};

/// Bytes of the uniform block: a head of 4 floats, then 4 per distortion.
const POST_BYTES: usize = 16 + MAX_DISTORTIONS * 16;

/// The post pipeline and the scene texture it reads.
pub struct PostPass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    format: wgpu::TextureFormat,
    /// The scene texture's view and bind group, and its size.
    scene: Option<Scene>,
}

struct Scene {
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    size: (u32, u32),
}

impl PostPass {
    /// A post pass drawing to targets of `format` (the scene texture has
    /// the same format, so the quad pipeline draws into it unchanged).
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("post.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post bindings"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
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
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("post"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // Linear: a rippled pixel blends its neighbours; an unmoved one
        // samples its own texel's centre exactly.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("scene"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("post uniforms"),
            size: POST_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        PostPass {
            pipeline,
            layout,
            sampler,
            uniforms,
            format,
            scene: None,
        }
    }

    /// Get ready for a `size` frame: the scene texture made (or remade) to
    /// that size, and `effects` at `time` seconds written for the pass.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
        effects: &Effects,
        time: f32,
    ) {
        let size = (size.0.max(1), size.1.max(1));
        if self.scene.as_ref().is_none_or(|s| s.size != size) {
            self.scene = Some(self.make_scene(device, size));
        }
        queue.write_buffer(&self.uniforms, 0, &uniform_bytes(size, effects, time));
    }

    /// The scene texture to draw the world into, once prepared.
    pub fn scene_view(&self) -> Option<&wgpu::TextureView> {
        self.scene.as_ref().map(|s| &s.view)
    }

    /// Draw the scene to `target` with the effects ([`Self::prepare`]
    /// first). The whole target is written.
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let Some(scene) = &self.scene else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("post"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &scene.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }

    fn make_scene(&self, device: &wgpu::Device, size: (u32, u32)) -> Scene {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post bindings"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        Scene {
            view,
            bind_group,
            size,
        }
    }
}

/// The uniform block (see `Post` in `post.wgsl`): size, time and count,
/// then each distortion's centre, radius and strength.
fn uniform_bytes(size: (u32, u32), effects: &Effects, time: f32) -> [u8; POST_BYTES] {
    let mut floats = [0f32; POST_BYTES / 4];
    let shown = &effects.distortions[..effects.distortions.len().min(MAX_DISTORTIONS)];
    floats[..4].copy_from_slice(&[size.0 as f32, size.1 as f32, time, shown.len() as f32]);
    for (i, d) in shown.iter().enumerate() {
        floats[4 + i * 4..8 + i * 4]
            .copy_from_slice(&[d.centre.0, d.centre.1, d.radius, d.strength]);
    }
    let mut bytes = [0u8; POST_BYTES];
    for (out, v) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(floats) {
        *out = v.to_le_bytes();
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::graphics::gpu::batch::Distortion;

    #[test]
    fn the_uniforms_hold_the_head_then_each_ripple() {
        let effects = Effects {
            distortions: vec![Distortion {
                centre: (10.0, 20.0),
                radius: 30.0,
                strength: 0.5,
            }],
        };
        let bytes = uniform_bytes((640, 480), &effects, 1.5);
        let f = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!([f(0), f(1), f(2), f(3)], [640.0, 480.0, 1.5, 1.0]);
        assert_eq!([f(4), f(5), f(6), f(7)], [10.0, 20.0, 30.0, 0.5]);
        assert_eq!(f(8), 0.0, "the rest is empty");
    }
}
