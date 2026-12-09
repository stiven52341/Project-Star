//! The textures of a project compressed for the GPU ahead of time, kept
//! as KTX2 files in a folder of their own (not one of the assets): one
//! file per image and [`BlockFormat`], and a stamp saying what they were
//! made from, so they are made again only when the image or its settings
//! change.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use star_core::compressed_image::BLOCK_SIDE;
use star_core::{BlockFormat, CompressedImage, EngineError, EngineResult, Image};

use crate::texture_compression::{
    CompressionQuality, compress_image, decode_compressed, encode_compressed,
};
use crate::{AssetFolder, AssetPath, ImageFormat};

/// Where a project keeps its compressed textures, from its own folder.
pub const TEXTURE_CACHE_FOLDER: &str = "cache/textures";
/// What a compressed texture's file name ends with.
const KTX2_EXTENSION: &str = "ktx2";
/// What a stamp's file name ends with.
const STAMP_EXTENSION: &str = "stamp";
/// Changed when the way textures are compressed changes, so every kept
/// texture is made again.
const CACHE_VERSION: u64 = 1;
/// The FNV-1a hash's starting value and multiplier (64 bits): a hash that
/// stays the same between builds and Rust versions, unlike the standard
/// library's.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// What an image's compressed textures are made with: the settings that
/// change them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CompressionRequest {
    /// The longest a side may be; `None` keeps every pixel.
    pub max_size: Option<u32>,
    /// Whether its mipmaps are compressed too.
    pub mipmaps: bool,
    /// How long compressing may take for how close it stays to the image.
    pub quality: CompressionQuality,
}

/// The folder of a project's compressed textures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureCache {
    root: PathBuf,
}

impl TextureCache {
    /// The compressed textures kept in `root`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The compressed textures of the project in the folder `project`.
    #[must_use]
    pub fn of_project(project: &Path) -> Self {
        Self::new(project.join(TEXTURE_CACHE_FOLDER))
    }

    /// The compressed textures of the project whose assets are `assets`:
    /// beside its folder, as a project keeps them (`cache/textures` next
    /// to `assets`); `None` for assets packaged with a game.
    #[must_use]
    pub fn beside_assets(assets: &AssetFolder) -> Option<Self> {
        let project = assets.root()?.parent()?;
        Some(Self::of_project(project))
    }

    /// The folder the textures are kept in.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The file of `image` compressed in `format`.
    #[must_use]
    pub fn file_of(&self, image: &AssetPath, format: BlockFormat) -> PathBuf {
        self.beside(image, &format!("{}.{KTX2_EXTENSION}", format_name(format)))
    }

    /// Whether the kept textures of `image`, whose file holds `source`,
    /// were made from it with `request`.
    #[must_use]
    pub fn is_current(
        &self,
        image: &AssetPath,
        source: &[u8],
        request: CompressionRequest,
    ) -> bool {
        fs::read_to_string(self.stamp_of(image))
            .is_ok_and(|stamp| stamp.trim() == stamp_text(source, request))
    }

    /// The kept texture of `image`, whose file holds `source`, in the
    /// first of `formats` (those the GPU reads, the one it prefers first);
    /// `None` if they were not made from it with `request` (not yet, or
    /// before it changed) or none of `formats` is kept, so the plain image
    /// is used meanwhile.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if the kept file cannot be read or is
    /// not a valid KTX2 file.
    pub fn read(
        &self,
        image: &AssetPath,
        source: &[u8],
        request: CompressionRequest,
        formats: &[BlockFormat],
    ) -> EngineResult<Option<CompressedImage>> {
        if !self.is_current(image, source, request) {
            return Ok(None);
        }
        let Some(file) = formats
            .iter()
            .map(|&format| self.file_of(image, format))
            .find(|file| file.is_file())
        else {
            return Ok(None);
        };
        let bytes = fs::read(&file).map_err(|error| {
            EngineError::Asset(format!("cannot read \"{}\": {error}", file.display()))
        })?;
        decode_compressed(&bytes).map(Some)
    }

