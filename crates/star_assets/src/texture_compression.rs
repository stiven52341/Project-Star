//! Compressing pictures for the GPU (BC7, ASTC and ETC2) and keeping them in
//! KTX2 files, through the `ctt` crate. Compressing is slow, so it is done
//! ahead of time; reading a kept file back is fast.

use ctt::encoders::Encoder;
use ctt::input::{InputOverrides, decode_container};
use ctt::{
    AlphaMode, ColorSpace, Container, ConvertSettings, Format, FormatDesc, ImageRef,
    Ktx2Supercompression, PipelineOutput, Quality, Surface, SurfaceRef, TargetFormat, TextureKind,
};
use star_core::{BlockFormat, CompressedImage, EngineError, EngineResult, Image};

/// Bytes of one uncompressed pixel: red, green, blue and alpha.
const BYTES_PER_PIXEL: u32 = 4;
/// How hard zstd packs a kept file: its usual level, quick to write and to
/// read, and already most of the saving.
const ZSTD_LEVEL: i32 = 3;

/// How long compressing may take for how close the result stays to the
/// picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CompressionQuality {
    /// Quickest, with the most visible blocks: for trying things out.
    Fast,
    /// Balanced: what most textures want.
    #[default]
    Normal,
    /// Slowest, closest to the picture: for textures seen up close.
    High,
}

/// Compresses `levels` for the GPU in `format`: `levels[0]` is the whole
/// picture and each next one its mipmap, half as wide and high (at least
/// one pixel each way), as the engine makes them.
///
/// # Errors
///
/// Returns [`EngineError::Asset`] if there are no levels, a level has the
/// wrong size, or the encoder fails.
pub fn compress_image(
    levels: &[Image],
    format: BlockFormat,
    quality: CompressionQuality,
) -> EngineResult<CompressedImage> {
    let whole = levels
        .first()
        .ok_or_else(|| EngineError::Asset("there is no picture to compress".to_owned()))?;
    check_level_sizes(levels, whole)?;
    let surfaces = levels.iter().map(surface_of).collect();
    let pixels = ImageRef {
        surfaces: vec![surfaces],
        kind: TextureKind::Texture2D,
        desc: FormatDesc {
            format: Format::R8G8B8A8_SRGB,
            color_space: ColorSpace::Srgb,
            alpha: AlphaMode::Straight,
        },
    };
    let settings = ConvertSettings {
        format: Some(TargetFormat::Compressed {
            format: ctt_format(format),
            encoder: Encoder::Auto,
        }),
        container: Container::Raw,
        quality: ctt_quality(quality),
        ..ConvertSettings::default()
    };
    match ctt::convert(pixels, settings).map_err(failed("cannot compress the picture"))? {
        PipelineOutput::Raw(compressed) => {
            to_compressed_image(compressed, format, whole.width(), whole.height())
        }
        PipelineOutput::Encoded(_) => Err(EngineError::Asset(
            "the encoder gave a file instead of the compressed picture".to_owned(),
        )),
    }
}

/// Writes `image` as a KTX2 file, its blocks packed with zstd, to keep it
/// beside a project or in an exported game. [`decode_compressed`] reads it
/// back as it was.
///
/// # Errors
///
/// Returns [`EngineError::Asset`] if the file cannot be written.
pub fn encode_compressed(image: &CompressedImage) -> EngineResult<Vec<u8>> {
    let surfaces = image
        .levels()
        .iter()
        .enumerate()
        .map(|(level, blocks)| {
            let (width, height) = image.level_size(level);
            SurfaceRef {
                data: blocks,
                width,
                height,
                depth: 1,
                stride: block_row_bytes(width),
                slice_stride: 0,
            }
        })
        .collect();
    let blocks = ImageRef {
        surfaces: vec![surfaces],
        kind: TextureKind::Texture2D,
        desc: FormatDesc {
            format: ctt_format(image.format()),
            color_space: ColorSpace::Srgb,
            alpha: AlphaMode::Straight,
        },
    };
    let settings = ConvertSettings {
        container: Container::Ktx2(Some(Ktx2Supercompression::Zstd { level: ZSTD_LEVEL })),
        ..ConvertSettings::default()
    };
    match ctt::convert(blocks, settings).map_err(failed("cannot write the KTX2 file"))? {
        PipelineOutput::Encoded(bytes) => Ok(bytes),
        PipelineOutput::Raw(_) => Err(EngineError::Asset(
            "the KTX2 writer gave a picture instead of a file".to_owned(),
        )),
    }
}

