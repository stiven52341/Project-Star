//! The settings of an image of the assets folder (decision 88, parts D and
//! B): how sprites made from it start, and the slices it is cut into. They
//! live in a file beside the image, named after it (`hero.png.image` for
//! `hero.png`). The filter, pixels per unit and anchor are starting
//! values: a sprite takes them when it is made or given the image, and is
//! its own afterwards. An image without the file starts sprites as the
//! engine always did, and has no slices.

use serde::{Deserialize, Serialize};
use star_assets::{AssetFolder, AssetPath};
use star_core::{EngineError, EngineResult};
use star_math::Vec2;
use star_render::{PixelRegion, Sprite, TextureFilter};

use crate::image_slices::ImageSlice;
use crate::scene_file::FilterData;
use crate::scene_outline::SpriteOutline;
use crate::texture_import::{CompressionData, TextureImport, WrapData};

/// The version of the layout this engine writes and reads.
const FORMAT_VERSION: u32 = 1;

/// What is added to an image's name to name its settings, with its dot.
pub const IMAGE_SETTINGS_EXTENSION: &str = ".image";

/// How sprites made from an image start, and its slices.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageSettings {
    /// How the image is sampled: smooth, or pixelated for pixel art.
    pub filter: TextureFilter,
    /// How many of the image's pixels make one world unit, which gives a
    /// new sprite its size; `None` leaves the size to whoever makes it.
    pub pixels_per_unit: Option<f32>,
    /// The point of the sprite placed at its node, from `(0, 0)` (its
    /// bottom-left corner) to `(1, 1)` (its top-right one).
    pub anchor: Vec2,
    /// Named rectangles of the image, each with a name of its own.
    pub slices: Vec<ImageSlice>,
    /// How its textures on 3D surfaces are made and read.
    pub texture: TextureImport,
}

impl Default for ImageSettings {
    /// Smooth, sized by whoever makes the sprite, anchored at its center,
    /// without slices.
    fn default() -> Self {
        Self {
            filter: TextureFilter::Smooth,
            pixels_per_unit: None,
            anchor: Sprite::CENTER,
            slices: Vec::new(),
            texture: TextureImport::default(),
        }
    }
}

impl ImageSettings {
    /// Where the settings of `image` are: beside it, named after it.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if the name made is not a valid asset
    /// path, which an image of the engine (`@square`) gives.
    pub fn path_of(image: &AssetPath) -> EngineResult<AssetPath> {
        AssetPath::new(&format!("{image}{IMAGE_SETTINGS_EXTENSION}"))
    }

    /// The settings of `image` in `folder`: those of its file, or the
    /// defaults if it has none.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if the file exists but cannot be
    /// read, or is not valid (see [`ImageSettings::from_text`]).
    pub fn read(folder: &AssetFolder, image: &AssetPath) -> EngineResult<Self> {
        if image.builtin_image().is_some() {
            return Ok(Self::default());
        }
        let path = Self::path_of(image)?;
        folder
            .read_text_if_present(&path)?
            .map_or(Ok(Self::default()), |text| {
                Self::from_text(&text)
                    .map_err(|error| EngineError::Asset(format!("\"{path}\": {error}")))
            })
    }

    /// Reads the text of a settings file.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if it is not valid TOML of this
    /// layout, or its values are not valid (see
    /// [`ImageSettings::validate`]).
    pub fn from_text(text: &str) -> EngineResult<Self> {
        let file: SettingsFile = toml::from_str(text)
            .map_err(|error| invalid(&format!("invalid image settings: {error}")))?;
        if file.format != FORMAT_VERSION {
            return Err(invalid(&format!(
                "the image settings have format {}, but this engine reads format {FORMAT_VERSION}",
                file.format
            )));
        }
        let settings = Self {
            filter: file.filter.into(),
            pixels_per_unit: file.pixels_per_unit,
            anchor: file.anchor.map_or(Sprite::CENTER, |[x, y]| Vec2::new(x, y)),
            slices: file.slices.into_iter().map(ImageSlice::from).collect(),
            texture: TextureImport {
                wrap: file.wrap.into(),
                mipmaps: file.mipmaps,
                anisotropy: file.anisotropy,
                max_size: file.max_size,
                compression: file.compression.map(Into::into),
            },
        };
        settings.validate()?;
        Ok(settings)
    }