    /// Compresses `image` of `assets` with `request` in every format and
    /// keeps the files, unless the kept ones are current. Slow: run it
    /// away from anything that must keep drawing.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if the image cannot be read or
    /// decoded, its sides (once shrunk to the largest allowed) are not
    /// multiples of 4 pixels, it cannot be compressed, or the files cannot
    /// be written.
    pub fn make(
        &self,
        assets: &AssetFolder,
        image: &AssetPath,
        request: CompressionRequest,
    ) -> EngineResult<()> {
        let source = assets.read(image)?;
        if self.is_current(image, &source, request) {
            return Ok(());
        }
        let pixels = ImageFormat::of(image)?
            .decode(&source)
            .map_err(|error| EngineError::Asset(format!("\"{image}\": {error}")))?;
        let levels = pixels.texture_levels(request.max_size, request.mipmaps);
        check_compressible(image, &levels)?;
        // The old stamp goes first, so files left half made are never
        // taken as current.
        self.forget(image)?;
        for format in BlockFormat::ALL {
            let compressed = compress_image(&levels, format, request.quality)?;
            write_file(
                &self.file_of(image, format),
                &encode_compressed(&compressed)?,
            )?;
        }
        write_file(
            &self.stamp_of(image),
            stamp_text(&source, request).as_bytes(),
        )
    }

    /// Deletes the kept textures of `image`, if there are any: when it no
    /// longer asks for compression, or is deleted.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if a file is there but cannot be
    /// deleted.
    pub fn forget(&self, image: &AssetPath) -> EngineResult<()> {
        let files = BlockFormat::ALL
            .map(|format| self.file_of(image, format))
            .into_iter()
            .chain([self.stamp_of(image)]);
        for file in files {
            match fs::remove_file(&file) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    return Err(EngineError::Asset(format!(
                        "cannot delete \"{}\": {error}",
                        file.display()
                    )));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Deletes the kept textures of every image but those of `kept`: of
    /// images deleted, renamed or no longer compressed. Files it did not
    /// write are left where they are.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Asset`] if the folder cannot be listed or a
    /// file cannot be deleted.
    pub fn forget_all_but(&self, kept: &HashSet<AssetPath>) -> EngineResult<()> {
        if !self.root.is_dir() {
            return Ok(());
        }
        for file in files_inside(&self.root)? {
            let image = file.strip_prefix(&self.root).ok().and_then(image_of);
            if image.is_some_and(|image| !kept.contains(&image)) {
                fs::remove_file(&file).map_err(|error| {
                    EngineError::Asset(format!("cannot delete \"{}\": {error}", file.display()))
                })?;
            }
        }
        Ok(())
    }

    /// The stamp of `image`'s textures: written last when they are made,
    /// so watching it tells when they change.
    #[must_use]
    pub fn stamp_of(&self, image: &AssetPath) -> PathBuf {
        self.beside(image, STAMP_EXTENSION)
    }

    /// The file named as `image`, in the same folders, with `ending` added.
    fn beside(&self, image: &AssetPath, ending: &str) -> PathBuf {
        let mut file = self.root.join(image.to_relative_path()).into_os_string();
        file.push(".");
        file.push(ending);
        PathBuf::from(file)
    }
}

/// Every file inside `folder` and its folders.
fn files_inside(folder: &Path) -> EngineResult<Vec<PathBuf>> {
    let listing_failed = |error: std::io::Error| {
        EngineError::Asset(format!("cannot list \"{}\": {error}", folder.display()))
    };
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).map_err(listing_failed)? {
        let path = entry.map_err(listing_failed)?.path();
        if path.is_dir() {
            files.extend(files_inside(&path)?);
        } else {
            files.push(path);
        }
    }
    Ok(files)
}

/// The image whose kept file is at `relative` inside the cache, if it is
/// one this cache writes.
fn image_of(relative: &Path) -> Option<AssetPath> {
    let parts: Vec<&str> = relative
        .components()
        .map(|part| part.as_os_str().to_str())
        .collect::<Option<_>>()?;
    let name = parts.join("/");
    let endings = BlockFormat::ALL
        .map(|format| format!(".{}.{KTX2_EXTENSION}", format_name(format)))
        .into_iter()
        .chain([format!(".{STAMP_EXTENSION}")]);
    endings
        .filter_map(|ending| name.strip_suffix(&ending).map(str::to_owned))
        .find_map(|image| AssetPath::new(&image).ok())
}

/// Whether a picture of `width` by `height` can be compressed: the GPU
/// reads blocks of 4 by 4 pixels, so its sides must be multiples of 4.
#[must_use]
pub const fn is_compressible(width: u32, height: u32) -> bool {
    width.is_multiple_of(BLOCK_SIDE) && height.is_multiple_of(BLOCK_SIDE)
}

/// Checks that the texture made of `levels` can be compressed.
fn check_compressible(image: &AssetPath, levels: &[Image]) -> EngineResult<()> {
    match levels.first() {
        Some(whole) if is_compressible(whole.width(), whole.height()) => Ok(()),
        Some(whole) => Err(EngineError::Asset(format!(
            "\"{image}\" is {}x{} pixels as a texture, and only sides that are multiples of \
             {BLOCK_SIDE} can be compressed",
            whole.width(),
            whole.height()
        ))),
        None => Err(EngineError::Asset(format!("\"{image}\" has no pixels"))),
    }
}

/// The name of `format` in file names.
const fn format_name(format: BlockFormat) -> &'static str {
    match format {
        BlockFormat::Bc7 => "bc7",
        BlockFormat::Astc4x4 => "astc",
        BlockFormat::Etc2 => "etc2",
    }
}

