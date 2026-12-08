//! Images stored on the GPU, ready to be drawn.

use std::collections::HashMap;

use star_core::{EngineError, EngineResult};
use wgpu::util::DeviceExt as _;

use crate::Image;
use crate::mipmaps::{Level, level_count};

/// How a texture is sampled when it is drawn bigger or smaller than its pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextureFilter {
    /// Blends neighboring pixels: soft results for painted art and photos.
    #[default]
    Smooth,
    /// Takes the nearest pixel: sharp, blocky edges for pixel art.
    Pixelated,
}

/// What a texture shows where its coordinates go beyond `0..1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextureWrap {
    /// The pixels of its edges, stretched: nothing of its other side
    /// bleeds in, as sprites cut from a sheet need.
    #[default]
    Clamp,
    /// The image again, tiled: floors and walls of bricks.
    Repeat,
    /// The image again, every other copy mirrored, so the seams match.
    Mirror,
}

/// The sharpest anisotropic filtering textures ask for: 16 samples.
pub const MAX_ANISOTROPY: u8 = 16;

/// How a texture is made from its image and read when it is drawn: what
/// the import settings of an image give its textures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureOptions {
    /// How its pixels are blended when drawn bigger or smaller.
    pub filter: TextureFilter,
    /// What it shows beyond its edges.
    pub wrap: TextureWrap,
    /// Whether smaller copies are made for when it is drawn small (far
    /// away, or at a slant), which keeps it from shimmering.
    pub mipmaps: bool,
    /// How many samples a smooth texture seen at a slant takes, from 1 to
    /// [`MAX_ANISOTROPY`]: more keeps floors sharp into the distance.
    /// Rounded down to a power of two; pixelated textures take one.
    pub anisotropy: u8,
    /// The longest a side may be, in pixels: bigger images are halved
    /// until they fit. `None` keeps every pixel.
    pub max_size: Option<u32>,
}

impl From<TextureFilter> for TextureOptions {
    /// Textures as sprites take them: edges clamped, every pixel kept,
    /// without mipmaps.
    fn from(filter: TextureFilter) -> Self {
        Self {
            filter,
            wrap: TextureWrap::Clamp,
            mipmaps: false,
            anisotropy: 1,
            max_size: None,
        }
    }
}

impl TextureOptions {
    /// The samples the GPU takes: a power of two from 1 to 16, only above
    /// 1 for smooth textures (the GPU blends them all).
    #[must_use]
    fn anisotropy_clamp(&self) -> u16 {
        if self.filter == TextureFilter::Pixelated {
            return 1;
        }
        let samples = self.anisotropy.clamp(1, MAX_ANISOTROPY);
        1 << (u8::BITS - 1 - samples.leading_zeros())
    }
}

/// Handle to a texture uploaded with [`Renderer::create_texture`](crate::Renderer::create_texture).
///
/// Only valid for the renderer that created it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureId(pub(crate) usize);

impl TextureId {
    /// The id of the `index`-th texture a renderer created. Ids normally come
    /// from the renderer; one it did not create is reported as an error when
    /// drawn, so this is meant for tests and tools that store ids.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        Self(index)
    }
}

/// A texture together with the way it is sampled, as the shaders bind it.
pub(crate) struct GpuTexture {
    pub(crate) bind_group: wgpu::BindGroup,
    /// Width and height in pixels.
    pub(crate) size: [u32; 2],
}

/// What every texture shares: how shaders see it, its samplers (one for
/// each way textures are read) and its format.
pub(crate) struct TextureBindings {
    layout: wgpu::BindGroupLayout,
    samplers: HashMap<TextureOptions, wgpu::Sampler>,
    format: wgpu::TextureFormat,
}

impl TextureBindings {
    /// Whether textures are kept in sRGB, which the GPU decodes to linear
    /// when it reads them.
    pub(crate) fn is_srgb(&self) -> bool {
        self.format.is_srgb()
    }

