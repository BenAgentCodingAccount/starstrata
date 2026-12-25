//! The atlas on the GPU: a 2D texture array with one layer per atlas page
//! ([`super::atlas::AtlasLayout`]), and the bind group that shows it to
//! `quad.wgsl` with the globals and the sampler.
//!
//! The array grows when the layout opens a page: a bigger texture is made
//! and the pages already there are copied across on the GPU, so nothing is
//! uploaded twice. It never shrinks.

use super::atlas::{Upload, ATLAS_SIZE, LEVELS};

/// The atlas texture and the bind group that uses it.
pub struct AtlasTexture {
    texture: wgpu::Texture,
    layers: u32,
    bind_group: wgpu::BindGroup,
}

/// What the bind group needs besides the texture.
pub struct AtlasBindings<'a> {
    /// The bind group layout of `quad.wgsl`.
    pub layout: &'a wgpu::BindGroupLayout,
    /// The globals uniform buffer (binding 0).
    pub globals: &'a wgpu::Buffer,
    /// The atlas sampler (binding 2).
    pub sampler: &'a wgpu::Sampler,
}

impl AtlasTexture {
    /// An atlas of `layers` pages (at least one).
    pub fn new(device: &wgpu::Device, bindings: &AtlasBindings<'_>, layers: u32) -> Self {
        let layers = layers.max(1);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas"),
            size: wgpu::Extent3d {
                width: ATLAS_SIZE,
                height: ATLAS_SIZE,
                depth_or_array_layers: layers,
            },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        // An array view even for one layer, as the shader expects.
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("quad bindings"),
            layout: bindings.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: bindings.globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(bindings.sampler),
                },
            ],
        });
        AtlasTexture {
            texture,
            layers,
            bind_group,
        }
    }

    /// The bind group to draw with.
    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    /// Make room for `layers` pages, keeping the pages already uploaded.
    pub fn ensure_layers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bindings: &AtlasBindings<'_>,
        layers: u32,
    ) {
        if layers <= self.layers {
            return;
        }
        let grown = AtlasTexture::new(device, bindings, layers);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("atlas grow"),
        });
        for level in 0..LEVELS {
            let at_level = |texture| wgpu::TexelCopyTextureInfo {
                mip_level: level,
                ..wgpu::Texture::as_image_copy(texture)
            };
            encoder.copy_texture_to_texture(
                at_level(&self.texture),
                at_level(&grown.texture),
                wgpu::Extent3d {
                    width: ATLAS_SIZE >> level,
                    height: ATLAS_SIZE >> level,
                    depth_or_array_layers: self.layers,
                },
            );
        }
        queue.submit(Some(encoder.finish()));
        *self = grown;
    }

    /// Copy `up` into its page. The page must exist ([`Self::ensure_layers`]).
    pub fn write(&self, queue: &wgpu::Queue, up: &Upload) {
        debug_assert!(up.page < self.layers, "page {} not allocated", up.page);
        for (level, rgba) in (0..).zip(&up.levels) {
            let (w, h) = (up.w >> level, up.h >> level);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: level,
                    origin: wgpu::Origin3d {
                        x: up.x >> level,
                        y: up.y >> level,
                        z: up.page,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
}
