//! The textures a game loaded from asset files.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use star_assets::{AssetFolder, AssetPath, FileWatcher};
use star_core::EngineResult;
use star_render::{TextureId, TextureOptions};

/// A texture made from an asset file: the same image with other options
/// (another filter, or as a 3D surface takes it) is another texture on the
/// GPU.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LoadedTexture<Id> {
    pub(crate) path: AssetPath,
    pub(crate) options: TextureOptions,
    /// Whether it is on 3D surfaces, which may take it compressed: never
    /// the same texture as a sprite's, even with the same options.
    pub(crate) surface: bool,
    pub(crate) id: Id,
}

/// Remembers which asset files are already on the GPU, so loading one twice
/// gives the same texture instead of decoding and uploading it again. With
/// hot-reload, it also watches their files to upload them again when they
/// change.
///
/// Generic over the texture ids only so the tests need no GPU.
pub(crate) struct TextureLibrary<Id = TextureId> {
    loaded: HashMap<(AssetPath, TextureOptions, bool), Id>,
    watcher: Option<FileWatcher<LoadedTexture<Id>>>,
}

impl<Id: Copy> TextureLibrary<Id> {
    /// An empty library; `hot_reload` decides whether files are watched.
    pub(crate) fn new(hot_reload: bool) -> Self {
        Self {
            loaded: HashMap::new(),
            watcher: hot_reload.then(FileWatcher::default),
        }
    }

    /// The texture of the file at `path` in `folder` with `options` (or a
    /// filter alone, as sprites take it); `upload` creates it the first
    /// time.
    pub(crate) fn load(
        &mut self,
        folder: &AssetFolder,
        path: AssetPath,
        options: impl Into<TextureOptions>,
        upload: impl FnOnce(&AssetPath) -> EngineResult<Id>,
    ) -> EngineResult<Id> {
        self.load_as(
            folder,
            (path, options.into(), false),
            |_| Vec::new(),
            upload,
        )
    }

    /// The texture of the file at `path` in `folder` on 3D surfaces, with
    /// `options`; `upload` creates it the first time. With hot-reload,
    /// changing the files `watched_too` gives for its path (its settings, its
    /// compressed textures) reloads it as well.
    pub(crate) fn load_surface(
        &mut self,
        folder: &AssetFolder,
        path: AssetPath,
        options: TextureOptions,
        watched_too: impl FnOnce(&AssetPath) -> Vec<PathBuf>,
        upload: impl FnOnce(&AssetPath) -> EngineResult<Id>,
    ) -> EngineResult<Id> {
        self.load_as(folder, (path, options, true), watched_too, upload)
    }

    /// The texture of `key`, uploaded and watched the first time.
    fn load_as(
        &mut self,
        folder: &AssetFolder,
        key: (AssetPath, TextureOptions, bool),
        watched_too: impl FnOnce(&AssetPath) -> Vec<PathBuf>,
        upload: impl FnOnce(&AssetPath) -> EngineResult<Id>,
    ) -> EngineResult<Id> {
        if let Some(&id) = self.loaded.get(&key) {
            return Ok(id);
        }
        let id = upload(&key.0)?;
        // Packaged assets have no file to watch.
        if let (Some(watcher), Some(file)) = (&mut self.watcher, folder.file_of(&key.0)) {
            let texture = LoadedTexture {
                path: key.0.clone(),
                options: key.1,
                surface: key.2,
                id,
            };
            for watched in watched_too(&key.0) {
                watcher.watch(texture.clone(), watched);
            }
            watcher.watch(texture, file);
        }
        self.loaded.insert(key, id);
        Ok(id)
    }