    /// Prepares textures for a target of `target_format`. Images hold sRGB
    /// values: sRGB targets get sRGB textures, which the GPU decodes to
    /// linear and encodes again; other targets get the values unchanged.
    pub(crate) fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        Self {
            layout: create_bind_group_layout(device),
            samplers: HashMap::new(),
            format: if target_format.is_srgb() {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            },
        }
    }

    /// Layout of the bind group of every texture: the texture, then its sampler.
    pub(crate) fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    /// Copies `image` to the GPU as `options` say: shrunk to their largest
    /// side, with its mipmaps.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Rendering`] if the GPU does not support images
    /// that big.
    pub(crate) fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &Image,
        options: TextureOptions,
    ) -> EngineResult<GpuTexture> {
        let full = Level {
            width: image.width(),
            height: image.height(),
            rgba: image.pixels().to_vec(),
        };
        let level = match options.max_size {
            Some(max_side) => full.shrunk_to(max_side),
            None => full,
        };
        ensure_fits(
            level.width,
            level.height,
            device.limits().max_texture_dimension_2d,
        )?;
        let levels = if options.mipmaps {
            level_count(level.width, level.height)
        } else {
            1
        };
        let mut rgba = level.rgba.clone();
        if options.mipmaps {
            for smaller in level.chain() {
                rgba.extend_from_slice(&smaller.rgba);
            }
        }
        let pixels = TextureData {
            width: level.width,
            height: level.height,
            levels,
            format: self.format,
            bytes: &rgba,
        };
        Ok(self.create(device, queue, &pixels, options))
    }

    /// Copies `pixels`, which fit the GPU, to a texture read as `options`
    /// say.
    pub(crate) fn create(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pixels: &TextureData<'_>,
        options: TextureOptions,
    ) -> GpuTexture {
        let sampler = self
            .samplers
            .entry(options)
            .or_insert_with(|| create_sampler(device, &options));
        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("texture"),
                size: wgpu::Extent3d {
                    width: pixels.width,
                    height: pixels.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: pixels.levels,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: pixels.format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            pixels.bytes,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("texture"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        GpuTexture {
            bind_group,
            size: [pixels.width, pixels.height],
        }
    }
}

/// What a texture is made of: its bytes in `format`, row by row, the
/// whole image first, then each of its `levels` after the first, half the
/// size of the one before.
pub(crate) struct TextureData<'a> {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) levels: u32,
    pub(crate) format: wgpu::TextureFormat,
    pub(crate) bytes: &'a [u8],
}

impl TextureBindings {
    /// A texture of one white pixel, which shows a color as it is.
    pub(crate) fn upload_white(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> GpuTexture {
        let white = TextureData {
            width: 1,
            height: 1,
            levels: 1,
            format: self.format,
            bytes: &[u8::MAX; 4],
        };
        self.create(device, queue, &white, TextureFilter::Pixelated.into())
    }
}

/// Checks that the GPU can hold an image of `width` by `height`, whose
/// sides may be at most `max_side` pixels.
pub(crate) fn ensure_fits(width: u32, height: u32, max_side: u32) -> EngineResult<()> {
    if width > max_side || height > max_side {
        return Err(EngineError::Rendering(format!(
            "this GPU supports textures of up to {max_side}x{max_side} pixels, got {width}x{height}"
        )));
    }
    Ok(())
}

fn create_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("texture"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// The sampler that reads textures as `options` say. Smooth textures
/// blend between their mipmaps too; pixelated ones take the nearest.
fn create_sampler(device: &wgpu::Device, options: &TextureOptions) -> wgpu::Sampler {
    let (filter, between_levels) = match options.filter {
        TextureFilter::Smooth => (wgpu::FilterMode::Linear, wgpu::MipmapFilterMode::Linear),
        TextureFilter::Pixelated => (wgpu::FilterMode::Nearest, wgpu::MipmapFilterMode::Nearest),
    };
    let address_mode = match options.wrap {
        TextureWrap::Clamp => wgpu::AddressMode::ClampToEdge,
        TextureWrap::Repeat => wgpu::AddressMode::Repeat,
        TextureWrap::Mirror => wgpu::AddressMode::MirrorRepeat,
    };
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("texture sampler"),
        address_mode_u: address_mode,
        address_mode_v: address_mode,
        mag_filter: filter,
        min_filter: filter,
        mipmap_filter: between_levels,
        anisotropy_clamp: options.anisotropy_clamp(),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_within_the_limit_fit() {
        assert!(ensure_fits(4, 2, 4).is_ok());
    }

    #[test]
    fn images_beyond_the_limit_are_rejected() {
        assert!(ensure_fits(1, 5, 4).is_err());
    }

    #[test]
    fn sprites_keep_their_textures_as_they_were() {
        let options = TextureOptions::from(TextureFilter::Pixelated);

        assert_eq!(options.wrap, TextureWrap::Clamp);
        assert!(!options.mipmaps);
        assert_eq!(options.max_size, None);
    }

    #[test]
    fn anisotropy_is_a_power_of_two_for_smooth_textures_only() {
        let smooth = |anisotropy| {
            TextureOptions {
                anisotropy,
                ..TextureFilter::Smooth.into()
            }
            .anisotropy_clamp()
        };
        let pixelated = TextureOptions {
            anisotropy: 8,
            ..TextureFilter::Pixelated.into()
        };

        assert_eq!([0, 1, 3, 8, 12, 200].map(smooth), [1, 1, 2, 8, 8, 16]);
        assert_eq!(pixelated.anisotropy_clamp(), 1);
    }
}