/// Reads a KTX2 file written by [`encode_compressed`].
///
/// # Errors
///
/// Returns [`EngineError::Asset`] if `bytes` is not a KTX2 file, or holds
/// something other than one picture in a format of [`BlockFormat`].
pub fn decode_compressed(bytes: &[u8]) -> EngineResult<CompressedImage> {
    let file = decode_container(bytes, InputOverrides::default())
        .map_err(failed("invalid KTX2 file"))?
        .ok_or_else(|| EngineError::Asset("the file is not a KTX2 file".to_owned()))?;
    let format = block_format_of(file.desc.format).ok_or_else(|| {
        EngineError::Asset(format!(
            "the KTX2 file holds {:?}, not BC7, ASTC 4x4 or ETC2 in sRGB",
            file.desc.format
        ))
    })?;
    let (width, height) = file
        .surfaces
        .first()
        .and_then(|levels| levels.first())
        .map(|whole| (whole.width, whole.height))
        .ok_or_else(|| EngineError::Asset("the KTX2 file holds no picture".to_owned()))?;
    to_compressed_image(file, format, width, height)
}

/// Checks that each level is half the size of the one before.
fn check_level_sizes(levels: &[Image], whole: &Image) -> EngineResult<()> {
    for (level, image) in levels.iter().enumerate() {
        let expected =
            star_core::compressed_image::level_size(whole.width(), whole.height(), level);
        if (image.width(), image.height()) != expected {
            return Err(EngineError::Asset(format!(
                "mipmap {level} of a {}x{} picture must be {}x{}, got {}x{}",
                whole.width(),
                whole.height(),
                expected.0,
                expected.1,
                image.width(),
                image.height()
            )));
        }
    }
    Ok(())
}

/// The pixels of `image`, as the encoder reads them.
fn surface_of(image: &Image) -> SurfaceRef<'_> {
    SurfaceRef {
        data: image.pixels(),
        width: image.width(),
        height: image.height(),
        depth: 1,
        stride: image.width() * BYTES_PER_PIXEL,
        slice_stride: 0,
    }
}

/// The levels of the one picture in `compressed`, with their rows packed.
fn to_compressed_image(
    compressed: ctt::Image,
    format: BlockFormat,
    width: u32,
    height: u32,
) -> EngineResult<CompressedImage> {
    let mut pictures = compressed.surfaces.into_iter();
    let (Some(levels), None) = (pictures.next(), pictures.next()) else {
        return Err(EngineError::Asset(
            "a compressed texture holds exactly one picture".to_owned(),
        ));
    };
    let levels = levels.into_iter().map(packed_blocks).collect();
    CompressedImage::new(format, width, height, levels)
}

/// The blocks of `surface`, without any padding after its rows.
fn packed_blocks(surface: Surface) -> Vec<u8> {
    let row = block_row_bytes(surface.width) as usize;
    let stride = surface.stride as usize;
    if stride == row {
        return surface.data;
    }
    surface
        .data
        .chunks(stride)
        .flat_map(|blocks| blocks.get(..row).unwrap_or(blocks))
        .copied()
        .collect()
}

/// Bytes of one row of blocks across `width` pixels.
fn block_row_bytes(width: u32) -> u32 {
    let block_bytes = u32::try_from(star_core::compressed_image::BLOCK_BYTES).unwrap_or(u32::MAX);
    width
        .div_ceil(star_core::compressed_image::BLOCK_SIDE)
        .saturating_mul(block_bytes)
}

