//! One look over a project's images: those that ask for compression and
//! changed since the last look are compressed, and the kept textures of
//! the rest are deleted.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use star_engine::prelude::{AssetFolder, AssetPath};
use star_engine::star_assets::{CompressionRequest, TextureCache, is_compressible};
use star_engine::star_scene::ImageSettings;

use super::CompressionStatus;
use crate::file_tree::{image_files, scan_directory};

/// When an image's file and its settings' file were last changed, as the
/// last look found them (`None` for a file that is not there).
type Changes = (Option<SystemTime>, Option<SystemTime>);

/// Looks over a project's images, remembering what each was like, so
/// images that did not change are not read again.
pub(super) struct Sweeper {
    assets: PathBuf,
    folder: AssetFolder,
    cache: TextureCache,
    looked_at: HashMap<AssetPath, Changes>,
}

impl Sweeper {
    /// Looks over the images of the `assets` folder, keeping their
    /// textures in `cache`.
    pub(super) fn new(assets: &Path, cache: TextureCache) -> Self {
        Self {
            assets: assets.to_path_buf(),
            folder: AssetFolder::new(assets),
            cache,
            looked_at: HashMap::new(),
        }
    }

    /// Compresses the images that ask for it and changed, telling
    /// `report` how each goes (`None` for an image no longer compressed),
    /// and deletes the textures of images that do not ask for it. Returns
    /// false once `report` does, as nobody listens any more.
    pub(super) fn sweep(
        &mut self,
        report: &mut impl FnMut(&AssetPath, Option<CompressionStatus>) -> bool,
    ) -> bool {
        let images = scan_directory(&self.assets)
            .map(|nodes| image_files(&nodes))
            .unwrap_or_default();
        let mut compressed = HashSet::new();
        for image in images.iter().filter_map(|path| AssetPath::new(path).ok()) {
            let changes = self.changes_of(&image);
            let request = ImageSettings::read(&self.folder, &image)
                .ok()
                .and_then(|settings| settings.texture.compression_request());
            if request.is_some() {
                compressed.insert(image.clone());
            }
            if self.looked_at.get(&image) == Some(&changes) {
                continue;
            }
            let status = request.map(|request| self.compress(&image, request, report));
            if !report(&image, status) {
                return false;
            }
            self.looked_at.insert(image, changes);
        }
        self.looked_at
            .retain(|image, _| images.contains(&image.to_string()));
        if let Err(error) = self.cache.forget_all_but(&compressed) {
            log::warn!("Old compressed textures could not be deleted: {error}");
        }
        true
    }

    /// Compresses `image` with `request`, unless its kept textures are
    /// current, saying when it starts.
    fn compress(
        &self,
        image: &AssetPath,
        request: CompressionRequest,
        report: &mut impl FnMut(&AssetPath, Option<CompressionStatus>) -> bool,
    ) -> CompressionStatus {
        let source = match self.folder.read(image) {
            Ok(source) => source,
            Err(error) => return CompressionStatus::Failed(error.to_string()),
        };
        if self.cache.is_current(image, &source, request) {
            return CompressionStatus::Done;
        }
        if let Some(sides) = self.uneven_sides(image, request) {
            return sides;
        }
        report(image, Some(CompressionStatus::Compressing));
        match self.cache.make(&self.folder, image, request) {
            Ok(()) => CompressionStatus::Done,
            Err(error) => CompressionStatus::Failed(error.to_string()),
        }
    }

    /// The status of `image` if its texture's sides cannot be compressed.
    fn uneven_sides(
        &self,
        image: &AssetPath,
        request: CompressionRequest,
    ) -> Option<CompressionStatus> {
        let pixels = self.folder.load_image(image).ok()?;
        let whole = match request.max_size {
            Some(longest) => pixels.shrunk_to(longest),
            None => pixels,
        };
        let (width, height) = (whole.width(), whole.height());
        (!is_compressible(width, height))
            .then_some(CompressionStatus::UnevenSides { width, height })
    }

    /// When `image`'s file and its settings' file were last changed.
    fn changes_of(&self, image: &AssetPath) -> Changes {
        let changed = |path: &str| {
            fs::metadata(self.assets.join(path))
                .and_then(|metadata| metadata.modified())
                .ok()
        };
        let settings = ImageSettings::path_of(image)
            .ok()
            .and_then(|settings| changed(settings.as_str()));
        (changed(image.as_str()), settings)
    }
}