    /// Writes the text of a settings file.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if its values are not valid (see
    /// [`ImageSettings::validate`]).
    pub fn to_text(&self) -> EngineResult<String> {
        self.validate()?;
        let file = SettingsFile {
            format: FORMAT_VERSION,
            filter: self.filter.into(),
            pixels_per_unit: self.pixels_per_unit,
            anchor: (self.anchor != Sprite::CENTER).then_some([self.anchor.x, self.anchor.y]),
            slices: self.slices.iter().map(SliceData::from).collect(),
            wrap: self.texture.wrap.into(),
            mipmaps: self.texture.mipmaps,
            anisotropy: self.texture.anisotropy,
            max_size: self.texture.max_size,
            compression: self.texture.compression.map(Into::into),
        };
        toml::to_string(&file)
            .map_err(|error| invalid(&format!("cannot write the image settings: {error}")))
    }

    /// The slice called `name`.
    #[must_use]
    pub fn slice(&self, name: &str) -> Option<&ImageSlice> {
        self.slices.iter().find(|slice| slice.name == name)
    }

    /// Checks that the pixels per unit, if given, are a number above zero,
    /// that the anchor is made of numbers, that every slice has a name of
    /// its own and some pixels, and that the texture's settings are among
    /// their choices.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] naming the first value that is not.
    pub fn validate(&self) -> EngineResult<()> {
        validate_slices(&self.slices)?;
        self.texture.validate()?;
        if self
            .pixels_per_unit
            .is_some_and(|pixels| !(pixels.is_finite() && pixels > 0.0))
        {
            return Err(invalid("the pixels per unit must be a number above zero"));
        }
        if !(self.anchor.x.is_finite() && self.anchor.y.is_finite()) {
            return Err(invalid("the anchor must be made of numbers"));
        }
        Ok(())
    }

    /// The size in world units of `pixels` (width, height) of the image,
    /// if the settings give pixels per unit.
    #[must_use]
    pub fn size_of(&self, pixels: [u32; 2]) -> Option<Vec2> {
        self.pixels_per_unit.map(|per_unit| {
            #[expect(
                clippy::cast_precision_loss,
                reason = "image sides fit the GPU's limits, far below 2^24, exact in f32"
            )]
            let [width, height] = pixels.map(|side| side as f32);
            Vec2::new(width / per_unit, height / per_unit)
        })
    }

    /// Gives `sprite` these settings: its filter and anchor, and, if they
    /// give pixels per unit, the size of the part of the image it shows
    /// (the slice it names, its region, or the whole image of
    /// `image_pixels`, width and height).
    pub fn apply_to(&self, sprite: &mut SpriteOutline, image_pixels: [u32; 2]) {
        sprite.filter = self.filter;
        sprite.anchor = self.anchor;
        let named = sprite
            .slice
            .as_deref()
            .and_then(|name| self.slice(name))
            .map(|slice| slice.region);
        let shown = named
            .or(sprite.region)
            .map_or(image_pixels, |region| [region.width, region.height]);
        if let Some(size) = self.size_of(shown) {
            sprite.size = size;
        }
    }
}

/// Checks that every slice of `slices` has a name of its own and some
/// pixels, as the settings of an image need.
///
/// # Errors
///
/// Returns [`EngineError::Asset`] naming the first slice that does not.
pub fn validate_slices(slices: &[ImageSlice]) -> EngineResult<()> {
    for (index, slice) in slices.iter().enumerate() {
        validate_slice(slice)?;
        if slices[..index].iter().any(|other| other.name == slice.name) {
            return Err(invalid(&format!(
                "two slices are called \"{}\"",
                slice.name
            )));
        }
    }
    Ok(())
}

fn validate_slice(slice: &ImageSlice) -> EngineResult<()> {
    if slice.name.trim().is_empty() {
        return Err(invalid("a slice has no name"));
    }
    if slice.region.width == 0 || slice.region.height == 0 {
        return Err(invalid(&format!(
            "the slice \"{}\" has no pixels",
            slice.name
        )));
    }
    Ok(())
}

fn invalid(reason: &str) -> EngineError {
    EngineError::Asset(reason.to_owned())
}

/// A whole settings file.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsFile {
    format: u32,
    #[serde(default)]
    filter: FilterData,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pixels_per_unit: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    anchor: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "is_repeat")]
    wrap: WrapData,
    #[serde(default = "mipmaps_on", skip_serializing_if = "is_on")]
    mipmaps: bool,
    #[serde(default = "one_sample", skip_serializing_if = "is_one_sample")]
    anisotropy: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    compression: Option<CompressionData>,
    #[serde(rename = "slice", default, skip_serializing_if = "Vec::is_empty")]
    slices: Vec<SliceData>,
}

// Left out of files while they have their defaults, which
// `TextureImport::default` gives.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes the field by reference"
)]
fn is_repeat(wrap: &WrapData) -> bool {
    *wrap == WrapData::Repeat
}