    /// Lets `elapsed` time pass, and calls `reload` with every texture whose
    /// file changed since it was loaded or last reloaded. Does nothing
    /// without hot-reload.
    pub(crate) fn reload_changed(
        &mut self,
        elapsed: Duration,
        reload: impl FnMut(&LoadedTexture<Id>),
    ) {
        if let Some(watcher) = &mut self.watcher {
            watcher.poll(elapsed, reload);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::time::SystemTime;

    use star_assets::DEFAULT_CHECK_INTERVAL;
    use star_core::EngineError;
    use star_render::{TextureFilter, TextureOptions};

    use super::*;

    fn path(path: &str) -> AssetPath {
        AssetPath::new(path).unwrap()
    }

    fn folder() -> AssetFolder {
        AssetFolder::new("assets")
    }

    #[test]
    fn each_file_is_uploaded_once() {
        let mut library = TextureLibrary::new(false);
        let mut uploads = 0;
        let mut upload = |_: &AssetPath| {
            uploads += 1;
            Ok(uploads)
        };

        let first = library.load(
            &folder(),
            path("hero.png"),
            TextureFilter::Smooth,
            &mut upload,
        );
        let again = library.load(
            &folder(),
            path("hero.png"),
            TextureFilter::Smooth,
            &mut upload,
        );

        assert_eq!(first.unwrap(), 1);
        assert_eq!(again.unwrap(), 1);
        assert_eq!(uploads, 1);
    }

    #[test]
    fn other_files_and_filters_are_other_textures() {
        let mut library = TextureLibrary::new(false);
        let mut uploads = 0;
        let mut upload = |_: &AssetPath| {
            uploads += 1;
            Ok(uploads)
        };
        let mut load = |name, filter| library.load(&folder(), path(name), filter, &mut upload);

        load("hero.png", TextureFilter::Smooth).unwrap();
        let pixelated = load("hero.png", TextureFilter::Pixelated);
        let other = load("enemy.png", TextureFilter::Smooth);

        assert_eq!(pixelated.unwrap(), 2);
        assert_eq!(other.unwrap(), 3);
    }

    #[test]
    fn surfaces_and_sprites_of_one_image_are_other_textures() {
        let mut library = TextureLibrary::new(false);
        let mut uploads = 0;
        let mut upload = |_: &AssetPath| {
            uploads += 1;
            Ok(uploads)
        };
        let surface = TextureOptions {
            mipmaps: true,
            ..TextureFilter::Smooth.into()
        };

        let sprite = library.load(
            &folder(),
            path("hero.png"),
            TextureFilter::Smooth,
            &mut upload,
        );
        let on_mesh = library.load(&folder(), path("hero.png"), surface, &mut upload);
        let same_options = library.load_surface(
            &folder(),
            path("hero.png"),
            TextureFilter::Smooth.into(),
            |_| Vec::new(),
            &mut upload,
        );

        assert_eq!((sprite.unwrap(), on_mesh.unwrap()), (1, 2));
        assert_eq!(same_options.unwrap(), 3);
    }

    #[test]
    fn failed_loads_are_retried() {
        let mut library = TextureLibrary::new(false);

        let failed = library.load(&folder(), path("hero.png"), TextureFilter::Smooth, |_| {
            Err(EngineError::Asset("missing".to_owned()))
        });
        let retried = library.load(&folder(), path("hero.png"), TextureFilter::Smooth, |_| {
            Ok(7)
        });

        assert!(failed.is_err());
        assert_eq!(retried.unwrap(), 7);
    }

    #[test]
    fn with_hot_reload_changed_files_are_reloaded() {
        let root = std::env::temp_dir().join(format!("star_engine_reload_{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("hero.png");
        std::fs::write(&file, b"image").unwrap();
        let folder = AssetFolder::new(&root);
        let mut library = TextureLibrary::new(true);
        library
            .load(&folder, path("hero.png"), TextureFilter::Pixelated, |_| {
                Ok(3)
            })
            .unwrap();

        File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH)
            .unwrap();
        let mut reloaded = Vec::new();
        library.reload_changed(DEFAULT_CHECK_INTERVAL, |texture| {
            reloaded.push(texture.clone());
        });
        std::fs::remove_dir_all(&root).unwrap();

        assert_eq!(
            reloaded,
            [LoadedTexture {
                path: path("hero.png"),
                options: TextureFilter::Pixelated.into(),
                surface: false,
                id: 3,
            }]
        );
    }

    #[test]
    fn surfaces_are_reloaded_when_their_other_files_change() {
        let root =
            std::env::temp_dir().join(format!("star_engine_reload_too_{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("wall.png"), b"image").unwrap();
        let stamp = root.join("wall.png.stamp");
        let folder = AssetFolder::new(&root);
        let mut library = TextureLibrary::new(true);
        let options = TextureFilter::Smooth.into();
        library
            .load_surface(
                &folder,
                path("wall.png"),
                options,
                |_| vec![stamp.clone()],
                |_| Ok(4),
            )
            .unwrap();

        // The stamp was not there: being written counts as a change.
        std::fs::write(&stamp, b"made").unwrap();
        let mut reloaded = Vec::new();
        library.reload_changed(DEFAULT_CHECK_INTERVAL, |texture| {
            reloaded.push((texture.id, texture.surface));
        });
        std::fs::remove_dir_all(&root).unwrap();

        assert_eq!(reloaded, [(4, true)]);
    }

    #[test]
    fn without_hot_reload_nothing_is_watched() {
        let mut library = TextureLibrary::new(false);
        library
            .load(&folder(), path("hero.png"), TextureFilter::Smooth, |_| {
                Ok(1)
            })
            .unwrap();

        library.reload_changed(DEFAULT_CHECK_INTERVAL, |_| panic!("nothing is watched"));
    }
}
