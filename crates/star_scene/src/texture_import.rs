//! How an image becomes a texture on 3D surfaces (meshes): what it shows
//! beyond its edges, whether it has mipmaps, how sharp it stays at a
//! slant, how big it may be and whether it is compressed for the GPU. Part of an image's settings; sprites take
//! their textures as they always did.

use serde::{Deserialize, Serialize};
use star_assets::{CompressionQuality, CompressionRequest};
use star_core::{EngineError, EngineResult};
use star_render::{MAX_ANISOTROPY, TextureFilter, TextureOptions, TextureWrap};

/// The anisotropic filtering values an image may ask for.
pub const ANISOTROPY_CHOICES: [u8; 5] = [1, 2, 4, 8, MAX_ANISOTROPY];

/// The largest sides an image may be limited to, in pixels.
pub const MAX_SIZE_CHOICES: [u32; 10] = [32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384];

/// How an image's textures on 3D surfaces are made and read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureImport {
    /// What the texture shows beyond its edges.
    pub wrap: TextureWrap,
    /// Whether smaller copies are made, so far surfaces do not shimmer.
    pub mipmaps: bool,
    /// How many samples it takes seen at a slant: one of
    /// [`ANISOTROPY_CHOICES`].
    pub anisotropy: u8,
    /// The longest a side may be, one of [`MAX_SIZE_CHOICES`]; `None`
    /// keeps every pixel.
    pub max_size: Option<u32>,
    /// How hard it is compressed for the GPU ahead of time; `None` keeps
    /// its pixels as they are.
    pub compression: Option<CompressionQuality>,
}

impl Default for TextureImport {
    /// Tiled, with mipmaps, one sample, every pixel kept, not compressed:
    /// what 3D surfaces usually want, and compressing takes time.
    fn default() -> Self {
        Self {
            wrap: TextureWrap::Repeat,
            mipmaps: true,
            anisotropy: 1,
            max_size: None,
            compression: None,
        }
    }
}

impl TextureImport {
    /// The options of a texture drawn with `filter` (which each mesh
    /// chooses) with these settings.
    #[must_use]
    pub const fn options(&self, filter: TextureFilter) -> TextureOptions {
        TextureOptions {
            filter,
            wrap: self.wrap,
            mipmaps: self.mipmaps,
            anisotropy: self.anisotropy,
            max_size: self.max_size,
        }
    }

    /// What its compressed textures are made with; `None` while it is not
    /// compressed.
    #[must_use]
    pub const fn compression_request(&self) -> Option<CompressionRequest> {
        match self.compression {
            Some(quality) => Some(CompressionRequest {
                max_size: self.max_size,
                mipmaps: self.mipmaps,
                quality,
            }),
            None => None,
        }
    }

    /// Checks that the anisotropy and the largest side are among their
    /// choices.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] naming the value that is not.
    pub fn validate(&self) -> EngineResult<()> {
        if !ANISOTROPY_CHOICES.contains(&self.anisotropy) {
            return Err(EngineError::Asset(format!(
                "the anisotropy must be one of {ANISOTROPY_CHOICES:?}, got {}",
                self.anisotropy
            )));
        }
        if let Some(size) = self.max_size
            && !MAX_SIZE_CHOICES.contains(&size)
        {
            return Err(EngineError::Asset(format!(
                "the largest side must be one of {MAX_SIZE_CHOICES:?}, got {size}"
            )));
        }
        Ok(())
    }
}

/// What a texture shows beyond its edges, as written in files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum WrapData {
    Clamp,
    #[default]
    Repeat,
    Mirror,
}

impl From<WrapData> for TextureWrap {
    fn from(data: WrapData) -> Self {
        match data {
            WrapData::Clamp => Self::Clamp,
            WrapData::Repeat => Self::Repeat,
            WrapData::Mirror => Self::Mirror,
        }
    }
}

impl From<TextureWrap> for WrapData {
    fn from(wrap: TextureWrap) -> Self {
        match wrap {
            TextureWrap::Clamp => Self::Clamp,
            TextureWrap::Repeat => Self::Repeat,
            TextureWrap::Mirror => Self::Mirror,
        }
    }
}

/// How hard a texture is compressed, as written in files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum CompressionData {
    Fast,
    Normal,
    High,
}

impl From<CompressionData> for CompressionQuality {
    fn from(data: CompressionData) -> Self {
        match data {
            CompressionData::Fast => Self::Fast,
            CompressionData::Normal => Self::Normal,
            CompressionData::High => Self::High,
        }
    }
}

impl From<CompressionQuality> for CompressionData {
    fn from(quality: CompressionQuality) -> Self {
        match quality {
            CompressionQuality::Fast => Self::Fast,
            CompressionQuality::Normal => Self::Normal,
            CompressionQuality::High => Self::High,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surfaces_tile_with_mipmaps_by_default() {
        let options = TextureImport::default().options(TextureFilter::Pixelated);

        assert_eq!(options.filter, TextureFilter::Pixelated);
        assert_eq!(options.wrap, TextureWrap::Repeat);
        assert!(options.mipmaps);
        assert_eq!((options.anisotropy, options.max_size), (1, None));
    }

    #[test]
    fn textures_are_not_compressed_by_default() {
        assert_eq!(TextureImport::default().compression_request(), None);
    }

    #[test]
    fn compressed_textures_keep_their_size_and_mipmaps() {
        let import = TextureImport {
            mipmaps: false,
            max_size: Some(256),
            compression: Some(CompressionQuality::High),
            ..TextureImport::default()
        };

        let request = CompressionRequest {
            max_size: Some(256),
            mipmaps: false,
            quality: CompressionQuality::High,
        };
        assert_eq!(import.compression_request(), Some(request));
    }

    #[test]
    fn only_the_choices_are_valid() {
        let with = |anisotropy, max_size| TextureImport {
            anisotropy,
            max_size,
            ..TextureImport::default()
        };

        assert!(with(8, Some(1024)).validate().is_ok());
        assert!(with(3, None).validate().is_err());
        assert!(with(1, Some(1000)).validate().is_err());
    }

    #[test]
    fn wraps_are_written_as_they_are_read() {
        for wrap in [TextureWrap::Clamp, TextureWrap::Repeat, TextureWrap::Mirror] {
            assert_eq!(TextureWrap::from(WrapData::from(wrap)), wrap);
        }
    }

    #[test]
    fn compressions_are_written_as_they_are_read() {
        let qualities = [
            CompressionQuality::Fast,
            CompressionQuality::Normal,
            CompressionQuality::High,
        ];
        for quality in qualities {
            let data = CompressionData::from(quality);
            assert_eq!(CompressionQuality::from(data), quality);
        }
    }
}