#[cfg(test)]
mod tests {
    use star_engine::star_assets::{CompressionQuality, encode_png};
    use star_engine::star_core::{BlockFormat, Image};
    use star_engine::star_scene::TextureImport;

    use super::*;
    use crate::project::TestDirectory;

    /// What a sweep reported, in order.
    type Reports = Vec<(String, Option<CompressionStatus>)>;

    /// A project with `wall.png`, `width` by `height` pixels.
    fn project(test_name: &str, width: u32, height: u32) -> (TestDirectory, Sweeper) {
        let directory = TestDirectory::new(test_name);
        let assets = directory.path().join("assets");
        fs::create_dir_all(&assets).unwrap();
        let pixels = [90, 160, 30, 255].repeat((width * height) as usize);
        let image = Image::from_rgba8(width, height, pixels).unwrap();
        fs::write(assets.join("wall.png"), encode_png(&image).unwrap()).unwrap();
        let sweeper = Sweeper::new(&assets, TextureCache::of_project(directory.path()));
        (directory, sweeper)
    }

    /// Writes the settings of `wall.png` with `compression`.
    fn compress_wall(directory: &TestDirectory, compression: Option<CompressionQuality>) {
        let settings = ImageSettings {
            texture: TextureImport {
                compression,
                ..TextureImport::default()
            },
            ..ImageSettings::default()
        };
        let file = directory.path().join("assets/wall.png.image");
        fs::write(file, settings.to_text().unwrap()).unwrap();
    }

    fn sweep(sweeper: &mut Sweeper) -> Reports {
        let mut reports = Vec::new();
        sweeper.sweep(&mut |image, status| {
            reports.push((image.to_string(), status));
            true
        });
        reports
    }

    fn wall_file(directory: &TestDirectory) -> PathBuf {
        let wall = AssetPath::new("wall.png").unwrap();
        TextureCache::of_project(directory.path()).file_of(&wall, BlockFormat::Bc7)
    }

    #[test]
    fn images_that_ask_for_it_are_compressed_once() {
        let (directory, mut sweeper) = project("sweep_compress", 8, 8);
        compress_wall(&directory, Some(CompressionQuality::Fast));

        let first = sweep(&mut sweeper);
        let second = sweep(&mut sweeper);

        let compressing = Some(CompressionStatus::Compressing);
        let done = Some(CompressionStatus::Done);
        assert_eq!(
            first,
            [
                ("wall.png".to_owned(), compressing),
                ("wall.png".to_owned(), done)
            ]
        );
        assert!(wall_file(&directory).exists());
        assert_eq!(second, []);
    }

    #[test]
    fn turning_compression_off_deletes_the_textures() {
        let (directory, mut sweeper) = project("sweep_off", 8, 8);
        compress_wall(&directory, Some(CompressionQuality::Fast));
        sweep(&mut sweeper);

        fs::remove_file(directory.path().join("assets/wall.png.image")).unwrap();
        let reports = sweep(&mut sweeper);

        assert_eq!(reports, [("wall.png".to_owned(), None)]);
        assert!(!wall_file(&directory).exists());
    }

    #[test]
    fn textures_of_deleted_images_are_deleted() {
        let (directory, mut sweeper) = project("sweep_deleted", 8, 8);
        compress_wall(&directory, Some(CompressionQuality::Fast));
        sweep(&mut sweeper);

        fs::remove_file(directory.path().join("assets/wall.png")).unwrap();
        sweep(&mut sweeper);

        assert!(!wall_file(&directory).exists());
    }

    #[test]
    fn uneven_sides_are_reported_without_compressing() {
        let (directory, mut sweeper) = project("sweep_uneven", 6, 8);
        compress_wall(&directory, Some(CompressionQuality::Fast));

        let reports = sweep(&mut sweeper);

        let uneven = CompressionStatus::UnevenSides {
            width: 6,
            height: 8,
        };
        assert_eq!(reports, [("wall.png".to_owned(), Some(uneven))]);
        assert!(!wall_file(&directory).exists());
    }

    #[test]
    fn sweeps_stop_when_nobody_listens() {
        let (directory, mut sweeper) = project("sweep_unheard", 8, 8);
        compress_wall(&directory, None);

        assert!(!sweeper.sweep(&mut |_, _| false));
    }
}