const fn mipmaps_on() -> bool {
    true
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes the field by reference"
)]
const fn is_on(mipmaps: &bool) -> bool {
    *mipmaps
}

const fn one_sample() -> u8 {
    1
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes the field by reference"
)]
const fn is_one_sample(anisotropy: &u8) -> bool {
    *anisotropy == 1
}

/// One `[[slice]]` table: its name and `region = [x, y, width, height]`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SliceData {
    name: String,
    region: [u32; 4],
}

impl From<SliceData> for ImageSlice {
    fn from(data: SliceData) -> Self {
        let [x, y, width, height] = data.region;
        Self::new(data.name, PixelRegion::new(x, y, width, height))
    }
}

impl From<&ImageSlice> for SliceData {
    fn from(slice: &ImageSlice) -> Self {
        let region = slice.region;
        Self {
            name: slice.name.clone(),
            region: [region.x, region.y, region.width, region.height],
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use star_assets::CompressionQuality;
    use star_render::{Color, SpriteSheet, TextureWrap};

    use super::*;

    const IMAGE: [u32; 2] = [64, 32];

    fn path(text: &str) -> AssetPath {
        AssetPath::new(text).unwrap()
    }

    fn pixel_art() -> ImageSettings {
        ImageSettings {
            filter: TextureFilter::Pixelated,
            pixels_per_unit: Some(32.0),
            anchor: Vec2::new(0.5, 0.0),
            slices: vec![
                ImageSlice::new("coin", PixelRegion::new(0, 0, 16, 16)),
                ImageSlice::new("gem", PixelRegion::new(16, 0, 16, 16)),
            ],
            texture: TextureImport {
                wrap: TextureWrap::Mirror,
                mipmaps: false,
                anisotropy: 4,
                max_size: Some(512),
                compression: Some(CompressionQuality::High),
            },
        }
    }

    fn sprite() -> SpriteOutline {
        SpriteOutline {
            texture: path("hero.png"),
            filter: TextureFilter::Smooth,
            size: Vec2::ONE,
            region: None,
            slice: None,
            anchor: Sprite::CENTER,
            color: Color::WHITE,
            layer: 0,
            sheet: SpriteSheet::SINGLE,
            frames: None,
            animation: None,
        }
    }

    /// An asset folder of its own, emptied first.
    fn folder(name: &str) -> (AssetFolder, PathBuf) {
        let root = std::env::temp_dir().join(format!("star_scene_image_settings_{name}"));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        (AssetFolder::new(&root), root)
    }

    #[test]
    fn settings_are_named_after_their_image() {
        assert_eq!(
            ImageSettings::path_of(&path("sprites/hero.png")).unwrap(),
            path("sprites/hero.png.image")
        );
    }

    #[test]
    fn settings_are_written_and_read_back() {
        let text = pixel_art().to_text().unwrap();

        assert!(text.contains("filter = \"pixelated\""), "{text}");
        assert!(text.contains("pixels_per_unit = 32.0"), "{text}");
        assert!(
            text.contains(
                "wrap = \"mirror\"\nmipmaps = false\nanisotropy = 4\nmax_size = 512\n\
                 compression = \"high\""
            ),
            "{text}"
        );
        assert!(
            text.contains("[[slice]]\nname = \"gem\"\nregion = [16, 0, 16, 16]"),
            "{text}"
        );
        assert_eq!(ImageSettings::from_text(&text).unwrap(), pixel_art());
    }

    #[test]
    fn textures_of_settings_without_their_values_take_the_defaults() {
        let settings = ImageSettings::from_text("format = 1").unwrap();

        assert_eq!(settings.texture, TextureImport::default());
        let written = ImageSettings::default().to_text().unwrap();
        assert!(!written.contains("wrap"), "{written}");
        assert!(!written.contains("mipmaps"), "{written}");
        assert!(!written.contains("compression"), "{written}");
        assert!(ImageSettings::from_text("format = 1\nanisotropy = 3").is_err());
        assert!(ImageSettings::from_text("format = 1\ncompression = \"best\"").is_err());
    }

    #[test]
    fn slices_are_found_by_name() {
        let settings = pixel_art();

        assert_eq!(
            settings.slice("gem").map(|slice| slice.region),
            Some(PixelRegion::new(16, 0, 16, 16))
        );
        assert_eq!(settings.slice("star"), None);
    }

    #[test]
    fn slices_need_a_name_of_their_own_and_pixels() {
        let slice =
            |name: &str, width: u32| ImageSlice::new(name, PixelRegion::new(0, 0, width, 4));
        let invalid = [
            vec![slice("coin", 4), slice("coin", 4)],
            vec![slice("  ", 4)],
            vec![slice("coin", 0)],
        ];
        for slices in invalid {
            let settings = ImageSettings {
                slices,
                ..ImageSettings::default()
            };
            assert!(validate_slices(&settings.slices).is_err());
            assert!(settings.validate().is_err(), "{settings:?}");
            assert!(settings.to_text().is_err());
        }
    }

    #[test]
    fn slices_with_names_of_their_own_and_pixels_are_valid() {
        let slices = [
            ImageSlice::new("coin", PixelRegion::new(0, 0, 4, 4)),
            ImageSlice::new("gem", PixelRegion::new(4, 0, 4, 4)),
        ];

        assert!(validate_slices(&slices).is_ok());
    }

    #[test]
    fn left_out_values_are_the_defaults() {
        let settings = ImageSettings::from_text("format = 1").unwrap();

        assert_eq!(settings, ImageSettings::default());
        assert_eq!(
            ImageSettings::default().to_text().unwrap().trim(),
            "format = 1\nfilter = \"smooth\""
        );
    }

    #[test]
    fn invalid_settings_are_explained() {
        let errors = [
            "format = 2",
            "format = 1\npixels_per_unit = 0.0",
            "format = 1\npixels_per_unit = -16.0",
            "format = 1\nfilter = \"blurry\"",
            "format = 1\nsize = 3",
            "format = 1\n[[slice]]\nname = \"coin\"\nregion = [0, 0, 0, 4]\n",
            "format = 1\n[[slice]]\nname = \"coin\"\n",
        ];
        for text in errors {
            assert!(ImageSettings::from_text(text).is_err(), "{text}");
        }
    }

    #[test]
    fn images_without_settings_have_the_defaults() {
        let (folder, _root) = folder("missing");

        let settings = ImageSettings::read(&folder, &path("hero.png")).unwrap();

        assert_eq!(settings, ImageSettings::default());
        let builtin = ImageSettings::read(&folder, &path("@square")).unwrap();
        assert_eq!(builtin, ImageSettings::default());
    }

    #[test]
    fn images_with_settings_are_read_from_beside_them() {
        let (folder, root) = folder("present");
        fs::create_dir_all(root.join("sprites")).unwrap();
        let text = pixel_art().to_text().unwrap();
        fs::write(root.join("sprites/hero.png.image"), text).unwrap();
        fs::write(root.join("broken.png.image"), "format = 1\nfilter = 3").unwrap();

        let read = ImageSettings::read(&folder, &path("sprites/hero.png")).unwrap();
        assert_eq!(read, pixel_art());
        let broken = ImageSettings::read(&folder, &path("broken.png")).unwrap_err();
        assert!(broken.to_string().contains("broken.png.image"), "{broken}");
    }

    #[test]
    fn pixels_per_unit_give_sizes() {
        assert_eq!(pixel_art().size_of(IMAGE), Some(Vec2::new(2.0, 1.0)));
        assert_eq!(ImageSettings::default().size_of(IMAGE), None);
    }

    #[test]
    fn sprites_take_the_settings_of_their_image() {
        let mut hero = sprite();

        pixel_art().apply_to(&mut hero, IMAGE);

        assert_eq!(hero.filter, TextureFilter::Pixelated);
        assert_eq!(hero.anchor, Vec2::new(0.5, 0.0));
        assert_eq!(hero.size, Vec2::new(2.0, 1.0));
    }

    #[test]
    fn sprites_of_a_region_are_sized_by_it() {
        let mut coin = sprite();
        coin.region = Some(PixelRegion::new(16, 0, 16, 16));

        pixel_art().apply_to(&mut coin, IMAGE);

        assert_eq!(coin.size, Vec2::new(0.5, 0.5));
    }

    #[test]
    fn sprites_of_a_slice_are_sized_by_it() {
        let mut gem = sprite();
        gem.region = Some(PixelRegion::new(0, 0, 64, 32));
        gem.slice = Some("gem".to_owned());

        pixel_art().apply_to(&mut gem, IMAGE);

        assert_eq!(gem.size, Vec2::new(0.5, 0.5));
    }

    #[test]
    fn sprites_keep_their_size_without_pixels_per_unit() {
        let mut hero = sprite();
        hero.size = Vec2::new(3.0, 2.0);

        ImageSettings::default().apply_to(&mut hero, IMAGE);

        assert_eq!(hero.size, Vec2::new(3.0, 2.0));
    }
}
