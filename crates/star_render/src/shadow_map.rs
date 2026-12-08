//! The texture a light's shadow is drawn into, and how 3D draws read it.

use crate::depth::{DEPTH_FORMAT, FARTHEST_DEPTH};

/// The size of the map while no light casts a shadow: the 3D draws still
/// bind one, which they never read.
pub(crate) const NO_SHADOW_TEXELS: u32 = 1;

/// A square depth texture: how far from a light the nearest surface is,
/// seen from the light, texel by texel.
pub(crate) struct ShadowMap {
    texels: u32,
    view: wgpu::TextureView,
    /// Compares a depth with the map's, blending the four nearest texels,
    /// so the edges of shadows are not stairs.
    sampler: wgpu::Sampler,
}

impl ShadowMap {
    /// An empty map `texels` wide and high.
    pub(crate) fn new(device: &wgpu::Device, texels: u32) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow map"),
            size: wgpu::Extent3d {
                width: texels,
                height: texels,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow map"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            // Lit where the point is no deeper than what the light reaches.
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..wgpu::SamplerDescriptor::default()
        });
        Self {
            texels,
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            sampler,
        }
    }

    /// How many texels wide (and high) it is.
    pub(crate) const fn texels(&self) -> u32 {
        self.texels
    }

    /// The map, to draw into and to read.
    pub(crate) const fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    pub(crate) const fn sampler(&self) -> &wgpu::Sampler {
        &self.sampler
    }
}

/// How the lights' bind group holds the map: a depth texture and its
/// comparing sampler, after the lights' uniforms.
pub(crate) const MAP_ENTRIES: [wgpu::BindGroupLayoutEntry; 2] = [
    wgpu::BindGroupLayoutEntry {
        binding: MAP_BINDING,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    },
    wgpu::BindGroupLayoutEntry {
        binding: SAMPLER_BINDING,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
        count: None,
    },
];

/// Where `surface.wgsl` reads the map and its sampler, in the lights'
/// group.
pub(crate) const MAP_BINDING: u32 = 1;
pub(crate) const SAMPLER_BINDING: u32 = 2;

/// Starts drawing what casts a shadow into `map`, from scratch: nothing
/// casts one yet.
pub(crate) fn begin_shadow_pass<'encoder>(
    encoder: &'encoder mut wgpu::CommandEncoder,
    map: &ShadowMap,
) -> wgpu::RenderPass<'encoder> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("shadow pass"),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: map.view(),
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(FARTHEST_DEPTH),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    })
}
