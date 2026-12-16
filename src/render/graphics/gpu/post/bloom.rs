// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Bloom: the frame's glow masks, drawn at half size into a glow texture
//! (`quad.wgsl`'s `fs_glow`: masks in colour, all else black, so what
//! stands in front of a light hides it), then blurred across and down
//! (`blur.wgsl`). The post pass adds the result over the scene.

/// The glow textures (half the frame's size) and the blur that softens
/// them.
pub struct Bloom {
    pipeline: wgpu::RenderPipeline,
    /// The texel step of each direction, across then down (kept alive for
    /// the bind groups).
    _steps: [wgpu::Buffer; 2],
    /// The glow is drawn into `a`, blurred across into `b`, and down back
    /// into `a`.
    a: wgpu::TextureView,
    b: wgpu::TextureView,
    /// Blurring `a` into `b`, and `b` into `a`.
    passes: [wgpu::BindGroup; 2],
}

impl Bloom {
    /// A bloom for a `size` frame (its textures are half that), in
    /// `format`, sampling with `sampler` (linear, clamped).
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        sampler: &wgpu::Sampler,
        size: (u32, u32),
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("blur.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("blur.wgsl").into()),
        });
        let layout = super::bind_layout(device, "blur bindings", 0);
        let pipeline = super::fullscreen_pipeline(device, &shader, &layout, format, "blur");
        let half = half_size(size);
        let a = super::target_texture(device, format, half, "glow");
        let b = super::target_texture(device, format, half, "glow blurred across");
        let texel = (1.0 / half.0 as f32, 1.0 / half.1 as f32);
        let steps = [[texel.0, 0.0], [0.0, texel.1]].map(|[x, y]| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("blur step"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bytes: Vec<u8> = [x, y, 0.0, 0.0]
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            queue.write_buffer(&buffer, 0, &bytes);
            buffer
        });
        let group = |step: &wgpu::Buffer, src: &wgpu::TextureView| {
            super::bind_group(device, &layout, step, &[src], sampler)
        };
        let passes = [group(&steps[0], &a), group(&steps[1], &b)];
        Bloom {
            pipeline,
            _steps: steps,
            a,
            b,
            passes,
        }
    }

    /// The texture to draw the glow into, and that holds the bloom once
    /// [`Self::blur`] has run.
    pub fn glow_view(&self) -> &wgpu::TextureView {
        &self.a
    }

    /// Blur the glow across, then down.
    pub fn blur(&self, encoder: &mut wgpu::CommandEncoder) {
        for (group, target) in self.passes.iter().zip([&self.b, &self.a]) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("blur"),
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
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// Half of `size`, at least 1 by 1.
fn half_size(size: (u32, u32)) -> (u32, u32) {
    ((size.0 / 2).max(1), (size.1 / 2).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glow_is_half_the_frame_and_never_empty() {
        assert_eq!(half_size((1920, 1080)), (960, 540));
        assert_eq!(half_size((1, 1)), (1, 1));
    }
}
