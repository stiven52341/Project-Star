//! Textures already compressed for the GPU (BC7, ASTC or ETC2): their blocks
//! are uploaded as they are. Each GPU reads only some of these formats, so
//! the renderer says which, and whoever loads the textures keeps the plain
//! image for GPUs that read none of them.

use star_core::compressed_image::BLOCK_SIDE;
use star_core::{BlockFormat, CompressedImage, EngineError, EngineResult};

use crate::texture::{GpuTexture, TextureBindings, TextureData, TextureOptions, ensure_fits};

/// Every GPU feature that lets it read a compressed format: the renderer
/// asks for those the GPU has.
const COMPRESSION_FEATURES: wgpu::Features = wgpu::Features::TEXTURE_COMPRESSION_BC
    .union(wgpu::Features::TEXTURE_COMPRESSION_ASTC)
    .union(wgpu::Features::TEXTURE_COMPRESSION_ETC2);

/// The compressed formats the renderer asks `adapter` for: every one it
/// reads, except BC on OpenGL. Mesa's OpenGL driver for Intel Haswell
/// (crocus, Mesa 25.2) crashes inside the driver when a BC7 texture is
/// uploaded, which no error can catch, while Vulkan reads the same blocks
/// on the same GPU; OpenGL is the fallback of old machines, so they take
/// ASTC, ETC2 or the plain image there.
#[must_use]
pub(crate) fn compression_features(adapter: &wgpu::Adapter) -> wgpu::Features {
    let mut wanted = COMPRESSION_FEATURES;
    if adapter.get_info().backend == wgpu::Backend::Gl {
        wanted.remove(wgpu::Features::TEXTURE_COMPRESSION_BC);
    }
    adapter.features() & wanted
}

/// The GPU feature that lets it read `format`.
const fn feature_of(format: BlockFormat) -> wgpu::Features {
    match format {
        BlockFormat::Bc7 => wgpu::Features::TEXTURE_COMPRESSION_BC,
        BlockFormat::Astc4x4 => wgpu::Features::TEXTURE_COMPRESSION_ASTC,
        BlockFormat::Etc2 => wgpu::Features::TEXTURE_COMPRESSION_ETC2,
    }
}

/// Whether a device with `features` reads `format`.
#[must_use]
pub(crate) const fn reads(features: wgpu::Features, format: BlockFormat) -> bool {
    features.contains(feature_of(format))
}

/// The formats a device with `features` reads, in [`BlockFormat::ALL`]'s
/// order.
#[must_use]
pub(crate) fn readable_formats(features: wgpu::Features) -> Vec<BlockFormat> {
    BlockFormat::ALL
        .into_iter()
        .filter(|&format| reads(features, format))
        .collect()
}

/// The GPU's name for `format`: decoded from sRGB to linear when read if
/// `srgb`, else read unchanged (as plain textures are on targets that are
/// not sRGB).
const fn gpu_format(format: BlockFormat, srgb: bool) -> wgpu::TextureFormat {
    match (format, srgb) {
        (BlockFormat::Bc7, true) => wgpu::TextureFormat::Bc7RgbaUnormSrgb,
        (BlockFormat::Bc7, false) => wgpu::TextureFormat::Bc7RgbaUnorm,
        (BlockFormat::Astc4x4, true) => wgpu::TextureFormat::Astc {
            block: wgpu::AstcBlock::B4x4,
            channel: wgpu::AstcChannel::UnormSrgb,
        },
        (BlockFormat::Astc4x4, false) => wgpu::TextureFormat::Astc {
            block: wgpu::AstcBlock::B4x4,
            channel: wgpu::AstcChannel::Unorm,
        },
        (BlockFormat::Etc2, true) => wgpu::TextureFormat::Etc2Rgba8UnormSrgb,
        (BlockFormat::Etc2, false) => wgpu::TextureFormat::Etc2Rgba8Unorm,
    }
}

/// Checks that GPUs can make a texture of `image`: both its sides a whole
/// number of blocks.
fn ensure_whole_blocks(image: &CompressedImage) -> EngineResult<()> {
    if !image.width().is_multiple_of(BLOCK_SIDE) || !image.height().is_multiple_of(BLOCK_SIDE) {
        return Err(EngineError::Rendering(format!(
            "compressed textures need sides that are multiples of {BLOCK_SIDE} pixels, got {}x{}",
            image.width(),
            image.height()
        )));
    }
    Ok(())
}

impl TextureBindings {
    /// Copies the blocks of `image` to the GPU, read as `options` say:
    /// with its mipmaps only if `options` asks for them. Its largest side
    /// was chosen when it was compressed, so `options.max_size` is not
    /// looked at.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Rendering`] if the GPU does not read its
    /// format, its sides are not multiples of 4 pixels, or it is too big
    /// for the GPU.
    pub(crate) fn upload_compressed(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &CompressedImage,
        options: TextureOptions,
    ) -> EngineResult<GpuTexture> {
        if !reads(device.features(), image.format()) {
            return Err(EngineError::Rendering(format!(
                "this GPU does not read {:?} textures",
                image.format()
            )));
        }
        ensure_whole_blocks(image)?;
        ensure_fits(
            image.width(),
            image.height(),
            device.limits().max_texture_dimension_2d,
        )?;
        let levels = if options.mipmaps {
            image.levels()
        } else {
            &image.levels()[..1]
        };
        let bytes = levels.concat();
        let data = TextureData {
            width: image.width(),
            height: image.height(),
            levels: u32::try_from(levels.len()).unwrap_or(1),
            format: gpu_format(image.format(), self.is_srgb()),
            bytes: &bytes,
        };
        Ok(self.create(device, queue, &data, options))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_format_needs_its_own_feature() {
        let only_bc = wgpu::Features::TEXTURE_COMPRESSION_BC;

        assert!(reads(only_bc, BlockFormat::Bc7));
        assert!(!reads(only_bc, BlockFormat::Astc4x4));
        assert_eq!(readable_formats(only_bc), [BlockFormat::Bc7]);
        assert_eq!(readable_formats(COMPRESSION_FEATURES), BlockFormat::ALL);
        assert_eq!(readable_formats(wgpu::Features::empty()), []);
    }

    #[test]
    fn formats_follow_the_target_color_space() {
        for format in BlockFormat::ALL {
            assert!(gpu_format(format, true).is_srgb());
            assert!(!gpu_format(format, false).is_srgb());
        }
    }

    #[test]
    fn sides_must_be_whole_blocks() {
        let blocks = |width: u32, height: u32| {
            let bytes = star_core::compressed_image::block_bytes(width, height).unwrap();
            CompressedImage::new(BlockFormat::Bc7, width, height, vec![vec![0; bytes]]).unwrap()
        };

        assert!(ensure_whole_blocks(&blocks(8, 4)).is_ok());
        assert!(ensure_whole_blocks(&blocks(6, 4)).is_err());
        assert!(ensure_whole_blocks(&blocks(4, 2)).is_err());
    }
}
