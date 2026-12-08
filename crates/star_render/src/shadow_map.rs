//! The textures shadows are drawn into, and how 3D draws read them.

use crate::depth::{DEPTH_FORMAT, FARTHEST_DEPTH};
use crate::shadow::{CUBE_FACES, FrameShadows};

/// The size of a map no light casts a shadow into: the 3D draws still bind
/// one, which they never read.
const UNUSED: (u32, u32) = (1, 1);

/// Square depth textures, in layers: how far from a light the nearest
/// surface is, seen from the light, texel by texel.
pub(crate) struct ShadowMap {
    /// How many texels wide each layer is, and how many layers there are.
    size: (u32, u32),
    /// Every layer, to read.
    view: wgpu::TextureView,
    /// Each layer, to draw into.
    layers: Vec<wgpu::TextureView>,
}

impl ShadowMap {
    /// An empty map of `layers` layers, `texels` wide and high.
    fn new(device: &wgpu::Device, (texels, layers): (u32, u32)) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow map"),
            size: wgpu::Extent3d {
                width: texels,
                height: texels,
                depth_or_array_layers: allocated_layers(layers),
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..wgpu::TextureViewDescriptor::default()
        });
        let layer_views = (0..layers)
            .map(|layer| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..wgpu::TextureViewDescriptor::default()
                })
            })
            .collect();
        Self {
            size: (texels, layers),
            view,
            layers: layer_views,
        }
    }

    /// Remakes the map with `size` (texels wide, layers), if it does not
    /// have it already; whether it was remade.
    fn resize(&mut self, device: &wgpu::Device, size: (u32, u32)) -> bool {
        if self.size == size {
            return false;
        }
        *self = Self::new(device, size);
        true
    }

    /// Every layer, to read.
    pub(crate) const fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// The layer in position `layer`, to draw into.
    pub(crate) fn layer(&self, layer: usize) -> Option<&wgpu::TextureView> {
        self.layers.get(layer)
    }
}

/// How many layers a texture of `layers` is made with. OpenGL has no
/// layered views of a texture of its own: wgpu guesses there what a
/// texture is from its layers, taking one for a plain texture, six for a
/// cube and more in sixes for an array of cubes. The maps are read as
/// arrays, so they never get those counts: the layer added is never drawn
/// nor read. Without it the shaders read nothing from the maps there, and
/// everything is in shadow.
const fn allocated_layers(layers: u32) -> u32 {
    if layers < 2 || layers.is_multiple_of(CUBE_FACES_U32) {
        layers + 1
    } else {
        layers
    }
}

/// [`CUBE_FACES`] as the type of a texture's layers.
#[allow(clippy::cast_possible_truncation)]
const CUBE_FACES_U32: u32 = CUBE_FACES as u32;

/// The maps of a frame's shadows, and how they are read.
pub(crate) struct ShadowMaps {
    /// The sun's: one layer.
    pub(crate) sun: ShadowMap,
    /// The spots': one layer each.
    pub(crate) spots: ShadowMap,
    /// The point lights': six layers each, the faces of a cube.
    pub(crate) points: ShadowMap,
    /// Compares a depth with the maps', blending the four nearest texels,
    /// so the edges of shadows are not stairs.
    sampler: wgpu::Sampler,
}

impl ShadowMaps {
    /// Maps for no shadow.
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow maps"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            // Lit where the point is no deeper than what the light reaches.
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..wgpu::SamplerDescriptor::default()
        });
        Self {
            sun: ShadowMap::new(device, UNUSED),
            spots: ShadowMap::new(device, UNUSED),
            points: ShadowMap::new(device, UNUSED),
            sampler,
        }
    }

    /// Makes the maps the size `shadows` need, if they are not already;
    /// whether any was remade.
    pub(crate) fn fit(&mut self, device: &wgpu::Device, shadows: &FrameShadows) -> bool {
        let sun = shadows.sun.map_or(UNUSED, |sun| (sun.texels, 1));
        let spots = layers(shadows.spot_texels, shadows.spots().count());
        let points = layers(shadows.point_texels, shadows.points().count() * CUBE_FACES);
        let sun_remade = self.sun.resize(device, sun);
        let spots_remade = self.spots.resize(device, spots);
        self.points.resize(device, points) || sun_remade || spots_remade
    }

    pub(crate) const fn sampler(&self) -> &wgpu::Sampler {
        &self.sampler
    }
}

/// The size of a map of `count` layers `texels` wide: unused if empty.
fn layers(texels: u32, count: usize) -> (u32, u32) {
    match u32::try_from(count) {
        Ok(0) | Err(_) => UNUSED,
        Ok(count) => (texels, count),
    }
}

/// Where `surface.wgsl` reads the maps and their sampler, in the lights'
/// group.
pub(crate) const SUN_MAP_BINDING: u32 = 1;
pub(crate) const SAMPLER_BINDING: u32 = 2;
pub(crate) const SPOT_MAPS_BINDING: u32 = 3;
pub(crate) const POINT_MAPS_BINDING: u32 = 5;

const fn map_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    }
}

/// How the lights' bind group holds the maps: depth textures in layers and
/// their comparing sampler, after the lights' uniforms.
pub(crate) const MAP_ENTRIES: [wgpu::BindGroupLayoutEntry; 4] = [
    map_entry(SUN_MAP_BINDING),
    wgpu::BindGroupLayoutEntry {
        binding: SAMPLER_BINDING,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
        count: None,
    },
    map_entry(SPOT_MAPS_BINDING),
    map_entry(POINT_MAPS_BINDING),
];

/// Starts drawing what casts a shadow into the map `layer`, from scratch:
/// nothing casts one yet.
pub(crate) fn begin_shadow_pass<'encoder>(
    encoder: &'encoder mut wgpu::CommandEncoder,
    layer: &wgpu::TextureView,
) -> wgpu::RenderPass<'encoder> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("shadow pass"),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: layer,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(FARTHEST_DEPTH),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_are_never_taken_for_plain_textures_or_cubes() {
        assert_eq!(allocated_layers(1), 2, "a plain texture");
        assert_eq!(allocated_layers(6), 7, "a cube");
        assert_eq!(allocated_layers(12), 13, "two cubes");
        for layers in [2, 3, 4] {
            assert_eq!(allocated_layers(layers), layers);
        }
    }
}
