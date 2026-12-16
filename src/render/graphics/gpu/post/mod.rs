// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! The post pass: when a frame has effects ([`Effects`]), the world is
//! drawn into a scene texture instead of the target, and this pass draws
//! it to the target through `post.wgsl` (the reactor's distortion, the
//! glow's bloom), before the UI goes on top. A frame without effects skips
//! all of it.

mod bloom;
mod pipes;

use bloom::Bloom;
use pipes::{bind_group, bind_layout, fullscreen_pipeline, target_texture};

use super::batch::{Effects, MAX_DISTORTIONS};

/// Bytes of the uniform block: a head of 4 floats, the glow's 4, the
/// vision's 8, then 4 per distortion.
const POST_BYTES: usize = 64 + MAX_DISTORTIONS * 16;

/// How strongly the bloom is added over the scene.
const GLOW_STRENGTH: f32 = 0.9;

/// The post pipeline and the textures it reads.
pub struct PostPass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    format: wgpu::TextureFormat,
    /// The textures for the current frame size.
    frame: Option<Frame>,
}

/// The textures of one frame size.
struct Frame {
    scene: wgpu::TextureView,
    bloom: Bloom,
    bind_group: wgpu::BindGroup,
    size: (u32, u32),
}

impl PostPass {
    /// A post pass drawing to targets of `format` (the scene and glow
    /// textures have the same format, so the quad pipelines draw into them
    /// unchanged).
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("post.wgsl").into()),
        });
        // Binding 3: the bloom.
        let layout = bind_layout(device, "post bindings", 1);
        let pipeline = fullscreen_pipeline(device, &shader, &layout, format, "post");
        // Linear: a rippled pixel blends its neighbours; an unmoved one
        // samples its own texel's centre exactly; the half-size bloom is
        // stretched smoothly.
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
            frame: None,
        }
    }

    /// Get ready for a `size` frame: the textures made (or remade) to that
    /// size, and `effects` at `time` seconds written for the pass.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
        effects: &Effects,
        time: f32,
    ) {
        let size = (size.0.max(1), size.1.max(1));
        if self.frame.as_ref().is_none_or(|f| f.size != size) {
            self.frame = Some(self.make_frame(device, queue, size));
        }
        queue.write_buffer(&self.uniforms, 0, &uniform_bytes(size, effects, time));
    }

    /// The scene texture to draw the world into, once prepared.
    pub fn scene_view(&self) -> Option<&wgpu::TextureView> {
        self.frame.as_ref().map(|f| &f.scene)
    }

    /// The glow texture to draw the glow masks into, once prepared.
    pub fn glow_view(&self) -> Option<&wgpu::TextureView> {
        self.frame.as_ref().map(|f| f.bloom.glow_view())
    }

    /// Blur the glow drawn into [`Self::glow_view`] into the bloom.
    pub fn blur(&self, encoder: &mut wgpu::CommandEncoder) {
        if let Some(frame) = &self.frame {
            frame.bloom.blur(encoder);
        }
    }

    /// Draw the scene to `target` with the effects ([`Self::prepare`]
    /// first). The whole target is written.
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let Some(frame) = &self.frame else {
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
        pass.set_bind_group(0, &frame.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }

    fn make_frame(&self, device: &wgpu::Device, queue: &wgpu::Queue, size: (u32, u32)) -> Frame {
        let scene = target_texture(device, self.format, size, "scene");
        let bloom = Bloom::new(device, queue, self.format, &self.sampler, size);
        let textures = [&scene, bloom.glow_view()];
        let bind_group = bind_group(
            device,
            &self.layout,
            &self.uniforms,
            &textures,
            &self.sampler,
        );
        Frame {
            scene,
            bloom,
            bind_group,
            size,
        }
    }
}

/// The uniform block (see `Post` in `post.wgsl`): size, time and count;
/// the glow's strength (0 with no glow); the vision (how hurt, then each
/// of its conditions as 0 or 1); then each distortion's centre, radius and
/// strength.
fn uniform_bytes(size: (u32, u32), effects: &Effects, time: f32) -> [u8; POST_BYTES] {
    let mut floats = [0f32; POST_BYTES / 4];
    let shown = &effects.distortions[..effects.distortions.len().min(MAX_DISTORTIONS)];
    floats[..4].copy_from_slice(&[size.0 as f32, size.1 as f32, time, shown.len() as f32]);
    floats[4] = if effects.glow { GLOW_STRENGTH } else { 0.0 };
    let v = effects.vision;
    let on = |b: bool| if b { 1.0 } else { 0.0 };
    floats[8..16].copy_from_slice(&[
        f32::from(v.hurt_permille) / 1000.0,
        on(v.critical),
        on(v.pale),
        on(v.breathless),
        on(v.blurred),
        on(v.blind),
        on(v.down),
        0.0,
    ]);
    for (i, d) in shown.iter().enumerate() {
        floats[16 + i * 4..20 + i * 4]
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
    fn the_uniforms_hold_the_head_the_glow_the_vision_then_each_ripple() {
        let effects = Effects {
            glow: true,
            distortions: vec![Distortion {
                centre: (10.0, 20.0),
                radius: 30.0,
                strength: 0.5,
            }],
            vision: crate::render::vision::Vision {
                hurt_permille: 250,
                blind: true,
                ..Default::default()
            },
        };
        let bytes = uniform_bytes((640, 480), &effects, 1.5);
        let f = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!([f(0), f(1), f(2), f(3)], [640.0, 480.0, 1.5, 1.0]);
        assert_eq!(f(4), GLOW_STRENGTH);
        assert_eq!([f(8), f(9), f(12), f(13)], [0.25, 0.0, 0.0, 1.0]);
        assert_eq!([f(16), f(17), f(18), f(19)], [10.0, 20.0, 30.0, 0.5]);
        assert_eq!(f(20), 0.0, "the rest is empty");
        let still = Effects::default();
        let bytes = uniform_bytes((640, 480), &still, 0.0);
        assert_eq!(
            f32::from_le_bytes(bytes[16..20].try_into().unwrap()),
            0.0,
            "no glow"
        );
    }
}
