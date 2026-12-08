//! Pictures already compressed for the GPU: blocks of pixels the GPU reads
//! as they are, so a texture takes a quarter of the memory of its pixels
//! (or less) and uploads faster. Compressing is slow, so it is done once,
//! ahead of time, and kept.

use crate::{EngineError, EngineResult};

/// Pixels of a block, each way: every format here packs 4 by 4 pixels.
pub const BLOCK_SIDE: u32 = 4;
/// Bytes of one block: every format here packs a block in 16 bytes.
pub const BLOCK_BYTES: usize = 16;

/// How a picture is compressed for the GPU. Every format keeps color in
/// sRGB space, with alpha, as image files store them, and packs 4 by 4
/// pixels in 16 bytes (one byte per pixel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockFormat {
    /// BC7: what desktop GPUs read (Windows, macOS, Linux and consoles).
    Bc7,
    /// ASTC with 4 by 4 blocks: what modern mobile GPUs read (Android,
    /// iOS and Apple silicon).
    Astc4x4,
    /// ETC2 with alpha: what every OpenGL ES 3 GPU reads, the fallback of
    /// older Android phones.
    Etc2,
}

impl BlockFormat {
    /// Every format, in the order above.
    pub const ALL: [Self; 3] = [Self::Bc7, Self::Astc4x4, Self::Etc2];
}

/// A picture compressed for the GPU, with its mipmaps: `levels[0]` is the
/// whole picture, and each next level is half as wide and high, at least
/// one pixel each way. Each level holds its blocks row by row from the
/// top-left corner; blocks past the right or bottom side are padded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompressedImage {
    format: BlockFormat,
    width: u32,
    height: u32,
    levels: Vec<Vec<u8>>,
}

impl CompressedImage {
    /// Creates a compressed picture of `width` x `height` pixels in
    /// `format` from the blocks of its levels.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if the picture is empty, has no
    /// levels or more than its sides allow, or a level does not hold
    /// exactly the blocks of its size.
    pub fn new(
        format: BlockFormat,
        width: u32,
        height: u32,
        levels: Vec<Vec<u8>>,
    ) -> EngineResult<Self> {
        if width == 0 || height == 0 {
            return Err(EngineError::Asset(format!(
                "compressed images need at least one pixel, got {width}x{height}"
            )));
        }
        if levels.is_empty() || levels.len() > full_level_count(width, height) {
            return Err(EngineError::Asset(format!(
                "a {width}x{height} compressed image has from 1 to {} levels, got {}",
                full_level_count(width, height),
                levels.len()
            )));
        }
        for (level, blocks) in levels.iter().enumerate() {
            let (level_width, level_height) = level_size(width, height, level);
            let expected = block_bytes(level_width, level_height);
            if Some(blocks.len()) != expected {
                return Err(EngineError::Asset(format!(
                    "level {level} of a {width}x{height} compressed image needs {} bytes, got {}",
                    expected.map_or_else(|| "too many".to_owned(), |bytes| bytes.to_string()),
                    blocks.len()
                )));
            }
        }
        Ok(Self {
            format,
            width,
            height,
            levels,
        })
    }

    /// How the blocks are compressed.
    #[must_use]
    pub const fn format(&self) -> BlockFormat {
        self.format
    }

    /// Width of the whole picture, in pixels.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Height of the whole picture, in pixels.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// The blocks of every level, from the whole picture down.
    #[must_use]
    pub fn levels(&self) -> &[Vec<u8>] {
        &self.levels
    }

    /// Width and height in pixels of `level` (0 is the whole picture).
    #[must_use]
    pub fn level_size(&self, level: usize) -> (u32, u32) {
        level_size(self.width, self.height, level)
    }
}

/// How many levels a picture of `width` by `height` has with all its
/// mipmaps, down to one pixel.
#[must_use]
pub fn full_level_count(width: u32, height: u32) -> usize {
    let longest = width.max(height).max(1);
    (u32::BITS - longest.leading_zeros()) as usize
}

/// Width and height of `level` of a `width` by `height` picture: halved
/// once per level, at least one pixel each way.
#[must_use]
pub fn level_size(width: u32, height: u32, level: usize) -> (u32, u32) {
    let halve = |side: u32| {
        u32::try_from(level)
            .ok()
            .and_then(|shift| side.checked_shr(shift))
            .unwrap_or(0)
            .max(1)
    };
    (halve(width), halve(height))
}

/// Bytes of the blocks that cover `width` by `height` pixels, if they fit
/// in memory.
#[must_use]
pub fn block_bytes(width: u32, height: u32) -> Option<usize> {
    let across = usize::try_from(width.div_ceil(BLOCK_SIDE)).ok()?;
    let down = usize::try_from(height.div_ceil(BLOCK_SIDE)).ok()?;
    across.checked_mul(down)?.checked_mul(BLOCK_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_halve_down_to_one_pixel() {
        assert_eq!(full_level_count(256, 64), 9);
        assert_eq!(full_level_count(1, 1), 1);
        assert_eq!(level_size(256, 64, 0), (256, 64));
        assert_eq!(level_size(256, 64, 7), (2, 1));
        assert_eq!(level_size(256, 64, 40), (1, 1));
    }

    #[test]
    fn blocks_cover_partial_edges() {
        assert_eq!(block_bytes(4, 4), Some(16));
        assert_eq!(block_bytes(5, 1), Some(32));
        assert_eq!(block_bytes(1, 1), Some(16));
    }

    #[test]
    fn images_keep_their_levels() {
        let levels = vec![vec![0; 64], vec![0; 16], vec![0; 16], vec![0; 16]];

        let image = CompressedImage::new(BlockFormat::Bc7, 8, 8, levels.clone()).unwrap();

        assert_eq!(image.format(), BlockFormat::Bc7);
        assert_eq!((image.width(), image.height()), (8, 8));
        assert_eq!(image.levels(), levels);
        assert_eq!(image.level_size(1), (4, 4));
    }

    #[test]
    fn levels_must_match_their_size() {
        let wrong_size = vec![vec![0; 48]];
        let too_many = vec![vec![0; 16], vec![0; 16]];

        assert!(CompressedImage::new(BlockFormat::Etc2, 8, 8, wrong_size).is_err());
        assert!(CompressedImage::new(BlockFormat::Etc2, 1, 1, too_many).is_err());
        assert!(CompressedImage::new(BlockFormat::Etc2, 8, 8, Vec::new()).is_err());
        assert!(CompressedImage::new(BlockFormat::Etc2, 0, 8, vec![Vec::new()]).is_err());
    }
}