/// The encoder's name for `format`.
const fn ctt_format(format: BlockFormat) -> Format {
    match format {
        BlockFormat::Bc7 => Format::BC7_SRGB_BLOCK,
        BlockFormat::Astc4x4 => Format::ASTC_4x4_SRGB_BLOCK,
        BlockFormat::Etc2 => Format::ETC2_R8G8B8A8_SRGB_BLOCK,
    }
}

/// The format the encoder names `format`, if it is one of ours.
fn block_format_of(format: Format) -> Option<BlockFormat> {
    BlockFormat::ALL
        .into_iter()
        .find(|&ours| ctt_format(ours) == format)
}

/// The encoder's effort for `quality`.
const fn ctt_quality(quality: CompressionQuality) -> Quality {
    match quality {
        CompressionQuality::Fast => Quality::Fast,
        CompressionQuality::Normal => Quality::Basic,
        CompressionQuality::High => Quality::Slow,
    }
}

/// Turns an encoder error into an asset error that starts with `context`.
fn failed(context: &'static str) -> impl Fn(ctt::Error) -> EngineError {
    move |error| EngineError::Asset(format!("{context}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use star_core::compressed_image::{block_bytes, full_level_count, level_size};

    /// A `width` x `height` color ramp with its mipmaps (each level a ramp
    /// of its own size, which is all the encoder needs).
    fn ramp_levels(width: u32, height: u32) -> Vec<Image> {
        (0..full_level_count(width, height))
            .map(|level| {
                let (level_width, level_height) = level_size(width, height, level);
                ramp(level_width, level_height)
            })
            .collect()
    }

    fn ramp(width: u32, height: u32) -> Image {
        let shade = |at: u32, side: u32| u8::try_from(at * 255 / side).unwrap();
        let pixels = (0..height)
            .flat_map(|y| {
                (0..width).flat_map(move |x| [shade(x, width), shade(y, height), 128, 255])
            })
            .collect();
        Image::from_rgba8(width, height, pixels).unwrap()
    }

    #[test]
    fn every_format_compresses_every_level() {
        let levels = ramp_levels(20, 12);

        for format in BlockFormat::ALL {
            let compressed = compress_image(&levels, format, CompressionQuality::Fast).unwrap();

            assert_eq!(compressed.format(), format);
            assert_eq!((compressed.width(), compressed.height()), (20, 12));
            assert_eq!(compressed.levels().len(), levels.len());
            for (level, blocks) in compressed.levels().iter().enumerate() {
                let (width, height) = compressed.level_size(level);
                assert_eq!(Some(blocks.len()), block_bytes(width, height));
            }
        }
    }

    #[test]
    fn a_picture_without_mipmaps_is_one_level() {
        let compressed =
            compress_image(&[ramp(8, 8)], BlockFormat::Bc7, CompressionQuality::Normal).unwrap();

        assert_eq!(compressed.levels().len(), 1);
    }

    #[test]
    fn kept_files_read_back_as_they_were_written() {
        let levels = ramp_levels(16, 8);

        for format in BlockFormat::ALL {
            let compressed = compress_image(&levels, format, CompressionQuality::Fast).unwrap();

            let file = encode_compressed(&compressed).unwrap();

            assert_eq!(decode_compressed(&file).unwrap(), compressed);
        }
    }

    #[test]
    fn levels_of_the_wrong_size_are_rejected() {
        let levels = [ramp(8, 8), ramp(3, 4)];

        let error = compress_image(&levels, BlockFormat::Bc7, CompressionQuality::Fast);

        assert!(error.is_err());
        assert!(compress_image(&[], BlockFormat::Bc7, CompressionQuality::Fast).is_err());
    }

    #[test]
    fn files_that_are_not_ktx2_are_rejected() {
        assert!(decode_compressed(b"not a texture").is_err());
    }
}