/// What a stamp says for textures made from `source` with `request`.
fn stamp_text(source: &[u8], request: CompressionRequest) -> String {
    let quality: u8 = match request.quality {
        CompressionQuality::Fast => 0,
        CompressionQuality::Normal => 1,
        CompressionQuality::High => 2,
    };
    let mut hash = fnv(FNV_OFFSET, &CACHE_VERSION.to_le_bytes());
    hash = fnv(hash, &request.max_size.unwrap_or(0).to_le_bytes());
    hash = fnv(hash, &[u8::from(request.mipmaps), quality]);
    hash = fnv(hash, source);
    format!("{hash:016x}")
}

/// `bytes` added to the FNV-1a hash `hash`.
fn fnv(hash: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(hash, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
    })
}

/// Writes `bytes` to `file`, making its folders first.
fn write_file(file: &Path, bytes: &[u8]) -> EngineResult<()> {
    let written = file
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(file, bytes));
    written.map_err(|error| {
        EngineError::Asset(format!("cannot write \"{}\": {error}", file.display()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset_folder::test_support::TemporaryFolder;
    use crate::{decode_compressed, encode_png};

    const NORMAL: CompressionRequest = CompressionRequest {
        max_size: None,
        mipmaps: true,
        quality: CompressionQuality::Fast,
    };

    fn path(text: &str) -> AssetPath {
        AssetPath::new(text).unwrap()
    }

    /// A project with an `assets` folder holding `wall.png`, `width` by
    /// `height` pixels, and its cache.
    fn project(test_name: &str, width: u32, height: u32) -> (TemporaryFolder, TextureCache) {
        let project = TemporaryFolder::new(test_name);
        let pixels = [200, 100, 50, 255].repeat((width * height) as usize);
        let image = Image::from_rgba8(width, height, pixels).unwrap();
        project.write("assets/textures/wall.png", &encode_png(&image).unwrap());
        let cache = TextureCache::of_project(project.0.root().unwrap());
        (project, cache)
    }

    fn assets(project: &TemporaryFolder) -> AssetFolder {
        AssetFolder::new(project.0.root().unwrap().join("assets"))
    }

    #[test]
    fn every_format_is_kept_beside_the_image_path() {
        let (project, cache) = project("cache_formats", 8, 4);
        let wall = path("textures/wall.png");

        cache.make(&assets(&project), &wall, NORMAL).unwrap();

        for format in BlockFormat::ALL {
            let file = cache.file_of(&wall, format);
            assert!(file.starts_with(cache.root().join("textures")), "{file:?}");
            let kept = decode_compressed(&fs::read(file).unwrap()).unwrap();
            assert_eq!(kept.format(), format);
            assert_eq!(
                (kept.width(), kept.height(), kept.levels().len()),
                (8, 4, 4)
            );
        }
    }

    #[test]
    fn textures_are_current_until_the_image_or_the_request_changes() {
        let (project, cache) = project("cache_current", 4, 4);
        let wall = path("textures/wall.png");
        let assets = assets(&project);
        cache.make(&assets, &wall, NORMAL).unwrap();
        let source = assets.read(&wall).unwrap();

        assert!(cache.is_current(&wall, &source, NORMAL));
        let high = CompressionRequest {
            quality: CompressionQuality::High,
            ..NORMAL
        };
        assert!(!cache.is_current(&wall, &source, high));
        assert!(!cache.is_current(&wall, b"other pixels", NORMAL));
    }

    #[test]
    fn textures_are_shrunk_before_they_are_compressed() {
        let (project, cache) = project("cache_shrunk", 16, 8);
        let wall = path("textures/wall.png");
        let request = CompressionRequest {
            max_size: Some(8),
            mipmaps: false,
            ..NORMAL
        };

        cache.make(&assets(&project), &wall, request).unwrap();

        let file = fs::read(cache.file_of(&wall, BlockFormat::Bc7)).unwrap();
        let kept = decode_compressed(&file).unwrap();
        assert_eq!(
            (kept.width(), kept.height(), kept.levels().len()),
            (8, 4, 1)
        );
    }

    #[test]
    fn sides_that_are_not_multiples_of_four_are_not_compressed() {
        let (project, cache) = project("cache_sides", 6, 4);
        let wall = path("textures/wall.png");

        let error = cache.make(&assets(&project), &wall, NORMAL).unwrap_err();

        assert!(error.to_string().contains("6x4"), "{error}");
        assert!(!cache.file_of(&wall, BlockFormat::Bc7).exists());
        assert!(is_compressible(8, 12));
        assert!(!is_compressible(8, 2));
    }

    #[test]
    fn forgotten_textures_are_deleted() {
        let (project, cache) = project("cache_forget", 4, 4);
        let wall = path("textures/wall.png");
        let assets = assets(&project);
        cache.make(&assets, &wall, NORMAL).unwrap();

        cache.forget(&wall).unwrap();
        cache.forget(&wall).unwrap();

        assert!(!cache.file_of(&wall, BlockFormat::Etc2).exists());
        assert!(!cache.is_current(&wall, &assets.read(&wall).unwrap(), NORMAL));
    }

    #[test]
    fn textures_of_images_not_kept_are_deleted() {
        let (project, cache) = project("cache_forget_others", 4, 4);
        project.write(
            "assets/floor.png",
            &fs::read(project.0.root().unwrap().join("assets/textures/wall.png")).unwrap(),
        );
        let (wall, floor) = (path("textures/wall.png"), path("floor.png"));
        let assets = assets(&project);
        cache.make(&assets, &wall, NORMAL).unwrap();
        cache.make(&assets, &floor, NORMAL).unwrap();
        let foreign = cache.root().join("notes.txt");
        fs::write(&foreign, "kept").unwrap();

        cache
            .forget_all_but(&HashSet::from([wall.clone()]))
            .unwrap();

        assert!(cache.file_of(&wall, BlockFormat::Bc7).exists());
        assert!(!cache.file_of(&floor, BlockFormat::Bc7).exists());
        assert!(!cache.is_current(&floor, &assets.read(&floor).unwrap(), NORMAL));
        assert!(foreign.exists());
        TextureCache::new(cache.root().join("missing"))
            .forget_all_but(&HashSet::new())
            .unwrap();
    }

    #[test]
    fn kept_textures_are_read_in_the_first_format_the_gpu_reads() {
        let (project, cache) = project("cache_read", 8, 8);
        let wall = path("textures/wall.png");
        let assets = assets(&project);
        let source = assets.read(&wall).unwrap();
        let mobile = [BlockFormat::Astc4x4, BlockFormat::Etc2];

        assert_eq!(cache.read(&wall, &source, NORMAL, &mobile).unwrap(), None);
        cache.make(&assets, &wall, NORMAL).unwrap();

        let kept = cache
            .read(&wall, &source, NORMAL, &mobile)
            .unwrap()
            .unwrap();
        assert_eq!(kept.format(), BlockFormat::Astc4x4);
        assert_eq!(cache.read(&wall, &source, NORMAL, &[]).unwrap(), None);
        assert_eq!(
            cache.read(&wall, b"changed", NORMAL, &mobile).unwrap(),
            None
        );
    }

    #[test]
    fn projects_keep_their_textures_beside_their_assets() {
        let assets = AssetFolder::new("games/rocks/assets");

        let cache = TextureCache::beside_assets(&assets).unwrap();

        assert_eq!(cache, TextureCache::of_project(Path::new("games/rocks")));
        assert_eq!(cache.root(), Path::new("games/rocks/cache/textures"));
    }

    #[test]
    fn stamps_stay_the_same_between_runs() {
        assert_eq!(stamp_text(b"pixels", NORMAL), stamp_text(b"pixels", NORMAL));
        assert_eq!(fnv(FNV_OFFSET, b""), FNV_OFFSET);
        // The FNV-1a hash of "a", as published with the algorithm.
        assert_eq!(fnv(FNV_OFFSET, b"a"), 0xaf63_dc4c_8601_ec8c);
    }
}
