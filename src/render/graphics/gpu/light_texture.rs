// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! The light atlas on the GPU ([`super::light_field::LightAtlas`]): two 2D
//! textures `quad.wgsl` reads texel by texel (bind group 1), the light and
//! the air laid out alike, grown when a frame's atlas is bigger and
//! uploaded only when either changed.

use std::sync::Arc;

use super::light_field::LightAtlas;

/// The light texture and the bind group that shows it to the shader.
pub struct LightTexture {
    texture: wgpu::Texture,
    air: wgpu::Texture,
    size: (u32, u32),
    bind_group: wgpu::BindGroup,
    /// The atlas last uploaded, so an unchanged frame uploads nothing.
    uploaded: Arc<LightAtlas>,
}

impl LightTexture {
    /// The bind group layout: binding 0 the light texture, binding 1 the
    /// air, both read whole texels (no filtering; the shader blends).
    pub fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        let texels = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("light bindings"),
            entries: &[texels(0), texels(1)],
        })
    }

    /// Textures of `size` texels (at least 1 by 1), all dark and still.
    pub fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, size: (u32, u32)) -> Self {
        let size = (size.0.max(1), size.1.max(1));
        let texture = texels(device, "light", size);
        let air = texels(device, "air", size);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let air_view = air.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("light bindings"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&air_view),
                },
            ],
        });
        LightTexture {
            texture,
            air,
            size,
            bind_group,
            uploaded: Arc::default(),
        }
    }

    /// The bind group to draw with.
    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    /// Show `atlas` to the shader: grow the textures if they are too
    /// small, and upload the atlas unless it is the one already there.
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        atlas: &Arc<LightAtlas>,
    ) {
        if atlas.texels.is_empty() || Arc::ptr_eq(atlas, &self.uploaded) {
            return;
        }
        if *atlas == self.uploaded {
            // Known at once in the next frame.
            self.uploaded = Arc::clone(atlas);
            return;
        }
        if atlas.width > self.size.0 || atlas.height > self.size.1 {
            let grown = (atlas.width.max(self.size.0), atlas.height.max(self.size.1));
            *self = LightTexture::new(device, layout, grown);
        }
        upload(queue, &self.texture, atlas, &atlas.texels);
        upload(queue, &self.air, atlas, &atlas.air);
        self.uploaded = Arc::clone(atlas);
    }
}

/// An RGBA8 texture of `size` the shader reads and the queue writes.
fn texels(device: &wgpu::Device, label: &str, size: (u32, u32)) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// Write `data` (laid out as `atlas`) into `texture`'s corner.
fn upload(queue: &wgpu::Queue, texture: &wgpu::Texture, atlas: &LightAtlas, data: &[[u8; 4]]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        data.as_flattened(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(atlas.width * 4),
            rows_per_image: Some(atlas.height),
        },
        wgpu::Extent3d {
            width: atlas.width,
            height: atlas.height,
            depth_or_array_layers: 1,
        },
    )
}
